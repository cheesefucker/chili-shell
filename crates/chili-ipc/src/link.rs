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
    /// Its mouse, keys and pen work here. Whoever types here can do everything.
    Hands,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rights {
    pub clipboard: bool,
    pub links: bool,
    pub files: bool,
    pub look: bool,
    pub control: bool,
    pub hands: bool,
}

impl Default for Rights {
    fn default() -> Self {
        Self { clipboard: true, links: true, files: true, look: true, control: true, hands: false }
    }
}

impl Rights {
    pub const ALL: [Right; 6] = [Right::Clipboard, Right::Links, Right::Files, Right::Look, Right::Control, Right::Hands];

    pub fn has(&self, right: Right) -> bool {
        match right {
            Right::Clipboard => self.clipboard,
            Right::Links => self.links,
            Right::Files => self.files,
            Right::Look => self.look,
            Right::Control => self.control,
            Right::Hands => self.hands,
        }
    }

    pub fn set(&mut self, right: Right, on: bool) {
        *match right {
            Right::Clipboard => &mut self.clipboard,
            Right::Links => &mut self.links,
            Right::Files => &mut self.files,
            Right::Look => &mut self.look,
            Right::Control => &mut self.control,
            Right::Hands => &mut self.hands,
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

/// Where another computer stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    Right,
    Above,
    Below,
}

impl Side {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Above, Self::Below];

    /// Where this one stands for the other.
    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            Self::Above => Self::Below,
            Self::Below => Self::Above,
        }
    }
}

/// The hands of this computer are on another one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Away {
    pub id: String,
    pub name: String,
    /// The pen draws there.
    pub tablet: bool,
    /// They have arrived, and are no more only on the way.
    pub there: bool,
    /// The part of the glass that stands for its screen, once it is known.
    pub part: Option<[f32; 2]>,
    /// The button that brings the pen back is held.
    pub held: bool,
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
    /// The mouse goes there over this edge.
    pub side: Option<Side>,
    /// The hands can go there or come from there right now, or are on it already.
    #[serde(default)]
    pub open: bool,
    /// Milliseconds to it and back.
    #[serde(default)]
    pub ping: Option<u16>,
    /// Why it did not answer last time.
    pub trouble: String,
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

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Links {
    pub enabled: bool,
    /// Why there is no network.
    pub trouble: String,
    pub machines: Vec<Machine>,
    pub pairing: Option<Pairing>,
    pub away: Option<Away>,
    /// The computer whose hands are here.
    pub guest: Option<String>,
    /// The screen that its pen and its fingers are on.
    pub drawn: Option<String>,
    /// Its hands have gone, and nobody has touched the mouse of this one since then.
    pub quiet: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// Where it stands.
    Place { id: String, side: Option<Side> },
    /// The mouse, the keys or the pen go to another computer, or come back from there.
    Steer {
        #[serde(default)]
        id: Option<String>,
        #[serde(default)]
        tablet: bool,
    },
    /// The mouse has come over the edge to it, at this part of the edge.
    Edge { id: String, part: f32 },
    /// The hands come back.
    Home,
    /// The shell tells how its computer is.
    Tell { told: Told },
}

/// What the links want of the shell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "link", rename_all = "lowercase")]
pub enum LinkEvent {
    Links { links: Links },
    /// Somebody looks at this computer: it is time to `Tell`.
    Asked,
    /// Another computer wants to pair, so its code has to be seen.
    Knock,
    Player { act: Act },
    /// The pointer comes in over this edge.
    Enter { side: Side, part: f32 },
    /// Something to say for a moment.
    Said { title: String, detail: String, wrong: bool },
}
