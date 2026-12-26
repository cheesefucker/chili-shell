//! Clipboard history, kept by cliphist.

use std::{
    env, fs,
    io::Write,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Mutex, PoisonError},
};

use anyhow::{Context, Result, bail};
use chili_ipc::{ClipboardAction, Item};

use crate::config::Config;

const MAX_ITEMS: usize = 100;

#[derive(Default)]
pub struct Clipboard {
    watchers: Mutex<Vec<Child>>,
}

impl Clipboard {
    /// Starts or stops recording.
    pub fn record(&self, enabled: bool) {
        let mut watchers = self.watchers.lock().unwrap_or_else(PoisonError::into_inner);
        for mut child in watchers.drain(..) {
            let _ = child.kill();
            let _ = child.wait();
        }
        if enabled {
            // Without a type wl-paste watches only text.
            *watchers = ["text", "image"].into_iter().filter_map(watch).collect();
        }
    }

    pub fn list(&self) -> Vec<Item> {
        let Ok(output) = Command::new("cliphist").arg("list").output() else {
            return Vec::new();
        };
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .take(MAX_ITEMS)
            .filter_map(parse)
            .map(|mut item| {
                if item.icon == "image" {
                    item.image = preview(&item.id);
                }
                item
            })
            .collect()
    }

    pub fn act(&self, action: ClipboardAction, id: &str) -> Result<()> {
        match action {
            ClipboardAction::Copy => {
                let mut copy = Command::new("wl-copy")
                    .stdin(Stdio::piped())
                    .spawn()
                    .context("wl-copy")?;
                let content = decode(id)?;
                copy.stdin
                    .take()
                    .context("wl-copy has no input")?
                    .write_all(&content)?;
                copy.wait()?;
            }
            ClipboardAction::Delete => {
                let mut delete = Command::new("cliphist")
                    .arg("delete")
                    .stdin(Stdio::piped())
                    .spawn()?;
                writeln!(
                    delete.stdin.take().context("cliphist has no input")?,
                    "{id}\t"
                )?;
                delete.wait()?;
            }
            ClipboardAction::Wipe => {
                wipe()?;
            }
        }
        Ok(())
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        self.record(false);
    }
}

fn wipe() -> Result<()> {
    // The pictures go also when cliphist can not clear the rest.
    if let Some(dir) = preview_dir() {
        let _ = fs::remove_dir_all(dir);
    }
    let status = Command::new("cliphist").arg("wipe").stdin(Stdio::null()).status().context("cliphist")?;
    if !status.success() {
        bail!("cliphist wipe: {status}");
    }
    Ok(())
}

/// Clears the history where a session ends or rests, unless the config keeps it. It takes a moment.
pub fn forget(config: &Config) {
    if !config.clipboard.forget {
        return;
    }
    match wipe() {
        Ok(()) => log::info!("the history of the clipboard is cleared"),
        Err(error) => log::warn!("the history of the clipboard stays: {error:#}"),
    }
}

fn watch(kind: &str) -> Option<Child> {
    // setpriv ends the watcher together with the daemon, however that happens.
    Command::new("setpriv")
        .args(["--pdeathsig", "TERM"])
        .args(["wl-paste", "--type", kind, "--watch", "cliphist", "store"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .inspect_err(|error| log::warn!("no clipboard history: {error}"))
        .ok()
}

fn parse(line: &str) -> Option<Item> {
    let (id, text) = line.split_once('\t')?;
    let picture = text
        .strip_prefix("[[ binary data ")
        .and_then(|rest| rest.strip_suffix(" ]]"));
    Some(Item {
        id: id.into(),
        title: picture.unwrap_or(text).trim().into(),
        icon: if picture.is_some() {
            "image"
        } else if text.starts_with("http://") || text.starts_with("https://") {
            "link"
        } else {
            "content_paste"
        }
        .into(),
        ..Item::default()
    })
}

fn decode(id: &str) -> Result<Vec<u8>> {
    if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
        bail!("no such clipboard entry: {id:?}");
    }
    let output = Command::new("cliphist").args(["decode", id]).output()?;
    if !output.status.success() {
        bail!("{}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(output.stdout)
}

/// The runtime directory is private and does not survive a reboot.
fn preview_dir() -> Option<PathBuf> {
    Some(PathBuf::from(env::var_os("XDG_RUNTIME_DIR")?).join("chili-clipboard"))
}

fn preview(id: &str) -> Option<String> {
    let dir = preview_dir()?;
    let file = dir.join(id);
    if !file.exists() {
        fs::create_dir_all(&dir).ok()?;
        fs::write(&file, decode(id).ok()?).ok()?;
    }
    Some(file.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_are_recognised() {
        let item = parse("12\t  some\ttext ").unwrap();
        assert_eq!(
            (item.id.as_str(), item.title.as_str()),
            ("12", "some\ttext")
        );
        assert_eq!(parse("3\thttps://a.b").unwrap().icon, "link");
        let image = parse("4\t[[ binary data 12 KiB png 64x64 ]]").unwrap();
        assert_eq!(
            (image.icon.as_str(), image.title.as_str()),
            ("image", "12 KiB png 64x64")
        );
    }

    #[test]
    fn ids_cannot_become_options() {
        assert!(decode("-db-path").is_err());
    }
}
