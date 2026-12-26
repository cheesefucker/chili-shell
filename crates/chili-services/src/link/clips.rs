//! The clipboard: what is copied here, and what comes from another computer.

use std::process::Stdio;

use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::Command,
};

const TEXT: usize = 1024 * 1024;
const PICTURE: usize = 20 * 1024 * 1024;

#[derive(Clone)]
pub struct Clip {
    pub picture: bool,
    pub bytes: Vec<u8>,
}

impl Clip {
    pub fn decode(picture: bool, data: &str) -> Result<Self> {
        let clip = Self { picture, bytes: STANDARD.decode(data).context("a damaged clip")? };
        ensure!(clip.fits(), "a clip of a wrong size");
        ensure!(picture || std::str::from_utf8(&clip.bytes).is_ok(), "a text that is not one");
        ensure!(!picture || clip.bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "a picture that is not one");
        Ok(clip)
    }

    pub fn encode(&self) -> String {
        STANDARD.encode(&self.bytes)
    }

    fn fits(&self) -> bool {
        !self.bytes.is_empty() && self.bytes.len() <= if self.picture { PICTURE } else { TEXT }
    }

    pub fn mark(&self) -> [u8; 32] {
        Sha256::new().chain_update([u8::from(self.picture)]).chain_update(&self.bytes).finalize().into()
    }

    /// Puts it into the clipboard of this computer.
    pub async fn put(&self) -> Result<()> {
        let kind = if self.picture { "image/png" } else { "text/plain;charset=utf-8" };
        let mut child = Command::new("wl-copy").args(["--type", kind]).stdin(Stdio::piped()).spawn().context("wl-copy")?;
        child.stdin.take().context("wl-copy has no input")?.write_all(&self.bytes).await?;
        ensure!(child.wait().await?.success(), "wl-copy did not take it");
        Ok(())
    }
}

/// Calls for everything that is copied. What is marked as a secret is not even read.
pub async fn watch(picture: bool, heard: impl Fn(Clip)) -> Result<()> {
    // Many programs offer a text together with its picture, and browsers a picture with its page.
    let wanted = if picture { "*text/plain*|*UTF8_STRING*) exit;; *image/png*) ;; *) exit;;" } else { "*text/plain*|*UTF8_STRING*) ;; *) exit;;" };
    let most = if picture { PICTURE } else { TEXT };
    let script = format!(
        "[ \"$CLIPBOARD_STATE\" = data ] || exit 0; case \"$(wl-paste --list-types)\" in *x-kde-passwordManagerHint*) exit;; {wanted} esac; head -c {} | base64 -w0; echo",
        most + 1
    );
    let mut child = Command::new("setpriv")
        .args(["--pdeathsig", "TERM", "wl-paste", "--type", if picture { "image/png" } else { "text" }, "--watch", "sh", "-c", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .context("wl-paste")?;
    let mut lines = BufReader::new(child.stdout.take().context("wl-paste has no output")?).lines();
    while let Some(line) = lines.next_line().await? {
        if let Ok(clip) = Clip::decode(picture, &line) {
            heard(clip);
        }
    }
    anyhow::bail!("wl-paste has ended")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_it_says_comes_through() {
        let text = Clip { picture: false, bytes: "привет\n".into() };
        let back = Clip::decode(false, &text.encode()).unwrap();
        assert_eq!((back.bytes == text.bytes, back.mark()), (true, text.mark()));
        assert!(Clip::decode(true, &text.encode()).is_err());
        assert!(Clip::decode(false, "").is_err());
        assert!(Clip::decode(false, &STANDARD.encode([0xff, 0xfe])).is_err());
        assert!(Clip::decode(false, &STANDARD.encode(vec![b'a'; TEXT + 1])).is_err());
    }
}
