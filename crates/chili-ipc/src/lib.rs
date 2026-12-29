//! Wire format: one JSON object per line over a unix socket.

pub mod link;

use std::{env, path::PathBuf};

use serde::{Deserialize, Serialize};

use link::{LinkAsk, LinkEvent};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Laptop,
    Tablet,
}

/// What the user asked for, as opposed to the [`Mode`] that is in effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModeRequest {
    /// Follow the tablet switch of the device.
    Auto,
    Laptop,
    Tablet,
    Toggle,
}

/// What to do with something that is on or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Switch {
    On,
    Off,
    Toggle,
}

/// What to do with a shell element that can be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    Show,
    Hide,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RotationRequest {
    /// Follow the accelerometer in tablet mode.
    Auto,
    /// Keep the current orientation.
    Lock,
    Normal,
    Left,
    Inverted,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyAction {
    Tap,
    Press,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Modifier {
    Shift,
    Ctrl,
    Alt,
    Super,
}

/// One key of the on-screen keyboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    /// A character, or the name of a keysym such as `BackSpace`.
    pub key: String,
    pub action: KeyAction,
    #[serde(default)]
    pub mods: Vec<Modifier>,
    /// XKB layout to look the character up in first.
    #[serde(default)]
    pub layout: String,
}

/// Parts of the shell that open on request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Panel {
    Launcher,
    Search,
    Clipboard,
    Emoji,
    Control,
    Power,
    Overview,
    Pen,
    Dashboard,
    Sound,
    Light,
    Modes,
    News,
    Clock,
    Calendar,
    Player,
    Hardware,
    Model,
    Models,
    Wifi,
    Bluetooth,
    Wallpapers,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Area {
    Screen,
    Region,
}

/// Where a picture with plans comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Clipboard,
    /// A part of the screen, taken by hand.
    Region,
    /// A file that is chosen in a dialog.
    Choose,
    /// An absolute path.
    File(String),
}

/// What the shell cannot find by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchKind {
    Folders,
    Projects,
    Clipboard,
    Emoji,
    Commands,
    Wallpapers,
}

/// A search result.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub detail: String,
    /// Name of a Material symbol.
    pub icon: String,
    pub tag: String,
    /// Uncommitted changes of a project; `None` without git.
    pub count: Option<u32>,
    pub image: Option<String>,
    /// Shell commands that open the item.
    pub run: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipboardAction {
    Copy,
    Delete,
    Wipe,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "lowercase")]
pub enum Request {
    Status,
    /// Keep the connection open and receive the state and config on every change.
    Subscribe,
    Mode {
        mode: ModeRequest,
    },
    Bar {
        bar: Visibility,
    },
    Keyboard {
        keyboard: Visibility,
    },
    Rotate {
        rotate: RotationRequest,
    },
    Key(Key),
    Panel {
        panel: Panel,
        action: Visibility,
    },
    /// A panel follows a finger over the touchpad, from 0 to 1.
    Pull {
        panel: Panel,
        amount: f64,
        /// The swipe it belongs to, by the time it began.
        #[serde(default)]
        swipe: f64,
        /// When the finger was there, to put late messages back in order.
        #[serde(default)]
        at: f64,
    },
    /// The finger is gone: the panel opens if it was pulled far enough.
    Drop {
        panel: Panel,
        /// Speed of the finger when it left, in pixels per second along the swipe.
        speed: f64,
        #[serde(default)]
        swipe: f64,
        #[serde(default)]
        at: f64,
    },
    Search {
        kind: SearchKind,
        text: String,
    },
    Clipboard {
        action: ClipboardAction,
        #[serde(default)]
        id: String,
    },
    Brightness {
        percent: u8,
    },
    /// The shell reports that a panel is open, or that none is.
    Shown {
        shown: bool,
    },
    /// The shell reports which panels it has open, for the touchpad gestures.
    /// Without the fields it only asks what is open now.
    Panels {
        #[serde(default)]
        launcher: Option<bool>,
        #[serde(default)]
        dashboard: Option<bool>,
    },
    /// Lock the screen.
    Lock,
    /// The shell reports that the screen is locked or unlocked.
    Locked {
        locked: bool,
    },
    /// The screens are off and nothing is drawn, while the programs work on.
    Server {
        server: Switch,
    },
    /// Take a screenshot and open it for drawing.
    Screenshot {
        area: Area,
    },
    /// Read plans for the calendar from a picture.
    Plan {
        from: Source,
    },
    /// Set the wallpaper to an image with an absolute path.
    Wallpaper {
        path: String,
    },
    /// The colours that the shell draws with: background, low, middle, ink, accent, alarm.
    Tube {
        colours: [String; 6],
    },
    /// Which programs open links, folders, files and the terminal.
    Defaults,
    /// Choose the program of one kind; without one the system decides again.
    Default {
        kind: String,
        #[serde(default)]
        program: Option<String>,
    },
    /// Measure the load of the computer.
    Stats,
    /// About the other computers.
    Link {
        link: LinkAsk,
    },
    /// Read the config file again.
    Reload,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Application {
    /// Name of its `.desktop` file.
    pub id: String,
    pub name: String,
    pub icon: String,
    /// How many types of a kind it says it opens.
    pub opens: usize,
}

/// How far a program was chosen for its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Set,
    /// Some types of the kind open elsewhere.
    Part,
    /// It is not installed any more.
    Missing,
    /// `xdg-open` takes whatever it finds.
    Nobody,
}

/// A kind of things, and the program that opens them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opener {
    pub id: String,
    pub title: String,
    pub choice: Choice,
    pub program: Option<Application>,
    /// Types that open in it, of those that it could open.
    pub opens: usize,
    pub total: usize,
    /// What does not work as one would think.
    pub note: String,
    /// Something to open with it: an address, a folder, or the word `terminal`.
    pub sample: String,
    /// Those that say they can open it, the most capable first.
    pub programs: Vec<Application>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    /// Bytes.
    pub used: u64,
    pub total: u64,
}

/// The processor or the graphics card.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Processor {
    pub name: String,
    pub percent: u8,
    /// Degrees Celsius; `None` without a sensor.
    pub temperature: Option<u8>,
    /// Its own memory, if it has any.
    pub memory: Option<Usage>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Disk {
    pub path: String,
    #[serde(flatten)]
    pub usage: Usage,
}

/// Bytes per second.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Network {
    pub received: u64,
    pub sent: u64,
}

/// Load of the computer since the previous request.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    pub cpu: Processor,
    /// `None` if no card reports its load.
    pub gpu: Option<Processor>,
    pub memory: Usage,
    pub disks: Vec<Disk>,
    pub network: Network,
}

/// Kind of the focused text field, as far as the keyboard cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextField {
    Text,
    Number,
    Password,
    Terminal,
}

/// Which panels of the shell are open, as the shell reports them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Panels {
    pub panel_launcher: bool,
    pub panel_dashboard: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub mode: Mode,
    /// The mode forced by the user; `None` follows the switch.
    pub forced: Option<Mode>,
    /// Position of the tablet switch; `None` if the device has no switch.
    pub switch: Option<Mode>,
    pub bar_visible: bool,
    pub keyboard_visible: bool,
    /// The focused text field; `None` if there is none or the app does not report it.
    pub text_field: Option<TextField>,
    pub rotation_locked: bool,
    /// Rotation of the built-in display in quarter turns, as in `wl_output.transform`.
    pub transform: u8,
    /// Percent; `None` without a backlight.
    pub brightness: Option<u8>,
    pub locked: bool,
    /// The screens are off and nothing is drawn, until somebody comes back.
    #[serde(default)]
    pub server: bool,
    /// A pen is in use.
    pub pen: bool,
    pub caps_lock: bool,
    pub num_lock: bool,
    pub wallpaper: Option<String>,
    /// File with the palette.
    pub scheme: Option<String>,
    /// Grows with every new palette, as the file is mostly the same one.
    #[serde(default)]
    pub scheme_count: u32,
    /// Which panels the shell has open.
    #[serde(flatten)]
    pub panels: Panels,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event<C> {
    State(State),
    Config {
        config: C,
    },
    Error {
        message: String,
    },
    Panel {
        panel: Panel,
        action: Visibility,
    },
    /// A finger pulls a panel out, from 0 to 1.
    Pull {
        panel: Panel,
        amount: f64,
        swipe: f64,
        at: f64,
    },
    /// The finger is gone; the speed is in pixels per second along the swipe.
    Drop {
        panel: Panel,
        speed: f64,
        swipe: f64,
        at: f64,
    },
    Lock {
        locked: bool,
    },
    Screenshot {
        area: Area,
    },
    Plan {
        from: Source,
    },
    Results {
        kind: SearchKind,
        text: String,
        items: Vec<Item>,
    },
    Stats(Stats),
    Link(LinkEvent),
    Defaults {
        openers: Vec<Opener>,
        /// Everything that is installed.
        programs: Vec<Application>,
    },
}

/// `$CHILI_SOCKET`, or `chili.sock` in the runtime directory.
pub fn socket_path() -> Option<PathBuf> {
    if let Some(path) = env::var_os("CHILI_SOCKET") {
        return Some(path.into());
    }
    env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("chili.sock"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_keep_their_wire_format() {
        let cases = [
            (Request::Subscribe, r#"{"cmd":"subscribe"}"#),
            (
                Request::Mode {
                    mode: ModeRequest::Auto,
                },
                r#"{"cmd":"mode","mode":"auto"}"#,
            ),
        ];
        for (request, json) in cases {
            assert_eq!(serde_json::to_string(&request).unwrap(), json);
            assert_eq!(serde_json::from_str::<Request>(json).unwrap(), request);
        }
    }

    #[test]
    fn state_is_flat() {
        let event: Event<()> = Event::State(State {
            switch: Some(Mode::Laptop),
            bar_visible: true,
            ..State::default()
        });
        assert_eq!(
            serde_json::to_string(&event).unwrap(),
            r#"{"type":"state","mode":"laptop","forced":null,"switch":"laptop","bar_visible":true,"keyboard_visible":false,"text_field":null,"rotation_locked":false,"transform":0,"brightness":null,"locked":false,"server":false,"pen":false,"caps_lock":false,"num_lock":false,"wallpaper":null,"scheme":null,"scheme_count":0,"panel_launcher":false,"panel_dashboard":false}"#
        );
    }
}
