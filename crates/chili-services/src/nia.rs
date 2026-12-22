//! Albums and artists from the server of nia, the music player, with their covers kept on disk.

use std::{
    fs,
    io::{Read, Write},
    net::TcpStream,
    path::PathBuf,
    time::Duration,
};

use anyhow::{Context, Result, bail};
use chili_ipc::Item;
use serde_json::Value;

const MOST: usize = 30;

/// What the server finds for the text, or its newest albums for none.
pub fn search(server: &str, text: &str) -> Vec<Item> {
    match find(server, text.trim()) {
        Ok(items) => items,
        Err(error) => {
            log::debug!("nia: {error:#}");
            Vec::new()
        }
    }
}

fn find(server: &str, text: &str) -> Result<Vec<Item>> {
    // An empty search is an error for nia.
    let path = if text.is_empty() {
        format!("/api/albums?limit={MOST}")
    } else {
        format!("/api/search?q={}", escape(text))
    };
    let body = get(server, &path)?;
    let answer: Value = serde_json::from_slice(&body)?;
    let (artists, albums) = match &answer {
        Value::Array(albums) => (&[][..], albums.as_slice()),
        _ => (
            answer["artists"].as_array().map_or(&[][..], Vec::as_slice),
            answer["albums"].as_array().map_or(&[][..], Vec::as_slice),
        ),
    };
    let mut items = Vec::new();
    for artist in artists {
        let Some(id) = artist["id"].as_u64() else { continue };
        items.push(Item {
            id: format!("artist:{id}"),
            title: artist["name"].as_str().unwrap_or_default().to_owned(),
            detail: "Artist".into(),
            icon: "artist".into(),
            image: artist["cover_album_id"]
                .as_u64()
                .and_then(|album| cover(server, album, artist["cover_v"].as_str())),
            ..Item::default()
        });
    }
    for album in albums {
        let Some(id) = album["id"].as_u64() else { continue };
        let detail: Vec<String> = [album["artist"].as_str().map(str::to_owned), album["year"].as_u64().map(|y| y.to_string())]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .collect();
        let has_cover = album["has_cover"].as_u64().is_some_and(|c| c > 0) || album["has_cover"].as_bool() == Some(true);
        items.push(Item {
            id: format!("album:{id}"),
            title: album["title"].as_str().unwrap_or_default().to_owned(),
            detail: detail.join(" · "),
            icon: "album".into(),
            image: has_cover.then(|| cover(server, id, album["cover_v"].as_str())).flatten(),
            ..Item::default()
        });
    }
    items.truncate(MOST);
    Ok(items)
}

/// The cover of an album, kept on disk by its version.
fn cover(server: &str, album: u64, version: Option<&str>) -> Option<String> {
    let dir = cache()?;
    let file = dir.join(format!("{album}-{}.jpg", version.unwrap_or("0")));
    if !file.exists() {
        let bytes = get(server, &format!("/api/albums/{album}/cover"))
            .map_err(|error| log::debug!("nia cover {album}: {error:#}"))
            .ok()?;
        fs::create_dir_all(&dir).ok()?;
        let part = file.with_extension("part");
        fs::write(&part, bytes).ok()?;
        fs::rename(&part, &file).ok()?;
    }
    Some(file.to_string_lossy().into_owned())
}

fn cache() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))?;
    Some(base.join("chili/nia"))
}

/// A plain GET over HTTP/1.0: the server of nia listens on this computer.
fn get(server: &str, path: &str) -> Result<Vec<u8>> {
    let Some(rest) = server.strip_prefix("http://") else {
        bail!("only http is spoken: {server}");
    };
    let host = rest.trim_end_matches('/');
    let address = if host.contains(':') { host.to_owned() } else { format!("{host}:80") };
    let mut stream = TcpStream::connect(&address).with_context(|| format!("cannot reach {address}"))?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;
    write!(stream, "GET {path} HTTP/1.0\r\nHost: {host}\r\nConnection: close\r\n\r\n")?;
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer)?;
    let split = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .context("no end of the head")?;
    let head = String::from_utf8_lossy(&answer[..split]);
    let status = head.split_whitespace().nth(1).unwrap_or("");
    if status != "200" {
        bail!("{path}: {status}");
    }
    Ok(answer[split + 4..].to_vec())
}

fn escape(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn escapes() {
        assert_eq!(super::escape("a b/ж"), "a%20b%2F%D0%B6");
    }
}
