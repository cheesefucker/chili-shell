//! What the launcher finds: programs, projects, folders, clips, emoji, commands and sums.

use chili_ipc::{Item, SearchKind};

use crate::{
    shell::Shell,
    system::{
        apps::{self, best},
        hyprland::{self, Client, Do},
    },
};

/// What opening a found thing does.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    App(String),
    Run(Vec<String>, Option<String>),
    Start(Vec<String>),
    Clip(String),
    /// A page of the settings.
    Settings(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Found {
    pub title: String,
    pub detail: String,
    /// An icon of the theme, or a file.
    pub image: String,
    /// A symbol of the icon font.
    pub icon: String,
    /// A picture to show as it is.
    pub picture: String,
    pub tag: String,
    pub open: Option<Act>,
    /// What ctrl+enter does, and its name.
    pub alternative: Option<(Act, String)>,
    /// The clip it removes.
    pub remove: Option<String>,
}

const ALL_TABS: [(&str, &str, &str); 7] = [
    ("all", "All", "search"),
    ("apps", "Apps", "apps"),
    ("projects", "Projects", "folder_code"),
    ("music", "Music", "music_note"),
    ("clipboard", "Clips", "content_paste"),
    ("emoji", "Emoji", ""),
    ("commands", "Run", "terminal"),
];

/// The tabs of the launcher: music only with nia.
pub fn tabs() -> &'static [(&'static str, &'static str, &'static str)] {
    static TABS: std::sync::LazyLock<Vec<(&str, &str, &str)>> = std::sync::LazyLock::new(|| {
        let nia = crate::system::tools::found("nia");
        ALL_TABS.into_iter().filter(|t| nia || t.0 != "music").collect()
    });
    &TABS
}

pub const LIMIT: usize = 7;

fn answers<'a>(shell: &'a Shell, kind: SearchKind, query: &str) -> &'a [Item] {
    match shell.answers.get(&kind) {
        // What came for another text is late.
        Some((text, items))
            if !matches!(kind, SearchKind::Emoji | SearchKind::Commands | SearchKind::Folders | SearchKind::Music)
                || text == query.trim() =>
        {
            items
        }
        _ => &[],
    }
}

pub fn apps(shell: &Shell, query: &str, most: usize) -> Vec<Found> {
    let apps = shell.apps.borrow();
    apps.search(query)
        .into_iter()
        .take(most)
        .map(|e| Found {
            title: e.name.clone(),
            detail: if e.generic.is_empty() { e.comment.clone() } else { e.generic.clone() },
            image: if e.icon.is_empty() { e.id.clone() } else { e.icon.clone() },
            open: Some(Act::App(e.id.clone())),
            ..Found::default()
        })
        .collect()
}

pub fn projects(shell: &Shell, query: &str) -> Vec<Found> {
    let wanted = query.trim().to_lowercase();
    let mut items: Vec<&Item> = answers(shell, SearchKind::Projects, query)
        .iter()
        .filter(|i| wanted.is_empty() || best(&i.title, &wanted) >= 15.0)
        .collect();
    if !wanted.is_empty() {
        items.sort_by(|a, b| best(&b.title, &wanted).total_cmp(&best(&a.title, &wanted)));
    }
    items
        .into_iter()
        .map(|i| Found {
            title: i.title.clone(),
            detail: match i.count {
                None => i.detail.clone(),
                Some(0) => i.detail.clone(),
                Some(n) => format!("{} · {n} changed", i.detail),
            },
            icon: i.icon.clone(),
            tag: if i.run.len() > 1 { String::new() } else { i.tag.clone() },
            open: Some(Act::Run(i.run.clone(), Some(i.id.clone()))),
            alternative: Some((Act::Start(vec!["xdg-open".into(), i.id.clone()]), "folder".into())),
            ..Found::default()
        })
        .collect()
}

fn folders(shell: &Shell, query: &str) -> Vec<Found> {
    let known: Vec<&str> = answers(shell, SearchKind::Projects, query)
        .iter()
        .map(|i| i.id.as_str())
        .collect();
    let opener = shell.config.projects.open.clone();
    answers(shell, SearchKind::Folders, query)
        .iter()
        .filter(|i| !known.contains(&i.id.as_str()))
        .map(|i| Found {
            title: i.title.clone(),
            detail: i.detail.clone(),
            icon: i.icon.clone(),
            open: Some(Act::Start(vec!["xdg-open".into(), i.id.clone()])),
            alternative: Some((Act::Run(vec![opener.clone()], Some(i.id.clone())), "editor".into())),
            ..Found::default()
        })
        .collect()
}

fn clipboard(shell: &Shell, query: &str) -> Vec<Found> {
    let wanted = query.trim().to_lowercase();
    answers(shell, SearchKind::Clipboard, query)
        .iter()
        .filter(|i| wanted.is_empty() || i.title.to_lowercase().contains(&wanted))
        .map(|i| Found {
            title: i.title.clone(),
            picture: i.image.clone().unwrap_or_default(),
            icon: i.icon.clone(),
            open: Some(Act::Clip(i.id.clone())),
            remove: Some(i.id.clone()),
            ..Found::default()
        })
        .collect()
}

fn emoji(shell: &Shell, query: &str) -> Vec<Found> {
    answers(shell, SearchKind::Emoji, query)
        .iter()
        .map(|i| Found {
            title: i.title.clone(),
            detail: i.detail.clone(),
            open: Some(Act::Start(vec!["wl-copy".into(), i.id.clone()])),
            ..Found::default()
        })
        .collect()
}

/// Albums and artists of nia: they play at once, or open in the player.
fn music(shell: &Shell, query: &str) -> Vec<Found> {
    let wanted = query.trim().to_lowercase();
    let mut found: Vec<Found> = answers(shell, SearchKind::Music, query)
        .iter()
        .map(|i| Found {
            title: i.title.clone(),
            detail: i.detail.clone(),
            icon: i.icon.clone(),
            picture: i.image.clone().unwrap_or_default(),
            open: Some(Act::Start(vec!["nia".into(), "--play".into(), i.id.clone()])),
            alternative: Some((Act::Start(vec!["nia".into(), "--open".into(), i.id.clone()]), "player".into())),
            ..Found::default()
        })
        .collect();
    if !wanted.is_empty() {
        found.sort_by(|a, b| best(&b.title, &wanted).total_cmp(&best(&a.title, &wanted)));
    }
    found
}

fn commands(shell: &Shell, query: &str) -> Vec<Found> {
    answers(shell, SearchKind::Commands, query)
        .iter()
        .map(|i| Found {
            title: i.title.clone(),
            detail: "Run command".into(),
            icon: i.icon.clone(),
            open: Some(Act::Run(i.run.clone(), None)),
            alternative: Some((
                Act::Start(vec![
                    "xdg-terminal-exec".into(),
                    "sh".into(),
                    "-c".into(),
                    format!("{}; exec ${{SHELL:-sh}}", i.title),
                ]),
                "terminal".into(),
            )),
            ..Found::default()
        })
        .collect()
}

/// A sum typed into the search.
pub fn calculation(query: &str) -> Vec<Found> {
    let text = query
        .replace(',', ".")
        .replace(['×', '·'], "*")
        .replace('÷', "/")
        .replace('^', "**");
    let allowed = |c: char| c.is_ascii_digit() || " .+-*/%()".contains(c);
    let has_operation = text
        .trim()
        .char_indices()
        .any(|(i, c)| i > 0 && "+-*/%)".contains(c) && text[..i].chars().any(|d| d.is_ascii_digit()))
        && text.chars().filter(|c| c.is_ascii_digit()).count() >= 2;
    if text.trim().is_empty() || !text.chars().all(allowed) || !has_operation {
        return Vec::new();
    }
    let Some(value) = Calc::new(&text).run() else {
        return Vec::new();
    };
    if !value.is_finite() {
        return Vec::new();
    }
    let shown = shown(value);
    if shown == text.trim() {
        return Vec::new();
    }
    vec![Found {
        title: shown.clone(),
        detail: "Copy the result".into(),
        icon: "calculate".into(),
        open: Some(Act::Start(vec!["wl-copy".into(), shown])),
        ..Found::default()
    }]
}

/// Twelve digits, without the zeros at the end.
fn shown(value: f64) -> String {
    let text = format!("{:.*e}", 11, value);
    let parsed: f64 = text.parse().unwrap_or(value);
    let mut out = format!("{parsed}");
    if out == "-0" {
        out = "0".into();
    }
    out
}

/// Numbers with + - * / % ** and brackets.
struct Calc<'a> {
    text: &'a [u8],
    at: usize,
}

impl<'a> Calc<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text: text.as_bytes(),
            at: 0,
        }
    }

    fn run(mut self) -> Option<f64> {
        let value = self.sum()?;
        self.space();
        (self.at == self.text.len()).then_some(value)
    }

    fn space(&mut self) {
        while self.text.get(self.at) == Some(&b' ') {
            self.at += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.space();
        self.text.get(self.at).copied()
    }

    fn sum(&mut self) -> Option<f64> {
        let mut value = self.product()?;
        while let Some(c @ (b'+' | b'-')) = self.peek() {
            self.at += 1;
            let other = self.product()?;
            value = if c == b'+' { value + other } else { value - other };
        }
        Some(value)
    }

    fn product(&mut self) -> Option<f64> {
        let mut value = self.power()?;
        loop {
            match self.peek() {
                Some(b'*') if self.text.get(self.at + 1) != Some(&b'*') => {
                    self.at += 1;
                    value *= self.power()?;
                }
                Some(b'/') => {
                    self.at += 1;
                    value /= self.power()?;
                }
                Some(b'%') => {
                    self.at += 1;
                    value %= self.power()?;
                }
                _ => return Some(value),
            }
        }
    }

    fn power(&mut self) -> Option<f64> {
        let base = self.unary()?;
        if self.peek() == Some(b'*') && self.text.get(self.at + 1) == Some(&b'*') {
            self.at += 2;
            let exponent = self.power()?;
            return Some(base.powf(exponent));
        }
        Some(base)
    }

    fn unary(&mut self) -> Option<f64> {
        match self.peek() {
            Some(b'-') => {
                self.at += 1;
                Some(-self.unary()?)
            }
            Some(b'+') => {
                self.at += 1;
                self.unary()
            }
            _ => self.atom(),
        }
    }

    fn atom(&mut self) -> Option<f64> {
        if self.peek() == Some(b'(') {
            self.at += 1;
            let value = self.sum()?;
            if self.peek() != Some(b')') {
                return None;
            }
            self.at += 1;
            return Some(value);
        }
        let from = self.at;
        while self
            .text
            .get(self.at)
            .is_some_and(|c| c.is_ascii_digit() || *c == b'.')
        {
            self.at += 1;
        }
        std::str::from_utf8(&self.text[from..self.at]).ok()?.parse().ok()
    }
}

/// Pages of the settings, and the settings themselves.
fn settings(shell: &Shell, query: &str) -> Vec<Found> {
    let wanted = query.trim().to_lowercase();
    if wanted.chars().count() < 2 {
        return Vec::new();
    }
    let pages = crate::settings::pages::pages();
    let mut found = Vec::new();
    if "settings".starts_with(&wanted) {
        found.push(Found {
            title: "Settings".into(),
            detail: "Of the shell".into(),
            icon: "settings".into(),
            open: Some(Act::Settings(shell.panels.borrow().page.clone())),
            ..Found::default()
        });
    }
    for page in crate::settings::pages::order(&pages, shell) {
        if best(page.title, &wanted) >= 15.0 {
            found.push(Found {
                title: page.title.into(),
                detail: "Settings".into(),
                icon: page.icon.into(),
                open: Some(Act::Settings(page.name.into())),
                ..Found::default()
            });
        }
    }
    found
}

/// What a tab shows for a query.
pub fn list(shell: &Shell, tab: &str, query: &str) -> Vec<Found> {
    match tab {
        "apps" => return apps(shell, query, usize::MAX),
        "projects" => return projects(shell, query),
        "clipboard" => return clipboard(shell, query),
        "emoji" => return emoji(shell, query),
        "music" => return music(shell, query),
        "commands" => return commands(shell, query),
        _ => {}
    }
    if query.trim().is_empty() {
        let projects = projects(shell, query);
        let mut all = apps(shell, query, LIMIT - projects.len().min(3));
        all.extend(projects.into_iter().take(3));
        return all;
    }
    let wanted = query.trim().to_lowercase();
    let mut found: Vec<Found> = apps(shell, query, LIMIT);
    found.extend(settings(shell, query).into_iter().take(2));
    found.extend(projects(shell, query).into_iter().take(3));
    let mut rated: Vec<(Found, f32)> = found
        .into_iter()
        .enumerate()
        .map(|(i, f)| {
            let rate = best(&f.title, &wanted) - i as f32 * 0.1;
            (f, rate)
        })
        .collect();
    rated.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut rest = folders(shell, query);
    rest.truncate(2);
    rest.extend(music(shell, query).into_iter().take(2));
    rest.extend(commands(shell, query).into_iter().take(2));
    let mut all = calculation(query);
    all.extend(
        rated
            .into_iter()
            .map(|(f, _)| f)
            .take(3.max(LIMIT.saturating_sub(rest.len()))),
    );
    all.extend(rest);
    all.truncate(LIMIT);
    all
}

/// A new program of a tablet has a workspace of its own: the desktop goes to an empty one.
pub fn own_place(shell: &Shell) {
    let hypr = &shell.hypr;
    let screen = shell.focused_screen();
    if shell.deserted(&screen) {
        return;
    }
    let taken = |id: i64| {
        !hypr.windows_of(id).is_empty() || hypr.workspaces.iter().any(|w| w.id == id && (w.windows > 0 || w.monitor != screen))
    };
    if let Some(special) = hypr.monitor(&screen).and_then(|m| m.special.clone()) {
        hyprland::run(Do::Special(special));
    }
    if let Some(id) = (1..).find(|id| !taken(*id)) {
        hyprland::run(Do::Workspace(id));
    }
}

/// The window of a program that was used last.
pub fn window_of<'a>(shell: &'a Shell, id: &str) -> Option<&'a Client> {
    let apps = shell.apps.borrow();
    let entry = apps.entry(id)?;
    shell.hypr.clients.iter().filter(|c| entry.owns(&c.class)).min_by_key(|c| c.focus)
}

pub fn open(shell: &Shell, act: &Act) {
    // As on a phone: what runs already is only shown, and what is new takes the whole screen.
    if shell.tablet() {
        match act {
            Act::App(id) => {
                if let Some(window) = window_of(shell, id) {
                    hyprland::run(Do::Focus(format!("address:{}", window.address)));
                    return;
                }
                own_place(shell);
            }
            Act::Run(..) => own_place(shell),
            _ => {}
        }
    }
    start(shell, act);
}

/// Starts it here, also when it runs already.
pub fn start(shell: &Shell, act: &Act) {
    match act {
        Act::App(id) => {
            let mut list = shell.apps.borrow_mut();
            if let Some(entry) = list.list.iter().find(|e| &e.id == id).cloned() {
                list.launch(&entry);
            }
        }
        Act::Run(commands, directory) => apps::run(commands, directory.as_deref()),
        Act::Start(command) => apps::start(command, None),
        Act::Clip(id) => shell.ask(chili_ipc::Request::Clipboard {
            action: chili_ipc::ClipboardAction::Copy,
            id: id.clone(),
        }),
        Act::Settings(page) => {
            let screen = shell.focused_screen();
            let tablet = shell.tablet();
            let mut panels = shell.panels.borrow_mut();
            panels.page = page.clone();
            panels.show("settings", &screen, tablet);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sum(text: &str) -> Option<String> {
        calculation(text).first().map(|f| f.title.clone())
    }

    #[test]
    fn counts() {
        assert_eq!(sum("2+2").as_deref(), Some("4"));
        assert_eq!(sum("2 * (3 + 4)").as_deref(), Some("14"));
        assert_eq!(sum("2^10").as_deref(), Some("1024"));
        assert_eq!(sum("10 / 4").as_deref(), Some("2.5"));
        assert_eq!(sum("0,1+0,2").as_deref(), Some("0.3"));
        assert_eq!(sum("-3*-3").as_deref(), Some("9"));
        assert_eq!(sum("12"), None);
        assert_eq!(sum("firefox"), None);
        assert_eq!(sum("1/0"), None);
    }
}
