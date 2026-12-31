//! The other computers of the same person.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Key;

/// What another computer may do here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Right {
    /// The clipboard goes both ways.
    Clipboard,
    /// The notes are the same on both, but for the secret ones.
    Notes,
    /// The plans of the calendar are the same on both.
    Plans,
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
    /// It sees the screen of this computer and hears it.
    Screen,
    /// The notifications are seen on both, and answered on either.
    Notices,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rights {
    pub clipboard: bool,
    pub notes: bool,
    pub plans: bool,
    pub links: bool,
    pub files: bool,
    pub look: bool,
    pub control: bool,
    pub hands: bool,
    pub screen: bool,
    pub notices: bool,
}

impl Default for Rights {
    fn default() -> Self {
        Self { clipboard: true, notes: true, plans: true, links: true, files: true, look: true, control: true, hands: false, screen: false, notices: true }
    }
}

impl Rights {
    pub const ALL: [Right; 10] = [Right::Clipboard, Right::Notices, Right::Notes, Right::Plans, Right::Links, Right::Files, Right::Look, Right::Control, Right::Hands, Right::Screen];
    /// A phone hears the notifications, and does not tell its own.
    pub const PHONE: [Right; 9] = [Right::Clipboard, Right::Notices, Right::Notes, Right::Plans, Right::Links, Right::Files, Right::Look, Right::Control, Right::Hands];

    /// What is asked about a computer or a phone.
    pub fn of(phone: bool) -> &'static [Right] {
        if phone { &Self::PHONE } else { &Self::ALL }
    }

    pub fn has(&self, right: Right) -> bool {
        match right {
            Right::Clipboard => self.clipboard,
            Right::Notes => self.notes,
            Right::Plans => self.plans,
            Right::Links => self.links,
            Right::Files => self.files,
            Right::Look => self.look,
            Right::Control => self.control,
            Right::Hands => self.hands,
            Right::Screen => self.screen,
            Right::Notices => self.notices,
        }
    }

    pub fn set(&mut self, right: Right, on: bool) {
        *match right {
            Right::Clipboard => &mut self.clipboard,
            Right::Notes => &mut self.notes,
            Right::Plans => &mut self.plans,
            Right::Links => &mut self.links,
            Right::Files => &mut self.files,
            Right::Look => &mut self.look,
            Right::Control => &mut self.control,
            Right::Hands => &mut self.hands,
            Right::Screen => &mut self.screen,
            Right::Notices => &mut self.notices,
        } = on;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Act {
    Lock,
    Sleep,
    /// Its server mode begins.
    Serve,
    /// Its screens are lit again.
    Light,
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

/// Which notification of a computer: its number, and when it came there. Numbers begin anew with the shell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub id: u32,
    pub came: u64,
}

/// A notification as the computers tell it to each other.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notice {
    pub mark: Mark,
    pub app: String,
    pub title: String,
    pub body: String,
    /// A small PNG in letters.
    pub picture: Option<String>,
    /// Keys and labels.
    pub actions: Vec<(String, String)>,
    pub urgent: bool,
    pub timeout: i32,
    pub transient: bool,
    pub resident: bool,
    /// It takes a written answer, with this hint.
    pub reply: Option<String>,
    /// It is in place of the one with the same number.
    pub again: bool,
}

/// What was done on one computer with a notification of another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "deed", rename_all = "lowercase")]
pub enum Deed {
    Close,
    /// It was clicked.
    Open,
    Act { key: String },
    Reply { text: String },
}

/// A note as the computers tell it to each other. A secret one is never told.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub id: String,
    pub text: String,
    /// When it was begun and changed, in seconds since 1970.
    pub at: i64,
    pub edited: i64,
    /// How often each computer has changed it.
    pub clock: BTreeMap<String, u64>,
    /// It was thrown away, and has no words any more.
    pub gone: bool,
    /// Another one was written to at the same time, and this is what was there instead.
    pub twin: bool,
}

/// What was read from a picture. The plans themselves come before it, as all of them do.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Found {
    /// Of the one who has asked, to know which picture it was.
    pub number: String,
    pub plans: Vec<String>,
    /// The name of the first one.
    pub title: String,
    /// Why there are none.
    pub trouble: Option<String>,
    /// There is no model there, so another computer may be asked.
    pub blind: bool,
}

/// What the pointer carries from one computer to another: what a program has given to be dragged.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Load {
    /// The link gives it. The one that comes back is known by it.
    pub id: String,
    /// What is told of it.
    pub title: String,
    pub link: String,
    pub text: String,
    pub html: String,
    /// The files and the folders, each after the folder it is in.
    pub files: Vec<Thing>,
    /// Where the files are on this computer. The other one does not hear of it.
    pub paths: Vec<String>,
}

/// A file or a folder that is carried.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Thing {
    /// With the folders it is in, and `/` between them.
    pub name: String,
    pub size: u64,
    pub folder: bool,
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
    /// It is in the server mode. An older one does not tell, and does not know how to begin it.
    pub server: bool,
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

/// A screen that is seen on another computer has a rim of its own so wide. The video leaves it out.
pub const RIM: u32 = 5;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Low,
    #[default]
    Medium,
    High,
}

/// Where the sound of a computer is heard whose screen is seen on another one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sound {
    /// Only where it is seen.
    Here,
    /// Only where it comes from.
    There,
    #[default]
    Both,
}

/// Which screen of the other computer is seen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Screen {
    /// The one on its monitor.
    #[default]
    Same,
    /// One more, that only is here.
    Second,
    /// The only one: its monitors are off meanwhile.
    Only,
}

/// How the screens of other computers are seen here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stream {
    /// In a second.
    pub frames: u32,
    pub quality: Quality,
    pub sound: Sound,
    pub screen: Screen,
}

impl Stream {
    pub const FRAMES: [u32; 3] = [30, 60, 120];
}

impl Default for Stream {
    fn default() -> Self {
        Self { frames: 120, quality: Quality::default(), sound: Sound::default(), screen: Screen::default() }
    }
}

/// Another computer sees a screen of this one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Watcher {
    pub id: String,
    /// The one that has the rim, if there is one.
    pub screen: String,
}

/// The screen of another computer is seen here.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    pub id: String,
    /// It has come, and is no more only asked for.
    pub there: bool,
}

/// A computer in the network.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Machine {
    pub id: String,
    pub name: String,
    /// It has the app for Android, and no edges to go over.
    #[serde(default)]
    pub phone: bool,
    /// The network sees it.
    pub near: bool,
    /// Both have agreed.
    pub paired: bool,
    /// Its shell answers.
    pub online: bool,
    pub rights: Rights,
    /// Its notifications do not come here, though those of this one may go there.
    #[serde(default)]
    pub muted: bool,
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
    #[serde(default)]
    pub view: Option<View>,
    /// The computer that sees the screen of this one.
    #[serde(default)]
    pub watcher: Option<Watcher>,
    #[serde(default)]
    pub stream: Stream,
    /// The computer whose sound is heard here, without its screen.
    #[serde(default)]
    pub hears: Option<View>,
    /// The computer where the sound of this one is heard.
    #[serde(default)]
    pub casts: Option<View>,
}

impl Links {
    /// A screen is seen on another computer. Then no edge leads there: it would be left by accident.
    pub fn streams(&self) -> bool {
        self.view.is_some() || self.watcher.is_some()
    }
}

/// A file that another computer or a phone sends here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Parcel {
    pub id: String,
    /// The name of the one who sends it.
    pub from: String,
    pub name: String,
    pub size: u64,
    /// Where it lies, or is going to lie.
    pub path: String,
    /// The folder it was asked to be saved in.
    pub to: Option<String>,
    pub stage: Stage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "lowercase")]
pub enum Stage {
    /// Nobody has said yet whether it is wanted.
    Offered,
    /// So much of it is here, from 0 to 1.
    Coming { part: f32 },
    /// It is here, but in no folder of the person.
    Here,
    Saved,
    /// Why it did not come.
    Failed { why: String },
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
    /// Its notifications do not come here any more, or come again.
    Mute { id: String, on: bool },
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
    /// Shows the screen of another computer here, or closes it.
    View {
        #[serde(default)]
        id: Option<String>,
    },
    /// How the screens of other computers are seen here. What is not named stays as it is.
    Stream {
        #[serde(default)]
        frames: Option<u32>,
        #[serde(default)]
        quality: Option<Quality>,
        #[serde(default)]
        sound: Option<Sound>,
        #[serde(default)]
        screen: Option<Screen>,
    },
    /// Nobody sees the screen of this computer any more.
    Hide,
    /// The sound of another computer is heard here and not there, or no more.
    Listen {
        #[serde(default)]
        id: Option<String>,
    },
    /// The sound of this computer is heard there and not here, or no more.
    Cast {
        #[serde(default)]
        id: Option<String>,
    },
    /// The mouse has come over the edge to it, at this part of the edge, and carries something.
    Edge {
        id: String,
        part: f32,
        #[serde(default)]
        load: Option<Load>,
    },
    /// What another computer has carried here was let go.
    Dropped,
    /// No program has taken these files, so they go to the downloads.
    Keep { id: String },
    /// A file that was offered may come. It is saved in this folder, or waits for one.
    Take {
        id: String,
        #[serde(default)]
        to: Option<String>,
    },
    /// The same for some of them, and the folder is chosen with a dialog, or is that of the downloads.
    Save { ids: Vec<String>, choose: bool },
    /// It is not wanted, also when it is on the way.
    Refuse { id: String },
    /// A program has it, so nothing more is to be done with it.
    Release { id: String },
    /// The hands come back.
    Home,
    /// These notes have changed. Without an id they go to all who share them.
    Notes {
        #[serde(default)]
        id: Option<String>,
        notes: Vec<Note>,
    },
    /// The same for the plans of the calendar, each written as a note.
    Plans {
        #[serde(default)]
        id: Option<String>,
        plans: Vec<Note>,
    },
    /// Another computer has a model that may read plans from this picture. It is in letters.
    Read { id: String, number: String, data: String },
    /// What was read from the picture of another device.
    Found { id: String, found: Found },
    /// These reminders were closed by hand, so nobody else has to show them.
    Seen {
        #[serde(default)]
        id: Option<String>,
        keys: Vec<String>,
    },
    /// The shell tells how its computer is.
    Tell { told: Told },
    /// A notification came here. All who share them see it.
    Notice { notice: Notice },
    /// Only these are still here. Without an id everybody hears it.
    Living {
        #[serde(default)]
        id: Option<String>,
        living: Vec<Mark>,
    },
    /// Something was done here with a notification of that computer.
    Deed { id: String, mark: Mark, done: Deed },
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
    /// Typed on a phone.
    Keys { keys: Vec<Key> },
    /// Another computer has these.
    Notes { notes: Vec<Note> },
    /// The same for the plans.
    Plans { plans: Vec<Note> },
    /// Another device wants to have plans read from this picture.
    Read { id: String, number: String, data: String },
    /// What another computer has read from a picture of this one.
    Found { id: String, found: Found },
    /// These reminders were closed there.
    Seen { keys: Vec<String> },
    /// A notification of another computer.
    Notice { id: String, name: String, notice: Notice },
    /// Only these of its notifications are still there.
    Living { id: String, living: Vec<Mark> },
    /// Something was done there with a notification of this computer.
    Deed { mark: Mark, done: Deed },
    /// The pointer comes in over this edge, and carries something.
    Enter {
        side: Side,
        part: f32,
        #[serde(default)]
        load: Option<Load>,
    },
    /// So much of the files that are carried is here, from 0 to 1.
    Loaded { id: String, part: f32 },
    /// The files do not come.
    Lost { id: String },
    /// A file is offered, or it is different with one that was.
    Parcel { parcel: Parcel },
    /// Nothing is known of it any more.
    Forgotten { id: String },
    /// The button that holds the load was let go: it falls here, or it has left with the hands.
    Drop { here: bool },
    /// Something to say for a moment.
    Said { title: String, detail: String, wrong: bool },
}
