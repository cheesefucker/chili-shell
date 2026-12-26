//! The other computers of the same person.

use serde::{Deserialize, Serialize};

/// What another computer may do here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Right {
    /// The clipboard goes both ways.
    Clipboard,
    /// Its links open here.
    Links,
    /// It offers files.
    Files,
    /// It sees the load, the battery and what plays.
    Look,
    /// It locks this computer, puts it to sleep and moves the player.
    Control,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rights {
    pub clipboard: bool,
    pub links: bool,
    pub files: bool,
    pub look: bool,
    pub control: bool,
}

impl Default for Rights {
    fn default() -> Self {
        Self { clipboard: true, links: true, files: true, look: true, control: true }
    }
}

impl Rights {
    pub const ALL: [Right; 5] = [Right::Clipboard, Right::Links, Right::Files, Right::Look, Right::Control];

    pub fn has(&self, right: Right) -> bool {
        match right {
            Right::Clipboard => self.clipboard,
            Right::Links => self.links,
            Right::Files => self.files,
            Right::Look => self.look,
            Right::Control => self.control,
        }
    }

    pub fn set(&mut self, right: Right, on: bool) {
        *match right {
            Right::Clipboard => &mut self.clipboard,
            Right::Links => &mut self.links,
            Right::Files => &mut self.files,
            Right::Look => &mut self.look,
            Right::Control => &mut self.control,
        } = on;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Act {
    Lock,
    Sleep,
    Play,
    Next,
    Previous,
}

/// What only the shell knows about its computer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Told {
    /// Percent; `None` without a battery.
    pub battery: Option<u8>,
    pub charging: bool,
    pub title: String,
    pub artist: String,
    pub playing: bool,
}

/// How another computer is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Health {
    /// Percent.
    pub cpu: u8,
    pub temperature: Option<u8>,
    pub gpu: Option<u8>,
    pub memory: u8,
    /// Seconds since it was turned on.
    pub uptime: u64,
    pub locked: bool,
    #[serde(flatten)]
    pub told: Told,
}

/// A computer in the network.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Machine {
    pub id: String,
    pub name: String,
    /// The network sees it.
    pub near: bool,
    /// Both have agreed.
    pub paired: bool,
    /// Its shell answers.
    pub online: bool,
    pub rights: Rights,
    pub health: Option<Health>,
}

/// Two computers are getting to know each other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pairing {
    pub id: String,
    pub name: String,
    /// The same on both screens; empty until the other one answers.
    pub code: String,
    /// It was asked for by the other one.
    pub theirs: bool,
    /// Agreed here, and the other one is still to agree.
    pub agreed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Links {
    pub enabled: bool,
    /// Why there is no network.
    pub trouble: String,
    pub machines: Vec<Machine>,
    pub pairing: Option<Pairing>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum LinkAsk {
    /// Look for computers.
    Find,
    Pair { id: String },
    /// Whether the codes are the same.
    Agree { yes: bool },
    Forget { id: String },
    Allow { id: String, right: Right, on: bool },
    /// How is it? The answer comes with the links.
    Look { id: String },
    Act { id: String, act: Act },
    /// A link or an absolute path of a file. Without an id it goes to the only one that is online.
    Send {
        #[serde(default)]
        id: Option<String>,
        what: String,
    },
    /// Choose a file and send it.
    Pick { id: String },
    /// The shell tells how its computer is.
    Tell { told: Told },
}

/// What the links want of the shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "link", rename_all = "lowercase")]
pub enum LinkEvent {
    Links { links: Links },
    /// Somebody looks at this computer: it is time to `Tell`.
    Asked,
    /// Another computer wants to pair, so its code has to be seen.
    Knock,
    Player { act: Act },
    /// Something to say for a moment.
    Said { title: String, detail: String, wrong: bool },
}
