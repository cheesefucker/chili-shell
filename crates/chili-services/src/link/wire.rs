//! What two shells say to each other: the length in four bytes, and JSON.

use anyhow::{Context, Result, ensure};
use chili_ipc::{
    Key,
    link::{Act, Deed, Found, Health, Load, Mark, Note, Notice, Side, Stream},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use super::steer::Shape;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const PORT: u16 = 47110;
pub const VERSION: u32 = 1;
/// A greeting is short; until it is over nobody is known.
pub const SHORT: u32 = 4 * 1024;
/// The devices of a computer with all their keys.
pub const HELLO: u32 = 256 * 1024;
/// A picture of the clipboard fits, also as letters.
pub const LONG: u32 = 30 * 1024 * 1024;

/// The first words of a connection.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "hello", rename_all = "lowercase")]
pub enum Hello {
    Link { version: u32, token: String },
    /// A half of the secret that both are going to have.
    Pair { version: u32, part: String },
    /// The bytes of a file that was taken come after the answer.
    File { version: u32, token: String, id: String },
    /// The bytes of all files of a load come after the answer, one after the other.
    Load { version: u32, token: String, id: String },
    /// Its devices are going to work here. What they do comes after the answer.
    Hands { version: u32, token: String, shapes: Vec<Shape>, tablet: bool, part: Option<f32> },
    /// The same, but they are not here yet: the devices are made, and wait for them.
    Wait { version: u32, token: String, shapes: Vec<Shape> },
    /// It wants to see the screen, on one of this size. The video comes after the answer.
    Screen { version: u32, token: String, size: [u32; 2], rate: u32, #[serde(default)] stream: Stream, #[serde(default)] pointer: bool, #[serde(default)] own: bool },
    /// It draws the pointer of that screen itself. What it does comes after the answer.
    Pointer { version: u32, token: String },
    /// Its sound is wanted, and comes in pieces after the answer. An empty one says that it is still there.
    Hear { version: u32, token: String },
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "lowercase")]
pub enum Answer {
    Welcome,
    /// The same, and what comes is in pieces: the length, what it is of, and the bytes.
    Pieces,
    Refused { why: String },
    Part { part: String },
    Agreed,
    /// The whole file is there.
    Got,
    /// The devices are ready, and the screen is so much wider than tall.
    Ready { aspect: f32 },
}

/// There is nothing here that runs a command of the other one.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "word", rename_all = "lowercase")]
pub enum Word {
    Ping,
    Pong,
    Look,
    Health { health: Health },
    Clip { picture: bool, data: String },
    Notes { notes: Vec<Note> },
    Plans { plans: Vec<Note> },
    Seen { keys: Vec<String> },
    /// A picture to read plans from, in letters, and the answer.
    Read { number: String, data: String },
    Found { found: Found },
    Open { url: String },
    Offer { id: String, name: String, size: u64 },
    Take { id: String },
    /// The hands are going to bring this.
    Carry { load: Load },
    /// It may come, or why not.
    Carried { id: String, trouble: Option<String> },
    /// The hands have not brought it, or have taken it back.
    Left { id: String },
    Act { act: Act },
    /// Typed on a phone, which has letters and no keys.
    Keys { keys: Vec<Key> },
    /// Where the one who says it stands.
    Place { side: Option<Side> },
    /// A notification, and the numbers of all that are left.
    Notice { notice: Notice },
    Living { living: Vec<Mark> },
    /// What was done with one that was told of.
    Deed { mark: Mark, done: Deed },
    /// The sound of the one who says it is to be heard here.
    Play,
    /// The other one was forgotten.
    Bye,
    /// Of a newer version.
    #[serde(other)]
    Unknown,
}

pub async fn read<T: DeserializeOwned>(from: &mut (impl AsyncRead + Unpin), most: u32) -> Result<T> {
    let length = from.read_u32().await?;
    ensure!(length <= most, "{length} bytes are too many");
    // Not all at once: the length is only what the other one says.
    let mut bytes = Vec::new();
    from.take(length.into()).read_to_end(&mut bytes).await?;
    ensure!(bytes.len() == length as usize, "it was cut off");
    serde_json::from_slice(&bytes).context("not known here")
}

pub async fn write(to: &mut (impl AsyncWrite + Unpin), what: &impl Serialize) -> Result<()> {
    let bytes = serde_json::to_vec(what)?;
    let length = u32::try_from(bytes.len()).ok().filter(|l| *l <= LONG).context("too much for one word")?;
    to.write_all(&[&length.to_be_bytes()[..], &bytes].concat()).await?;
    to.flush().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn words_go_through_and_long_ones_do_not() {
        let mut bytes = Vec::new();
        write(&mut bytes, &Word::Open { url: "https://a".into() }).await.unwrap();
        assert!(matches!(read(&mut &bytes[..], SHORT).await.unwrap(), Word::Open { url } if url == "https://a"));
        assert!(read::<Word>(&mut &bytes[..], 8).await.is_err());
        assert!(read::<Word>(&mut &bytes[..bytes.len() - 1], SHORT).await.is_err());
        let typed = br#"{"word":"keys","keys":[{"key":"\u044f","action":"tap"},{"key":"c","action":"tap","mods":["ctrl"]}]}"#;
        assert!(matches!(serde_json::from_slice(typed).unwrap(), Word::Keys { keys } if keys.len() == 2 && keys[0].key == "я"));
        // As a phone asks for the server mode.
        assert!(matches!(serde_json::from_slice(br#"{"word":"act","act":"serve"}"#).unwrap(), Word::Act { act: Act::Serve }));
        assert!(matches!(serde_json::from_slice(br#"{"word":"act","act":"light"}"#).unwrap(), Word::Act { act: Act::Light }));
        assert!(matches!(read::<Word>(&mut &b"\0\0\0\x0e{\"word\":\"run\"}"[..], SHORT).await.unwrap(), Word::Unknown));
    }
}
