//! What stands around the pen or the fingers: for the program under them, or for the shell. The
//! config replaces what is here.

use chili_ipc::{Area, Key, KeyAction, Modifier, Request};
use chili_services::config::MenuItem;

use super::{apps, hyprland, tools};
use crate::{settings::prefs::Prefs, shell::Shell};

/// No more fit around the middle.
pub const MOST: usize = 8;

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Keys(String),
    Run(String),
    Shell(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub icon: String,
    pub title: String,
    pub act: Act,
}

/// The icon, the title and the keys, or with `:` before it something of the shell.
type Line = (&'static str, &'static str, &'static str);

/// The menus that the first ring leads to, in its order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part {
    Programs,
    /// Of the program under the hand.
    Program,
    Edit,
    Shell,
    Pen,
    Window,
}

impl Part {
    /// What there is for a hand over a window or beside one, with a pen in it or without.
    pub fn all(window: bool, pen: bool) -> Vec<Self> {
        [Self::Programs, Self::Program, Self::Edit, Self::Shell, Self::Pen, Self::Window]
            .into_iter()
            .filter(|part| match part {
                Self::Program | Self::Edit | Self::Window => window,
                Self::Pen => pen,
                Self::Programs | Self::Shell => true,
            })
            .collect()
    }

    /// The icon and the title.
    pub fn look(self) -> (&'static str, &'static str) {
        match self {
            Self::Programs => ("apps", "Programs"),
            Self::Program => ("open_in_new", "Program"),
            Self::Edit => ("content_copy", "Edit"),
            Self::Shell => ("chili", "Shell"),
            Self::Pen => ("stylus", "Pen"),
            Self::Window => ("select_window", "Window"),
        }
    }
}

const SHELL: &[Line] = &[
    ("tune", "Controls", ":control"),
    ("keyboard", "Keyboard", ":keyboard"),
    ("content_paste", "Clipboard", ":clipboard"),
    ("settings", "Settings", ":settings"),
    ("power_settings_new", "Power", ":power"),
    ("lock", "Lock", ":lock"),
    ("notifications", "News", ":notes"),
    ("select_window", "Windows", ":overview"),
];

const PEN: &[Line] = &[
    ("draw", "Draw", ":draw"),
    ("stylus_note", "Note", ":note"),
    ("screenshot_region", "Cut out", ":region"),
    ("touch_app", "Only pen", ":only"),
    ("settings", "Settings", ":pen"),
];

const WINDOW: &[Line] = &[
    ("fullscreen", "Full", ":full"),
    ("chevron_right", "Next desk", ":right"),
    ("zoom_in", "Larger", ":larger"),
    ("open_in_new", "Float", ":float"),
    ("close", "Close", ":close"),
    ("zoom_out", "Smaller", ":smaller"),
    ("chevron_left", "Last desk", ":left"),
    ("fit_screen", "Maximize", ":maximize"),
];

const EDIT: &[Line] = &[
    ("content_copy", "Copy", "ctrl+c"),
    ("content_paste", "Paste", "ctrl+v"),
    ("redo", "Redo", "ctrl+shift+z"),
    ("select_all", "All", "ctrl+a"),
    ("mouse", "Menu", ":menu"),
    ("delete", "Delete", "Delete"),
    ("undo", "Undo", "ctrl+z"),
    ("content_cut", "Cut", "ctrl+x"),
];

/// The keys of the others mean something else in a terminal.
const EDIT_TERMINAL: &[Line] = &[
    ("content_copy", "Copy", "ctrl+shift+c"),
    ("content_paste", "Paste", "ctrl+shift+v"),
    ("mouse", "Menu", ":menu"),
    ("backspace", "Delete", "BackSpace"),
];

const ANY: &[Line] = &[
    ("open_in_new", "New window", ":new"),
    ("search", "Find", "ctrl+f"),
    ("zoom_in", "Larger", "ctrl+equal"),
    ("refresh", "Reload", "F5"),
    ("zoom_out", "Smaller", "ctrl+minus"),
    ("download", "Save", "ctrl+s"),
];

const BROWSER: &[Line] = &[
    ("refresh", "Reload", "ctrl+r"),
    ("arrow_forward", "Forward", "alt+Right"),
    ("add", "New tab", "ctrl+t"),
    ("zoom_in", "Larger", "ctrl+equal"),
    ("close", "Close tab", "ctrl+w"),
    ("zoom_out", "Smaller", "ctrl+minus"),
    ("arrow_back", "Back", "alt+Left"),
    ("search", "Find", "ctrl+f"),
];

const TERMINAL: &[Line] = &[
    ("arrow_upward", "Last", "Up"),
    ("keyboard_return", "Enter", "Return"),
    ("open_in_new", "New window", ":new"),
    ("stop_circle", "Stop", "ctrl+c"),
    ("refresh", "Clear", "ctrl+l"),
    ("keyboard_tab", "Tab", "Tab"),
];

const RNOTE: &[Line] = &[
    ("ink_pen", "Pen", "ctrl+1"),
    ("redo", "Redo", "ctrl+shift+z"),
    ("shapes", "Shapes", "ctrl+2"),
    ("lasso_select", "Select", "ctrl+5"),
    ("fullscreen", "Full", "F11"),
    ("text_fields", "Text", "ctrl+3"),
    ("undo", "Undo", "ctrl+z"),
    ("ink_eraser", "Eraser", "ctrl+4"),
];

const XOURNAL: &[Line] = &[
    ("ink_pen", "Pen", "ctrl+shift+p"),
    ("redo", "Redo", "ctrl+y"),
    ("ink_highlighter", "Marker", "ctrl+shift+h"),
    ("lasso_select", "Select", "ctrl+shift+g"),
    ("fullscreen", "Full", "F11"),
    ("drag_pan", "Hand", "ctrl+shift+a"),
    ("undo", "Undo", "ctrl+z"),
    ("ink_eraser", "Eraser", "ctrl+shift+e"),
];

const GIMP: &[Line] = &[
    ("brush", "Brush", "p"),
    ("redo", "Redo", "ctrl+y"),
    ("colorize", "Pick", "o"),
    ("lasso_select", "Select", "f"),
    ("fit_screen", "Fit", "ctrl+shift+j"),
    ("swap_horiz", "Colours", "x"),
    ("undo", "Undo", "ctrl+z"),
    ("ink_eraser", "Eraser", "shift+e"),
];

const KRITA: &[Line] = &[
    ("brush", "Brush", "b"),
    ("redo", "Redo", "ctrl+shift+z"),
    ("add", "Larger", "bracketright"),
    ("swap_horiz", "Colours", "x"),
    ("fullscreen", "Canvas", "Tab"),
    ("select_all", "Unselect", "ctrl+shift+a"),
    ("undo", "Undo", "ctrl+z"),
    ("ink_eraser", "Eraser", "e"),
];

const KNOWN: &[(&[&str], &[Line])] = &[
    (&["rnote"], RNOTE),
    (&["xournalpp"], XOURNAL),
    (&["gimp"], GIMP),
    (&["krita"], KRITA),
    (&["firefox", "chromium", "chrome", "brave", "librewolf", "zen", "vivaldi", "epiphany"], BROWSER),
    (&["kitty", "alacritty", "foot", "ghostty", "wezterm", "konsole", "terminal"], TERMINAL),
];

fn made(lines: &[Line]) -> Vec<Item> {
    lines
        .iter()
        .map(|(icon, title, what)| Item {
            icon: (*icon).into(),
            title: (*title).into(),
            act: match what.strip_prefix(':') {
                Some(name) => Act::Shell(name.into()),
                None => Act::Keys((*what).into()),
            },
        })
        .collect()
}

fn read(item: &MenuItem) -> Option<Item> {
    let act = if !item.keys.is_empty() {
        Act::Keys(item.keys.clone())
    } else if !item.run.is_empty() {
        Act::Run(item.run.clone())
    } else if !item.shell.is_empty() {
        Act::Shell(item.shell.clone())
    } else {
        return None;
    };
    Some(Item { icon: item.icon.clone(), title: item.title.clone(), act })
}

/// The names in the config that are not parts of the names of windows.
const OWN: &[&str] = &["*", "shell", "edit", "pen", "window"];

/// Whether a menu for `part` is for windows with this name.
fn fits(part: &str, class: &str) -> bool {
    !part.is_empty() && !OWN.contains(&part) && class.contains(&part.to_lowercase())
}

/// What a part of the menu has for a window with this name.
pub fn of(menus: &[chili_services::config::Menu], part: Part, class: &str) -> Vec<Item> {
    let written = |wanted: &dyn Fn(&str) -> bool| {
        menus
            .iter()
            .filter(|m| m.programs.iter().any(|p| wanted(p)))
            .map(|m| m.items.iter().filter_map(read).take(MOST).collect::<Vec<_>>())
            .find(|items| !items.is_empty())
    };
    let class = class.to_lowercase();
    let known = || KNOWN.iter().find(|(names, _)| names.iter().any(|n| fits(n, &class))).map(|(_, lines)| *lines);
    let (name, lines) = match part {
        Part::Programs => return Vec::new(),
        Part::Program => {
            return written(&|p| fits(p, &class))
                .or_else(|| known().map(made))
                .or_else(|| written(&|p| p == "*"))
                .unwrap_or_else(|| made(ANY));
        }
        Part::Edit => ("edit", if known() == Some(TERMINAL) { EDIT_TERMINAL } else { EDIT }),
        Part::Shell => ("shell", SHELL),
        Part::Pen => ("pen", PEN),
        Part::Window => ("window", WINDOW),
    };
    written(&|p| p == name).unwrap_or_else(|| made(lines))
}

/// Reads `ctrl+shift+z`.
fn stroke(text: &str) -> Option<Key> {
    let mut mods = Vec::new();
    let mut rest = text.trim();
    while let Some((name, after)) = rest.split_once('+').filter(|(name, after)| !name.is_empty() && !after.is_empty()) {
        mods.push(match name.trim().to_lowercase().as_str() {
            "ctrl" | "control" => Modifier::Ctrl,
            "shift" => Modifier::Shift,
            "alt" => Modifier::Alt,
            "super" | "win" => Modifier::Super,
            _ => return None,
        });
        rest = after.trim();
    }
    (!rest.is_empty()).then(|| Key { key: rest.to_owned(), action: KeyAction::Tap, mods, layout: "us".into() })
}

/// Does it. The keys are for this window, by its address, and the menu was called at this point.
pub fn act(shell: &Shell, screen: &str, act: &Act, window: Option<&str>, at: [f32; 2]) {
    match act {
        Act::Keys(keys) => {
            let Some(key) = stroke(keys) else {
                let message = format!("The menu has keys that are not clear: {keys}");
                shell.briefs.borrow_mut().error(shell, &message);
                return;
            };
            // A shell under test does not type into the window in focus.
            if std::env::var_os("CHILI_DRY_KEYS").is_some() {
                log::info!("the menu would send {key:?} to {window:?}");
                return;
            }
            let other = window.filter(|w| *w != shell.hypr.active_window).map(|w| format!("address:{w}"));
            let services = shell.services.clone();
            hyprland::after(other, move || {
                services.ask(Request::Key(key), |event| {
                    if let chili_ipc::Event::Error { message } = event {
                        log::warn!("the keys of the menu: {message}");
                    }
                });
            });
        }
        Act::Run(command) => apps::start(&["sh".into(), "-c".into(), command.clone()], None),
        Act::Shell(name) => of_shell(shell, screen, name, window, at),
    }
}

fn of_shell(shell: &Shell, screen: &str, name: &str, window: Option<&str>, at: [f32; 2]) {
    match name {
        "note" => apps::start(&["sh".into(), "-c".into(), shell.config.pen.notes.clone()], None),
        "draw" => tools::screenshot(Area::Screen, screen.to_owned()),
        "region" => tools::screenshot(Area::Region, screen.to_owned()),
        "only" => only(shell),
        "lock" => shell.ask(Request::Lock),
        "back" => crate::views::tablet::back(shell),
        "keyboard" => crate::views::tablet::keys(shell),
        "menu" => {
            // The menu of the shell has to let the pointer through first.
            let (post, screen) = (shell.post(), screen.to_owned());
            hyprland::after(window.map(|w| format!("address:{w}")), move || post(crate::shell::Message::Click(screen, at)));
        }
        "close" | "full" | "maximize" | "float" | "larger" | "smaller" | "left" | "right" | "new" => {
            if let Some(client) = window.and_then(|w| shell.hypr.clients.iter().find(|c| c.address == w)) {
                of_window(shell, screen, name, client);
            }
        }
        "pen" => {
            let mut panels = shell.panels.borrow_mut();
            panels.page = "pen".into();
            panels.show("settings", screen, shell.tablet());
        }
        "launcher" | "search" | "overview" | "control" | "settings" | "power" | "clipboard" | "emoji" | "dashboard" | "notes" => {
            shell.panels.borrow_mut().toggle(name, screen, shell.tablet());
        }
        _ => {
            let message = format!("The menu asks for something the shell does not have: {name}");
            shell.briefs.borrow_mut().error(shell, &message);
        }
    }
}

fn of_window(shell: &Shell, screen: &str, name: &str, client: &hyprland::Client) {
    use hyprland::Do;
    let window = format!("address:{}", client.address);
    let part = |by: i32| client.size.map(|long| long / 10 * by);
    match name {
        "close" => hyprland::run(Do::Close(window)),
        "full" | "maximize" => {
            hyprland::run(Do::Focus(window.clone()));
            hyprland::run(Do::Full { window, covers: name == "full" });
        }
        "float" => hyprland::run(Do::Float(window)),
        "larger" => hyprland::run(Do::Resize { window, by: part(1) }),
        "smaller" => hyprland::run(Do::Resize { window, by: part(-1) }),
        "new" => {
            let id = shell.apps.borrow().owner(&client.class).map(|e| e.id.clone());
            if let Some(id) = id {
                crate::views::programs::again(shell, &id);
            }
        }
        _ => {
            // A window of a special workspace comes out of it.
            let here = if client.workspace > 0 { Some(client.workspace) } else { shell.hypr.monitor(screen).map(|m| m.workspace) };
            let next = here.map_or(1, |at| if name == "right" { at + 1 } else { at - 1 });
            if next >= 1 {
                hyprland::run(Do::Move { window: window.clone(), workspace: next.to_string() });
                hyprland::run(Do::Focus(window));
            }
        }
    }
}

/// Only the pen touches the programs, or the fingers do as well.
pub fn only(shell: &Shell) {
    Prefs::put(&shell.config, "pen.only", toml::Value::Boolean(!shell.config.pen.only));
}

#[cfg(test)]
mod tests {
    use super::*;
    use chili_services::config::Menu;

    #[test]
    fn keys_are_read() {
        let key = stroke("Ctrl+Shift+z").unwrap();
        assert_eq!((key.key.as_str(), key.mods), ("z", vec![Modifier::Ctrl, Modifier::Shift]));
        assert_eq!(stroke("F11").unwrap().mods, []);
        assert_eq!(stroke("ctrl++").unwrap().key, "+");
        assert_eq!(stroke("hyper+z"), None);
        assert_eq!(stroke(""), None);
    }

    #[test]
    fn what_comes_with_the_shell_fits_around() {
        for lines in KNOWN.iter().map(|k| k.1).chain([SHELL, PEN, WINDOW, EDIT, EDIT_TERMINAL, ANY]) {
            assert!(lines.len() <= MOST);
            for item in made(lines) {
                if let Act::Keys(keys) = &item.act {
                    assert!(stroke(keys).is_some(), "{keys}");
                }
            }
        }
    }

    #[test]
    fn the_font_has_every_icon() {
        let font: Vec<&str> = include_str!("../../../../fonts/icons.txt").lines().map(|l| l.split(':').next().unwrap()).collect();
        for (icon, title, _) in KNOWN.iter().flat_map(|(_, lines)| *lines).chain(SHELL).chain(PEN).chain(WINDOW).chain(EDIT).chain(EDIT_TERMINAL).chain(ANY) {
            assert!(font.contains(icon), "{icon} of {title}");
        }
    }

    #[test]
    fn the_config_goes_first() {
        let menu = |program: &str, title: &str| Menu {
            programs: vec![program.into()],
            items: vec![MenuItem { title: title.into(), run: "true".into(), ..MenuItem::default() }],
        };
        let menus = [menu("*", "any"), menu("Kitty", "mine"), menu("shell", "shell")];
        let first = |part: Part, class: &str| of(&menus, part, class)[0].title.clone();
        assert_eq!(first(Part::Program, "kitty"), "mine");
        assert_eq!(first(Part::Program, "unknown"), "any");
        assert_eq!(first(Part::Shell, ""), "shell");
        assert_eq!(first(Part::Program, "org.mozilla.firefox"), "Reload");
        assert_eq!(of(&[], Part::Program, "com.github.xournalpp.xournalpp")[0].title, "Pen");
        assert_eq!(of(&[], Part::Program, "com.github.flxzt.rnote")[7].act, Act::Keys("ctrl+4".into()));
        assert_eq!(first(Part::Edit, "firefox"), "Copy");
    }

    #[test]
    fn a_terminal_is_not_stopped_by_a_copy() {
        for class in ["kitty", "org.wezfurlong.wezterm"] {
            assert!(of(&[], Part::Edit, class).iter().all(|item| item.act != Act::Keys("ctrl+c".into())));
        }
    }

    #[test]
    fn the_parts_go_with_the_hand() {
        assert_eq!(Part::all(false, false), [Part::Programs, Part::Shell]);
        assert!(!Part::all(true, false).contains(&Part::Pen));
        assert_eq!(Part::all(true, true).len(), 6);
    }
}
