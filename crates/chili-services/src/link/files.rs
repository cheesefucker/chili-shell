//! Files that go from one computer to another.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use futures_util::StreamExt;
use tokio::{
    fs,
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    process::Command,
};
use zbus::{Connection, MatchRule, MessageStream, Variant as Value, message::Type};

/// A name of another computer can not lead out of the folder, nor hide in it.
pub fn plain(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).map(|c| if c == '/' || c == '\\' { '_' } else { c }).collect();
    let mut name = name.trim().trim_start_matches('.').trim_start().to_owned();
    while name.len() > 180 {
        // The end of it tells what it is.
        name.remove(0);
    }
    if name.is_empty() { "file".into() } else { name }
}

pub async fn downloads() -> Result<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?);
    let told = Command::new("xdg-user-dir").arg("DOWNLOAD").output().await.ok();
    let told = told.map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim())).filter(|p| p.is_absolute() && *p != home);
    let dir = told.unwrap_or_else(|| home.join("Downloads"));
    fs::create_dir_all(&dir).await?;
    Ok(dir)
}

/// Takes a name that nobody has yet.
async fn reserve(dir: &Path, name: &str) -> Result<PathBuf> {
    let (stem, end) = match name.rsplit_once('.') {
        Some((stem, end)) if !stem.is_empty() => (stem, format!(".{end}")),
        _ => (name, String::new()),
    };
    for count in 0..1000 {
        let path = dir.join(if count == 0 { name.to_owned() } else { format!("{stem} ({count}){end}") });
        match fs::OpenOptions::new().write(true).create_new(true).open(&path).await {
            Ok(_) => return Ok(path),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error).context("cannot save the file"),
        }
    }
    anyhow::bail!("there are too many files with this name")
}

/// Saves so many bytes, all or nothing.
pub async fn save(from: &mut (impl AsyncRead + Unpin), name: &str, size: u64) -> Result<PathBuf> {
    save_in(&downloads().await?, from, name, size).await
}

async fn save_in(dir: &Path, from: &mut (impl AsyncRead + Unpin), name: &str, size: u64) -> Result<PathBuf> {
    let path = reserve(dir, name).await?;
    let mut part = path.clone().into_os_string();
    part.push(".part");
    let part = PathBuf::from(part);
    let write = async {
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&part).await?;
        let got = tokio::io::copy(&mut from.take(size), &mut file).await?;
        ensure!(got == size, "the file was cut off");
        file.flush().await?;
        file.sync_all().await?;
        fs::rename(&part, &path).await?;
        anyhow::Ok(())
    };
    if let Err(error) = write.await {
        let _ = fs::remove_file(&part).await;
        let _ = fs::remove_file(&path).await;
        return Err(error);
    }
    Ok(path)
}

pub fn measure(size: u64) -> String {
    let mut size = size as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if size < 1000.0 {
            return if unit == "B" { format!("{size} B") } else { format!("{size:.1} {unit}") };
        }
        size /= 1000.0;
    }
    format!("{size:.1} TB")
}

/// Asks with a notification; returns the action that was chosen.
pub async fn ask(title: &str, body: &str, actions: &[(&str, &str)]) -> Result<Option<String>> {
    let bus = Connection::session().await?;
    let name = std::env::var("CHILI_NOTIFICATIONS_NAME").unwrap_or_else(|_| "org.freedesktop.Notifications".into());
    let path = "/org/freedesktop/Notifications";
    let interface = "org.freedesktop.Notifications";
    let rule = MatchRule::builder().msg_type(Type::Signal).path(path).interface(interface).build()?;
    let mut signals = MessageStream::for_match_rule(rule, &bus, None).await?;
    let actions: Vec<&str> = actions.iter().flat_map(|(key, title)| [*key, *title]).collect();
    // A name of a file may look like markup.
    let body = body.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let hints: HashMap<&str, Value> = HashMap::new();
    let stays = if actions.is_empty() { -1 } else { 0 };
    let reply = bus
        .call_method(Some(name.as_str()), path, Some(interface), "Notify", &("chili-shell", 0u32, "computer", title, body, &actions, hints, stays))
        .await?;
    let id: u32 = reply.body().deserialize()?;
    if actions.is_empty() {
        return Ok(None);
    }
    while let Some(signal) = signals.next().await {
        let signal = signal?;
        match signal.header().member().map(|m| m.as_str()) {
            Some("ActionInvoked") => {
                if let Ok((of, key)) = signal.body().deserialize::<(u32, String)>()
                    && of == id
                {
                    return Ok(Some(key));
                }
            }
            Some("NotificationClosed") => {
                if signal.body().deserialize::<(u32, u32)>().is_ok_and(|(of, _)| of == id) {
                    return Ok(None);
                }
            }
            _ => {}
        }
    }
    Ok(None)
}

/// Lets a file be chosen with the dialog of the desktop.
pub async fn pick(title: &str) -> Result<Option<PathBuf>> {
    let bus = Connection::session().await?;
    let sender = bus.unique_name().context("no name on the bus")?.trim_start_matches(':').replace('.', "_");
    let token = format!("chili{}", std::process::id());
    let path = format!("/org/freedesktop/portal/desktop/request/{sender}/{token}");
    let rule = MatchRule::builder().msg_type(Type::Signal).path(path.as_str()).interface("org.freedesktop.portal.Request").build()?;
    let mut answers = MessageStream::for_match_rule(rule, &bus, None).await?;
    let options: HashMap<&str, Value> = HashMap::from([("handle_token", Value::from(token.as_str()))]);
    bus.call_method(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.portal.FileChooser"),
        "OpenFile",
        &("", title, options),
    )
    .await
    .context("no dialog for files")?;
    let Some(answer) = answers.next().await else { return Ok(None) };
    let answer = answer?;
    let body = answer.body();
    let (code, results): (u32, HashMap<String, zbus::OwnedVariant>) = body.deserialize()?;
    if code != 0 {
        return Ok(None);
    }
    let uris = results.get("uris").and_then(|v| v.try_clone().ok()).and_then(|v| Vec::<String>::try_from(v).ok()).unwrap_or_default();
    Ok(uris.first().and_then(|uri| uri.strip_prefix("file://")).map(decode))
}

/// `%20` is a space.
pub fn decode(text: &str) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let code = (bytes[i] == b'%').then(|| bytes.get(i + 1..i + 3)).flatten();
        match code.and_then(|c| std::str::from_utf8(c).ok()).and_then(|c| u8::from_str_radix(c, 16).ok()) {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    std::ffi::OsString::from_vec(out).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_stays_in_the_folder() {
        assert_eq!(plain("../../.bashrc"), "_.._.bashrc");
        assert_eq!(plain(".bashrc"), "bashrc");
        assert_eq!(plain("a\n/b.png"), "a_b.png");
        assert_eq!(plain(" .. "), "file");
        assert!(plain(&"я".repeat(300)).len() <= 180);
        assert_eq!(decode("/a%20b/%D1%8F%"), PathBuf::from("/a b/я%"));
        assert_eq!((measure(12), measure(2_500_000)), ("12 B".into(), "2.5 MB".into()));
    }

    #[tokio::test]
    async fn a_file_is_saved_whole_or_not_at_all() {
        let dir = std::env::temp_dir().join(format!("chili-link-{}", std::process::id()));
        fs::create_dir_all(&dir).await.unwrap();
        let first = save_in(&dir, &mut &b"abcd"[..], "a.txt", 3).await.unwrap();
        let second = save_in(&dir, &mut &b"xyz"[..], "a.txt", 3).await.unwrap();
        assert_eq!((first, second), (dir.join("a.txt"), dir.join("a (1).txt")));
        assert_eq!(fs::read(dir.join("a.txt")).await.unwrap(), b"abc");
        assert!(save_in(&dir, &mut &b"xy"[..], "b.txt", 3).await.is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_dir_all(dir).await.unwrap();
    }
}
