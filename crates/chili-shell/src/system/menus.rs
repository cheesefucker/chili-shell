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

const SHELL: &[Line] = &[
    ("apps", "Programs", ":launcher"),
    ("tune", "Controls", ":control"),
    ("keyboard", "Keyboard", ":keyboard"),
    ("draw", "Draw", ":draw"),
    ("stylus_note", "Note", ":note"),
    ("stylus", "Pen", ":pen"),
    ("touch_app", "Only pen", ":only"),
    ("select_window", "Windows", ":overview"),
];

const ANY: &[Line] = &[
    ("content_copy", "Copy", "ctrl+c"),
    ("content_paste", "Paste", "ctrl+v"),
    ("redo", "Redo", "ctrl+shift+z"),
    ("select_all", "All", "ctrl+a"),
    ("close", "Close", ":close"),
    ("keyboard", "Keyboard", ":keyboard"),
    ("undo", "Undo", "ctrl+z"),
    ("content_cut", "Cut", "ctrl+x"),
];

const BROWSER: &[Line] = &[
    ("refresh", "Reload", "ctrl+r"),
    ("arrow_forward", "Forward", "alt+Right"),
    ("add", "New tab", "ctrl+t"),
    ("content_paste", "Paste", "ctrl+v"),
    ("close", "Close tab", "ctrl+w"),
    ("content_copy", "Copy", "ctrl+c"),
    ("arrow_back", "Back", "alt+Left"),
    ("search", "Find", "ctrl+f"),
];

const TERMINAL: &[Line] = &[
    ("content_copy", "Copy", "ctrl+shift+c"),
    ("content_paste", "Paste", "ctrl+shift+v"),
    ("arrow_upward", "Last", "Up"),
    ("keyboard_return", "Enter", "Return"),
    ("close", "Close", ":close"),
    ("stop_circle", "Stop", "ctrl+c"),
    ("keyboard", "Keyboard", ":keyboard"),
    ("keyboard_tab", "Tab", "Tab"),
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

/// Whether a menu for `part` is for windows with this name.
fn fits(part: &str, class: &str) -> bool {
    !part.is_empty() && part != "*" && part != "shell" && class.contains(&part.to_lowercase())
}

/// The menu for a window with this name, or for the shell without one.
pub fn of(menus: &[chili_services::config::Menu], class: Option<&str>) -> Vec<Item> {
    let written = |wanted: &dyn Fn(&str) -> bool| {
        menus
            .iter()
            .filter(|m| m.programs.iter().any(|p| wanted(p)))
            .map(|m| m.items.iter().filter_map(read).take(MOST).collect::<Vec<_>>())
            .find(|items| !items.is_empty())
    };
    let Some(class) = class.map(str::to_lowercase) else {
        return written(&|p| p == "shell").unwrap_or_else(|| made(SHELL));
    };
    written(&|p| fits(p, &class))
        .or_else(|| KNOWN.iter().find(|(names, _)| names.iter().any(|n| fits(n, &class))).map(|(_, lines)| made(lines)))
        .or_else(|| written(&|p| p == "*"))
        .unwrap_or_else(|| made(ANY))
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

/// Does it. The keys are for this window, by its address.
pub fn act(shell: &Shell, screen: &str, act: &Act, window: Option<&str>) {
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
        Act::Shell(name) => of_shell(shell, screen, name, window),
    }
}

fn of_shell(shell: &Shell, screen: &str, name: &str, window: Option<&str>) {
    match name {
        "note" => apps::start(&["sh".into(), "-c".into(), shell.config.pen.notes.clone()], None),
        "draw" => tools::screenshot(Area::Screen, screen.to_owned()),
        "region" => tools::screenshot(Area::Region, screen.to_owned()),
        "only" => only(shell),
        "lock" => shell.ask(Request::Lock),
        "back" => crate::views::tablet::back(shell),
        "keyboard" => crate::views::tablet::keys(shell),
        "close" => {
            if let Some(window) = window {
                hyprland::run(hyprland::Do::Close(format!("address:{window}")));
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
        for lines in KNOWN.iter().map(|k| k.1).chain([SHELL, ANY]) {
            assert!(lines.len() <= MOST);
            for item in made(lines) {
                if let Act::Keys(keys) = &item.act {
                    assert!(stroke(keys).is_some(), "{keys}");
                }
            }
        }
    }

    #[test]
    fn the_config_goes_first() {
        let menu = |program: &str, title: &str| Menu {
            programs: vec![program.into()],
            items: vec![MenuItem { title: title.into(), run: "true".into(), ..MenuItem::default() }],
        };
        let menus = [menu("*", "any"), menu("Kitty", "mine"), menu("shell", "shell")];
        let first = |class: Option<&str>| of(&menus, class)[0].title.clone();
        assert_eq!(first(Some("kitty")), "mine");
        assert_eq!(first(Some("unknown")), "any");
        assert_eq!(first(None), "shell");
        assert_eq!(first(Some("org.mozilla.firefox")), "Reload");
        assert_eq!(of(&[], Some("com.github.xournalpp.xournalpp"))[0].title, "Pen");
    }
}
