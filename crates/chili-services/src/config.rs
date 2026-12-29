use std::{
    collections::BTreeMap,
    env, fs, io,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub theme: Theme,
    pub frame: Frame,
    pub bar: Bar,
    pub overview: Overview,
    pub dock: Dock,
    pub keyboard: Keyboard,
    pub tablet: Tablet,
    pub rotation: Rotation,
    pub projects: Projects,
    pub clipboard: Clipboard,
    pub calendar: Calendar,
    pub link: Link,
    pub wallpaper: Wallpaper,
    pub lock: Lock,
    pub idle: Idle,
    pub power: Power,
    pub notifications: Notifications,
    pub toasts: Toasts,
    pub pen: Pen,
    /// Of the music in the launcher, which is gone: older files with it are still read.
    #[serde(skip_serializing)]
    pub nia: serde::de::IgnoredAny,
    /// Around the pen or the fingers, by the program under them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub menu: Vec<Menu>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Theme {
    /// A file with a palette. Made from the wallpaper if empty.
    pub scheme: String,
    pub mode: Mode,
    pub style: Style,
    /// Those that take the colours of the shell.
    pub programs: Vec<Program>,
    /// Command to run after the colours change. Gets them in the file `$CHILI_SCHEME`.
    pub hook: String,
}

/// What can take the colours of the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Program {
    Terminals,
    Kitty,
    Gtk,
    Qt,
    Hyprland,
    Firefox,
    Telegram,
    Neovim,
    Btop,
    Cava,
    Fuzzel,
    Hyprfm,
    Kamina,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    Calm,
    Accents,
    Vibrant,
    Expressive,
    Neutral,
    Monochrome,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Frame {
    pub thickness: u8,
    pub rounding: u8,
    /// Hyprland draws the edges of the windows like those of the panels.
    pub windows: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bar {
    /// Hide the bar until the pointer touches the left edge or a swipe pins it.
    pub autohide: bool,
    pub workspaces: u8,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Overview {
    /// Names of special workspaces that are shown even when they are empty.
    pub special: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Dock {
    /// Desktop entry ids that come first in the menu of apps of a tablet.
    pub apps: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Keyboard {
    /// Show the keyboard in tablet mode when a program with a text field in focus is touched. Off,
    /// it comes only by hand: many programs keep a field in focus whatever is touched in them.
    pub auto: bool,
    /// XKB layouts. The shell has keys for `us` and `ru`.
    pub layouts: Vec<String>,
    pub split: bool,
    pub scale: f64,
    /// How loud the keys are, from 0 to 1.
    pub sound: f64,
    /// Guess the word that is typed.
    pub suggest: bool,
    /// Let a language model guess it, by layout. Without one there is only the list of words.
    pub neural_us: bool,
    pub neural_ru: bool,
    /// The models: links to Hugging Face.
    pub model_us: String,
    pub model_ru: String,
    /// Remember the words that are typed, to offer them.
    pub learn: bool,
    /// Classes of the windows that get the signs of a command line there.
    pub terminals: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tablet {
    /// Where the status of a tablet is while its screen is wide. On a tall one it is at the top.
    pub side: Side,
    /// A swipe up from the bottom brings the programs instead of the desks.
    pub swipe: bool,
    /// Three fingers over the screen go to the desk beside, in any mode.
    pub desks: bool,
    /// Firefox asks all sites for their mobile version in tablet mode, but for those that its button
    /// has chosen otherwise.
    pub mobile: bool,
    /// The classes of windows where a finger that rests presses the right button.
    pub hold: Vec<String>,
}

impl Default for Tablet {
    fn default() -> Self {
        Self { side: Side::default(), swipe: false, desks: true, mobile: false, hold: vec!["org.telegram.desktop".into()] }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    #[default]
    Right,
}

/// The quarter turns of a display, as in `wl_output.transform`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Turn {
    #[default]
    Normal,
    Left,
    Inverted,
    Right,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rotation {
    pub auto: bool,
    /// How the display stands in laptop mode, and in tablet mode until a sensor tells more.
    pub laptop: Turn,
    /// Output to rotate; empty for the built-in display.
    pub output: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Projects {
    /// Every directory inside these ones is a project.
    pub dirs: Vec<String>,
    /// Shell command that opens a project, started in its directory.
    pub open: String,
    /// Commands to open instead, by project name or kind.
    pub sets: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Clipboard {
    pub history: bool,
    /// The history is cleared with the lock, with sleep and between the sessions.
    pub forget: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Calendar {
    /// The server of the model that reads plans from pictures, as OpenAI and llama.cpp speak.
    pub reader: String,
    /// The name of the model there. Empty for the first one that sees pictures.
    pub model: String,
    /// The language of what is read, such as "Russian". Empty for that of the picture.
    pub language: String,
    /// Look for the places on OpenStreetMap and show them on a map.
    pub maps: bool,
}

/// The other computers of the same person.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Link {
    /// Be there for them in the network of Tailscale.
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Wallpaper {
    /// Turn off to draw it with another program.
    pub enabled: bool,
    /// Where the pictures to choose from are.
    pub dirs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lock {
    pub before_sleep: bool,
    /// Also accept a finger. Needs fprintd.
    pub fingerprint: bool,
    /// How loud the lock shuts and opens, from 0 to 1.
    pub sound: f64,
}

/// Seconds without input; zero turns the action off.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Idle {
    pub lock: u32,
    pub screen_off: u32,
    pub sleep: u32,
    pub sleep_on_battery: u32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Power {
    /// What the power button of the computer does.
    pub button: PowerButton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PowerButton {
    /// Locks the screen and falls asleep.
    #[default]
    Sleep,
    Lock,
    /// The power menu.
    Menu,
    /// What logind is told to do.
    System,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Notifications {
    /// Seconds a notification stays on the screen unless it asks for other.
    pub timeout: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pen {
    /// Command for handwritten notes.
    pub notes: String,
    /// Fingers touch the shell, and only the pen touches the programs.
    pub only: bool,
    /// A dot under the pen instead of the arrow.
    pub dot: bool,
    /// A light line after the pen while it does not touch.
    pub trail: bool,
    /// The button that opens the menu.
    pub button: PenButton,
    /// Two resting fingers open the menu.
    pub fingers: bool,
    /// The pressure that draws at all, and the one that draws in full, from 0 to 1.
    pub light: f64,
    pub hard: f64,
}

/// A button at the side of the pen, or its eraser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PenButton {
    First,
    Second,
    Eraser,
    None,
}

/// What is around the pen or the fingers over some programs, instead of what the shell offers.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Menu {
    /// Parts of the names of the windows. `shell` stands for the shell, `*` for any program.
    pub programs: Vec<String>,
    pub items: Vec<MenuItem>,
}

/// It has one of `keys`, `run` and `shell`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MenuItem {
    pub icon: String,
    pub title: String,
    /// Keys for the program, like `ctrl+shift+z`.
    pub keys: String,
    /// A command.
    pub run: String,
    /// Something of the shell, like `overview`.
    pub shell: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Toasts {
    pub show: Vec<Toast>,
}

/// What short messages tell about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Toast {
    Layout,
    Locks,
    Sound,
    Power,
    Connections,
    Modes,
}

impl Default for Toasts {
    fn default() -> Self {
        Self {
            show: vec![
                Toast::Layout,
                Toast::Locks,
                Toast::Sound,
                Toast::Power,
                Toast::Connections,
                Toast::Modes,
            ],
        }
    }
}

impl Default for Pen {
    fn default() -> Self {
        Self {
            notes: "rnote".into(),
            only: false,
            dot: true,
            trail: true,
            button: PenButton::First,
            fingers: true,
            light: 0.0,
            hard: 1.0,
        }
    }
}

impl Default for Wallpaper {
    fn default() -> Self {
        Self {
            enabled: true,
            dirs: vec!["~/Pictures/Wallpapers".into()],
        }
    }
}

impl Default for Lock {
    fn default() -> Self {
        Self {
            before_sleep: true,
            fingerprint: false,
            sound: 0.6,
        }
    }
}

impl Default for Idle {
    fn default() -> Self {
        Self {
            lock: 600,
            screen_off: 660,
            sleep: 0,
            sleep_on_battery: 1200,
        }
    }
}

impl Default for Notifications {
    fn default() -> Self {
        Self { timeout: 5 }
    }
}

impl Default for Projects {
    fn default() -> Self {
        Self {
            dirs: vec!["~/Projects".into()],
            open: "xdg-terminal-exec".into(),
            sets: BTreeMap::new(),
        }
    }
}

impl Default for Clipboard {
    fn default() -> Self {
        Self { history: true, forget: true }
    }
}

impl Default for Calendar {
    fn default() -> Self {
        Self { reader: "http://127.0.0.1:8080".into(), model: String::new(), language: String::new(), maps: true }
    }
}

impl Default for Keyboard {
    fn default() -> Self {
        Self {
            auto: false,
            layouts: vec!["us".into(), "ru".into()],
            split: false,
            scale: 1.0,
            sound: 0.5,
            suggest: true,
            neural_us: false,
            neural_ru: false,
            model_us: "https://huggingface.co/onnx-community/SmolLM2-135M-ONNX".into(),
            model_ru: "https://huggingface.co/onnx-community/rugpt3small_based_on_gpt2-ONNX".into(),
            learn: true,
            terminals: [
                "kitty",
                "foot",
                "footclient",
                "Alacritty",
                "com.mitchellh.ghostty",
                "org.wezfurlong.wezterm",
                "org.kde.konsole",
                "org.gnome.Console",
                "org.gnome.Ptyxis",
                "org.gnome.Terminal",
                "xterm",
            ]
            .map(String::from)
            .to_vec(),
        }
    }
}

impl Default for Rotation {
    fn default() -> Self {
        Self {
            auto: true,
            laptop: Turn::Normal,
            output: String::new(),
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            scheme: String::new(),
            mode: Mode::Dark,
            style: Style::Calm,
            programs: Vec::new(),
            hook: String::new(),
        }
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            thickness: 10,
            rounding: 24,
            windows: true,
        }
    }
}

impl Default for Bar {
    fn default() -> Self {
        Self {
            autohide: true,
            workspaces: 5,
        }
    }
}

impl Config {
    /// A missing file is not an error: every setting has a default.
    pub fn load(path: &Path) -> Result<Self> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
            Err(error) => {
                return Err(error).with_context(|| format!("cannot read {}", path.display()));
            }
        };
        Self::parse(&text).with_context(|| format!("cannot use {}", shorten_home(path)))
    }

    fn parse(text: &str) -> Result<Self> {
        let mut config: Self = toml::from_str(text).map_err(|error| explain(&error, text))?;
        config.bar.workspaces = config.bar.workspaces.clamp(1, 10);
        config.keyboard.scale = config.keyboard.scale.clamp(0.6, 1.6);
        config.pen.light = config.pen.light.clamp(0.0, 0.5);
        config.pen.hard = config.pen.hard.clamp(config.pen.light + 0.1, 1.0);
        if config.keyboard.layouts.is_empty() {
            config.keyboard.layouts = Keyboard::default().layouts;
        }
        config.theme.scheme = expand_home(&config.theme.scheme)
            .to_string_lossy()
            .into_owned();
        Ok(config)
    }
}

/// Fits into a toast, unlike the original message with a piece of the file.
fn explain(error: &toml::de::Error, text: &str) -> anyhow::Error {
    let before = error.span().and_then(|span| text.get(..span.start));
    match before {
        Some(before) => {
            let line = before.matches('\n').count() + 1;
            anyhow!("line {line}: {}", error.message())
        }
        None => anyhow!("{}", error.message()),
    }
}

pub fn expand_home(path: &str) -> PathBuf {
    match (path.strip_prefix("~/"), env::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => path.into(),
    }
}

pub fn shorten_home(path: &Path) -> String {
    match env::home_dir().and_then(|home| path.strip_prefix(home).ok().map(Path::to_owned)) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// `$CHILI_CONFIG`, or `chili-shell/config.toml` in the user's config directory.
pub fn path() -> Result<PathBuf> {
    if let Some(path) = env::var_os("CHILI_CONFIG") {
        return Ok(path.into());
    }
    Ok(home()?.join("chili-shell/config.toml"))
}

/// The user's config directory.
pub fn home() -> Result<PathBuf> {
    Ok(match env::var_os("XDG_CONFIG_HOME") {
        Some(dir) => PathBuf::from(dir),
        None => env::home_dir()
            .context("home directory is unknown")?
            .join(".config"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_config_keeps_other_defaults() {
        let config = Config::parse("[bar]\nautohide = false").unwrap();
        assert!(!config.bar.autohide);
        assert_eq!(config.bar.workspaces, 5);
        assert_eq!(config.frame, Frame::default());
    }

    #[test]
    fn typos_are_reported() {
        let error = Config::parse("[bar]\nautohid = true").unwrap_err();
        assert!(
            error
                .to_string()
                .starts_with("line 2: unknown field `autohid`")
        );
    }

    #[test]
    fn the_old_section_of_nia_is_ignored() {
        let config = Config::parse("[nia]\nserver = \"http://127.0.0.1:8765\"").unwrap();
        assert_eq!(config, Config::default());
    }

    #[test]
    fn menus_are_read() {
        let text = "[[menu]]\nprograms = [\"krita\"]\nitems = [{ icon = \"undo\", title = \"Undo\", keys = \"ctrl+z\" }]";
        let config = Config::parse(text).unwrap();
        assert_eq!(config.menu[0].programs, ["krita"]);
        assert_eq!(config.menu[0].items[0].keys, "ctrl+z");
    }

    #[test]
    fn home_is_expanded() {
        let config = Config::parse("[theme]\nscheme = \"~/scheme.json\"").unwrap();
        assert!(config.theme.scheme.starts_with('/'));
    }

    #[test]
    fn shipped_example_matches_the_defaults() {
        let example = include_str!("../../../config.example.toml");
        assert_eq!(Config::parse(example).unwrap(), Config::parse("").unwrap());
    }
}
