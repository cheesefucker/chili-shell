//! The computers that were paired, and the secret shared with each of them.

use std::{fs, io::Write, os::unix::fs::OpenOptionsExt, path::PathBuf};

use anyhow::{Context, Result, anyhow};
use chili_ipc::link::{Rights, Side, Stream};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Serialize, Deserialize)]
pub struct Friend {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub phone: bool,
    pub token: String,
    #[serde(default)]
    pub rights: Rights,
    /// Its notifications are not wanted here.
    #[serde(default)]
    pub muted: bool,
    /// Where it stands.
    #[serde(default)]
    pub side: Option<Side>,
}

impl Friend {
    /// Takes the same time however much of it is right.
    pub fn knows(&self, token: &str) -> bool {
        let (a, b) = (self.token.as_bytes(), token.as_bytes());
        a.len() == b.len() && a.iter().zip(b).fold(0, |d, (a, b)| d | (a ^ b)) == 0
    }
}

fn path() -> Result<PathBuf> {
    file("links.json")
}

fn file(name: &str) -> Result<PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .context("HOME is not set")?;
    Ok(state.join("chili-shell").join(name))
}

/// How the screens of others are seen here.
pub fn stream() -> Stream {
    let read = file("stream.json").and_then(|path| Ok(serde_json::from_slice(&fs::read(path)?)?));
    read.unwrap_or_default()
}

pub fn save_stream(stream: Stream) -> Result<()> {
    let path = file("stream.json")?;
    fs::create_dir_all(path.parent().context("no folder")?)?;
    fs::write(path, serde_json::to_vec(&stream)?)?;
    Ok(())
}

pub fn load() -> Result<Vec<Friend>> {
    match fs::read(path()?) {
        Ok(bytes) => read(&bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error).context("links.json"),
    }
}

fn read(bytes: &[u8]) -> Result<Vec<Friend>> {
    let mut all: Vec<serde_json::Value> = serde_json::from_slice(bytes).context("links.json")?;
    for friend in &mut all {
        // The app had no notes before it had plans, so nobody has said no to them.
        let phone = friend["phone"].as_bool().unwrap_or(false);
        if let Some(rights) = friend.get_mut("rights").and_then(|r| r.as_object_mut()).filter(|r| phone && !r.contains_key("plans")) {
            rights.insert("notes".into(), true.into());
        }
    }
    serde_json::from_value(all.into()).context("links.json")
}

pub fn save(friends: &[Friend]) -> Result<()> {
    let path = path()?;
    let dir = path.parent().context("no folder")?;
    fs::create_dir_all(dir)?;
    let fresh = dir.join(".links.json.new");
    let _ = fs::remove_file(&fresh);
    // It has secrets, so nobody else reads it, not even for a moment.
    let mut file = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&fresh)?;
    file.write_all(&serde_json::to_vec_pretty(friends)?)?;
    file.sync_all()?;
    fs::rename(fresh, path)?;
    Ok(())
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn random() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|e| anyhow!("no random numbers: {e}"))?;
    Ok(hex(&bytes))
}

/// The code that both screens show, and the secret, of the halves of the one who asked and the other.
pub fn meet(first: &str, second: &str) -> (String, String) {
    let mix = |what: &str| Sha256::new().chain_update(what).chain_update(b"|").chain_update(first).chain_update(b"|").chain_update(second).finalize();
    let code = mix("chili-shell code");
    let code = u32::from_be_bytes([code[0], code[1], code[2], code[3]]) % 1_000_000;
    (format!("{:03} {:03}", code / 1000, code % 1000), hex(&mix("chili-shell token")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_get_the_same_code_and_secret() {
        let (a, b) = (random().unwrap(), random().unwrap());
        assert_ne!(a, b);
        let (code, token) = meet(&a, &b);
        assert_eq!(meet(&a, &b), (code.clone(), token.clone()));
        assert_eq!(code.len(), 7);
        assert_ne!(meet(&b, &a).1, token);
        let friend = Friend { id: "a".into(), name: "a".into(), phone: false, token: token.clone(), rights: Rights::default(), muted: false, side: None };
        assert!(friend.knows(&token) && !friend.knows("") && !friend.knows(&token[1..]));
    }
}
