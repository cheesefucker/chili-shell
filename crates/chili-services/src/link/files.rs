//! Files that go from one computer to another.

use std::{
    collections::HashMap,
    path::PathBuf,
};

use anyhow::{Context, Result};
use futures_util::StreamExt;
use tokio::{
    fs,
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

/// Lets a file or a folder be chosen with the dialog of the desktop.
pub async fn pick(title: &str, folder: bool) -> Result<Option<PathBuf>> {
    let bus = Connection::session().await?;
    let sender = bus.unique_name().context("no name on the bus")?.trim_start_matches(':').replace('.', "_");
    let token = format!("chili{}", std::process::id());
    let path = format!("/org/freedesktop/portal/desktop/request/{sender}/{token}");
    let rule = MatchRule::builder().msg_type(Type::Signal).path(path.as_str()).interface("org.freedesktop.portal.Request").build()?;
    let mut answers = MessageStream::for_match_rule(rule, &bus, None).await?;
    let options: HashMap<&str, Value> = HashMap::from([("handle_token", Value::from(token.as_str())), ("directory", Value::from(folder))]);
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
}
