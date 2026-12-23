//! The keys of the on-screen keyboard, by layout and page.

use chili_ipc::Modifier;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Letter,
    Special,
    Primary,
    Space,
    Tool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Shift,
    Layer,
    More,
    Language,
    Hide,
    Split,
    /// The whole width, or the shape it had before.
    Fill,
    /// Puts a word in the place of the one that is typed.
    Word,
    /// The keys from F1 on, in place of the signs of a terminal.
    Functions,
}

/// One key: a character or a keysym it sends, or something it does.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    pub key: String,
    pub label: String,
    pub icon: &'static str,
    /// Relative to a letter key.
    pub width: f32,
    /// Characters offered on a long press.
    pub hold: String,
    /// A little character in the corner.
    pub hint: String,
    /// It repeats while held: down and up go apart.
    pub repeat: bool,
    pub action: Option<Action>,
    /// A modifier that sticks to the next key.
    pub modifier: Option<Modifier>,
    /// Sent with Ctrl.
    pub ctrl: bool,
    pub kind: Kind,
}

impl Spec {
    fn new(kind: Kind, width: f32) -> Self {
        Self {
            key: String::new(),
            label: String::new(),
            icon: "",
            width,
            hold: String::new(),
            hint: String::new(),
            repeat: false,
            action: None,
            modifier: None,
            ctrl: false,
            kind,
        }
    }

    fn sends(key: &str, label: &str, width: f32, kind: Kind) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            ..Self::new(kind, width)
        }
    }

    fn icon(key: &str, icon: &'static str, width: f32, kind: Kind) -> Self {
        Self {
            key: key.into(),
            icon,
            ..Self::new(kind, width)
        }
    }

    fn act(action: Action, label: &str, icon: &'static str, width: f32) -> Self {
        Self {
            action: Some(action),
            label: label.into(),
            icon,
            ..Self::new(Kind::Special, width)
        }
    }

    fn held(key: &str, icon: &'static str, width: f32) -> Self {
        Self {
            repeat: true,
            ..Self::icon(key, icon, width, Kind::Special)
        }
    }
}

const DIGITS: &str = "1234567890";

fn holds(c: char) -> &'static str {
    match c {
        'е' => "ё",
        'ь' => "ъ",
        'a' => "àáâäãå",
        'c' => "ç",
        'e' => "èéêë",
        'i' => "ìíîï",
        'n' => "ñ",
        'o' => "òóôöõ",
        'u' => "ùúûü",
        'y' => "ÿ",
        ',' => ";:'\"",
        '.' => "…?!",
        '-' => "–—_",
        '₽' => "$€£¥",
        '"' => "«»„“”",
        '(' => "[{<",
        ')' => "]}>",
        '/' => "\\|",
        '*' => "×•",
        '+' => "±",
        '=' => "≈≠",
        '%' => "°",
        '|' => "&",
        '~' => "`",
        '>' => "<",
        '№' => "#",
        _ => "",
    }
}

fn letters(layout: &str) -> [&'static str; 3] {
    match layout {
        "ru" => ["йцукенгшщзхъ", "фывапролджэ", "ячсмитьбю"],
        _ => ["qwertyuiop", "asdfghjkl", "zxcvbnm"],
    }
}

pub fn name(layout: &str) -> &str {
    match layout {
        "us" => "English",
        "ru" => "Русский",
        other => other,
    }
}

fn typed(chars: &str, extra: &str) -> Vec<Spec> {
    let extra: Vec<char> = extra.chars().collect();
    chars
        .chars()
        .enumerate()
        .map(|(i, c)| {
            let hint = extra.get(i).map(|e| e.to_string()).unwrap_or_default();
            Spec {
                hold: format!("{hint}{}", holds(c)),
                hint,
                ..Spec::sends(&c.to_string(), &c.to_string(), 1.0, Kind::Letter)
            }
        })
        .collect()
}

fn shift(width: f32) -> Spec {
    Spec::act(Action::Shift, "", "shift", width)
}

fn backspace(width: f32) -> Spec {
    Spec::held("BackSpace", "backspace", width)
}

fn enter(width: f32) -> Spec {
    Spec::icon("Return", "keyboard_return", width, Kind::Primary)
}

fn plain(c: &str) -> Spec {
    Spec::sends(c, c, 1.0, Kind::Letter)
}

fn modifier(modifier: Modifier, label: &str) -> Spec {
    Spec {
        modifier: Some(modifier),
        label: label.into(),
        ..Spec::new(Kind::Special, 1.0)
    }
}

fn bottom(layout: &str, page: Page, many: bool) -> Vec<Spec> {
    let mut row = vec![
        Spec::act(
            Action::Layer,
            if page == Page::Letters { "?123" } else if layout == "ru" { "АБВ" } else { "ABC" },
            "",
            1.3,
        ),
        modifier(Modifier::Ctrl, "Ctrl"),
        modifier(Modifier::Super, "Super"),
        modifier(Modifier::Alt, "Alt"),
    ];
    if many {
        row.push(Spec::act(Action::Language, "", "language", 1.0));
    }
    row.push(Spec::sends("space", name(layout), 4.5, Kind::Space));
    row.extend(arrows(0.8));
    row.push(Spec::act(Action::Hide, "", "keyboard_hide", 1.0));
    row
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Letters,
    Symbols,
    More,
    Number,
}

/// The rows of the keyboard.
pub fn rows(layout: &str, page: Page, many: bool) -> Vec<Vec<Spec>> {
    match page {
        Page::Number => vec![
            [typed("123", ""), vec![backspace(1.0)]].concat(),
            [typed("456", ""), vec![plain("-")]].concat(),
            [typed("789", ""), vec![plain(".")]].concat(),
            vec![
                Spec::act(Action::Layer, "ABC", "", 1.0),
                plain("0"),
                Spec::icon("space", "space_bar", 1.0, Kind::Special),
                enter(1.0),
            ],
        ],
        Page::Symbols | Page::More => {
            let set = if page == Page::More {
                ["[]{}#^<>~`", "\\|€£$¥•°§©", "–—…«»×÷±¡"]
            } else {
                ["1234567890", "-/:;()₽&@\"", "_№%+=!?*'"]
            };
            vec![
                [typed(set[0], ""), vec![backspace(1.4)]].concat(),
                [vec![Spec::sends("Tab", "Tab", 1.2, Kind::Special)], typed(set[1], ""), vec![enter(1.4)]].concat(),
                [
                    vec![Spec::act(Action::More, if page == Page::More { "?123" } else { "=\\<" }, "", 1.6)],
                    typed(set[2], ""),
                    vec![plain(","), plain(".")],
                ]
                .concat(),
                bottom(layout, page, many),
            ]
        }
        Page::Letters => {
            let set = letters(layout);
            let wide = set[0].chars().count() > 10;
            let comma = Spec { hint: "!".into(), hold: "!;:'\"".into(), ..plain(",") };
            let dot = Spec { hint: "?".into(), hold: "?…-".into(), ..plain(".") };
            vec![
                [typed(set[0], &format!("{DIGITS}{}", if wide { "-=" } else { "" })), vec![backspace(1.4)]].concat(),
                [
                    vec![Spec::sends("Tab", "Tab", if wide { 0.8 } else { 1.0 }, Kind::Special)],
                    typed(set[1], ""),
                    vec![enter(if wide { 1.6 } else { 1.4 })],
                ]
                .concat(),
                [vec![shift(1.5)], typed(set[2], ""), vec![comma, dot, shift(if wide { 1.4 } else { 0.9 })]].concat(),
                bottom(layout, page, many),
            ]
        }
    }
}

/// The row above the letters.
pub fn tools() -> Vec<Spec> {
    let tool = |key: &str, label: &str, repeat: bool| Spec { repeat, ..Spec::sends(key, label, 1.2, Kind::Tool) };
    vec![
        tool("Escape", "Esc", false),
        tool("Home", "Home", false),
        tool("End", "End", false),
        tool("Prior", "PgUp", true),
        tool("Next", "PgDn", true),
        tool("Delete", "Del", true),
    ]
}

/// The signs that a command line needs most, the first of them where there is little room.
const SIGNS: &str = "/-|~_$*&\">'=:;\\<`(){}[]!#?@%+^";

/// The most used keys with Ctrl in a terminal.
const CONTROLS: &str = "cdzrlaew";

fn control(letter: char) -> Spec {
    Spec { ctrl: true, ..Spec::sends(&letter.to_string(), &format!("^{}", letter.to_uppercase()), 1.0, Kind::Tool) }
}

pub fn controls(count: usize) -> Vec<Spec> {
    CONTROLS.chars().take(count).map(control).collect()
}

pub fn functions(on: bool) -> Spec {
    Spec { kind: Kind::Tool, ..Spec::act(Action::Functions, if on { "#$~" } else { "Fn" }, "", 1.0) }
}

/// The row over the letters in a terminal: `count` signs, or the keys from F1 on.
pub fn signs(count: usize, functions: bool) -> Vec<Spec> {
    if functions {
        return (1..=12).map(|i| Spec::sends(&format!("F{i}"), &format!("F{i}"), 1.0, Kind::Tool)).collect();
    }
    typed(&SIGNS.chars().take(count).collect::<String>(), "")
}

/// What a narrow keyboard lacks for a terminal.
pub fn moves() -> Vec<Spec> {
    let mut row = vec![
        Spec::sends("Escape", "Esc", 1.0, Kind::Special),
        Spec::sends("Tab", "Tab", 1.0, Kind::Special),
        modifier(Modifier::Ctrl, "Ctrl"),
        modifier(Modifier::Alt, "Alt"),
    ];
    row.extend(arrows(0.9));
    row
}

fn arrows(width: f32) -> impl Iterator<Item = Spec> {
    [("Left", "arrow_back"), ("Down", "arrow_downward"), ("Up", "arrow_upward"), ("Right", "arrow_forward")]
        .into_iter()
        .map(move |(key, icon)| Spec::held(key, icon, width))
}

/// The row over the letters while no word is typed.
pub fn idle(page: Page) -> Vec<Spec> {
    if page == Page::Letters {
        return typed(DIGITS, "").into_iter().map(|spec| Spec { kind: Kind::Tool, ..spec }).collect();
    }
    let mut row: Vec<Spec> = arrows(1.0).collect();
    row.extend([("Home", "Home"), ("End", "End"), ("Delete", "Del")].map(|(key, label)| Spec::sends(key, label, 1.0, Kind::Special)));
    row
}

/// The guess of the word that is typed. It keeps what is typed as its hint.
pub fn word(word: &str, typed: &str) -> Spec {
    Spec { action: Some(Action::Word), hint: typed.into(), ..Spec::sends(word, word, 2.8, Kind::Tool) }
}

/// Puts the guess beside the space, under the thumb. Its key is always there, so that the space
/// never changes under the finger.
pub fn with_word(rows: &mut [Vec<Spec>], guess: &str, typed: &str) {
    for row in rows {
        if let Some(i) = row.iter().position(|k| k.kind == Kind::Space) {
            row[i].width = 2.2;
            row.insert(i + 1, word(guess, typed));
        }
    }
}

/// The Latin letter on the key of a Russian one: the shortcuts are made of those.
pub fn latin(c: char) -> Option<char> {
    const KEYS: [(&str, &str); 3] = [("йцукенгшщзхъ", "qwertyuiop[]"), ("фывапролджэ", "asdfghjkl;'"), ("ячсмитьбю", "zxcvbnm,.")];
    KEYS.iter().find_map(|(own, latin)| own.chars().position(|k| k == c).and_then(|i| latin.chars().nth(i)))
}

/// A key that only sends a keysym.
pub fn plain_key(key: &str) -> Spec {
    Spec::sends(key, key, 1.0, Kind::Special)
}

pub fn split() -> Spec {
    Spec { kind: Kind::Tool, ..Spec::act(Action::Split, "", "splitscreen_left", 1.0) }
}

pub fn fill(full: bool) -> Spec {
    Spec { kind: Kind::Tool, ..Spec::act(Action::Fill, "", if full { "smartphone" } else { "fullscreen" }, 1.0) }
}

pub fn hide() -> Spec {
    Spec { kind: Kind::Tool, ..Spec::act(Action::Hide, "", "keyboard_hide", 1.0) }
}

/// The rows of a narrow keyboard, as on a phone. What does not fit is offered on a long press.
pub fn small(layout: &str, page: Page, many: bool) -> Vec<Vec<Spec>> {
    if page == Page::Number {
        return rows(layout, page, many);
    }
    let bare = |chars: &str, extra: &str| -> Vec<Spec> {
        typed(chars, extra).into_iter().map(|spec| Spec { hint: String::new(), ..spec }).collect()
    };
    let mut all = if page == Page::Letters {
        let [first, second, third] = letters(layout);
        // It is on a long press of its neighbour in the alphabet.
        let first = first.trim_end_matches('ъ');
        vec![
            bare(first, DIGITS),
            bare(second, ""),
            [vec![shift(1.4)], bare(third, ""), vec![backspace(1.4)]].concat(),
        ]
    } else {
        let set = rows(layout, page, many);
        let chars = |row: usize| set[row].iter().filter(|k| k.kind == Kind::Letter && !matches!(k.key.as_str(), "," | ".")).cloned();
        let more = Spec::act(Action::More, if page == Page::More { "?123" } else { "=\\<" }, "", 1.6);
        vec![chars(0).collect(), chars(1).collect(), [vec![more], chars(2).collect(), vec![backspace(1.4)]].concat()]
    };
    let letters = if layout == "ru" { "АБВ" } else { "ABC" };
    let mut last = vec![Spec::act(Action::Layer, if page == Page::Letters { "?123" } else { letters }, "", 1.6)];
    if many {
        last.push(Spec::act(Action::Language, "", "language", 1.1));
    }
    last.push(Spec { hold: "!;:'\"".into(), ..plain(",") });
    last.push(Spec::sends("space", name(layout), 4.0, Kind::Space));
    last.push(Spec { hold: "?…-".into(), ..plain(".") });
    last.push(enter(1.6));
    all.push(last);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_rows() {
        let us = rows("us", Page::Letters, true);
        assert_eq!(us.len(), 4);
        assert_eq!(us[0][0].hint, "1");
        assert!(us[0].last().unwrap().repeat);
        let ru = rows("ru", Page::Letters, true);
        assert_eq!(ru[0].len(), 13);
        assert_eq!(ru[0][10].hint, "-");
        assert!(ru[0].iter().any(|k| k.key == "е" && k.hold.contains('ё')));
        assert_eq!(rows("us", Page::Number, false).len(), 4);
    }

    #[test]
    fn a_terminal_has_its_signs() {
        assert_eq!(signs(9, false).iter().map(|k| k.key.as_str()).collect::<String>(), "/-|~_$*&\"");
        assert_eq!(signs(9, true).len(), 12);
        assert!(controls(1)[0].ctrl);
        assert_eq!((latin('с'), latin('я'), latin('c')), (Some('c'), Some('z'), None));
    }

    #[test]
    fn the_guess_is_beside_the_space() {
        for mut rows in [rows("ru", Page::Letters, true), small("us", Page::Symbols, true)] {
            with_word(&mut rows, "привет", "при");
            let last = rows.last().unwrap();
            let space = last.iter().position(|k| k.key == "space").unwrap();
            assert_eq!((last[space + 1].action, last[space + 1].key.as_str()), (Some(Action::Word), "привет"));
        }
        let mut number = rows("us", Page::Number, false);
        with_word(&mut number, "one", "");
        assert_eq!(number, rows("us", Page::Number, false));
    }

    #[test]
    fn small_keys_have_the_same_letters() {
        for layout in ["us", "ru"] {
            for page in [Page::Letters, Page::Symbols, Page::More] {
                let small: String = small(layout, page, true).concat().iter().map(|k| format!("{}{}", k.key, k.hold)).collect();
                for key in rows(layout, page, true).concat().iter().filter(|k| k.kind == Kind::Letter) {
                    assert!(small.contains(&key.key), "{layout} {page:?} {}", key.key);
                }
            }
        }
    }
}
