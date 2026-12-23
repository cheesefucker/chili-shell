//! Programs as their `.desktop` files describe them: found, rated and started.

use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use serde::{Deserialize, Serialize};

use crate::ui::theme::{read_state, write_state};

/// What a program is for. Each has its own direction in the menu around the hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Internet,
    Media,
    Graphics,
    Games,
    Code,
    Office,
    Tools,
    System,
}

impl Kind {
    pub const ALL: [Self; 8] = [Self::Internet, Self::Media, Self::Graphics, Self::Games, Self::Code, Self::Office, Self::Tools, Self::System];

    /// The icon and the title.
    pub fn look(self) -> (&'static str, &'static str) {
        match self {
            Self::Internet => ("public", "Internet"),
            Self::Media => ("music_note", "Media"),
            Self::Graphics => ("palette", "Graphics"),
            Self::Games => ("sports_esports", "Games"),
            Self::Code => ("code", "Code"),
            Self::Office => ("description", "Office"),
            Self::Tools => ("calculate", "Tools"),
            Self::System => ("settings", "System"),
        }
    }
}

/// The categories of the files, the ones that say most first.
const KINDS: &[(&str, Kind)] = &[
    ("Game", Kind::Games),
    ("FileManager", Kind::Tools),
    ("TerminalEmulator", Kind::Tools),
    ("Development", Kind::Code),
    ("Graphics", Kind::Graphics),
    ("Office", Kind::Office),
    ("AudioVideo", Kind::Media),
    ("Audio", Kind::Media),
    ("Video", Kind::Media),
    ("Education", Kind::Office),
    ("Science", Kind::Office),
    ("Settings", Kind::System),
    ("Network", Kind::Internet),
    ("System", Kind::System),
];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    /// Name of its file, with the folders under `applications` joined by dashes.
    pub id: String,
    pub name: String,
    pub generic: String,
    pub comment: String,
    pub keywords: Vec<String>,
    pub categories: Vec<String>,
    pub icon: String,
    pub command: Vec<String>,
    /// The class that its windows say they have.
    pub class: String,
    pub terminal: bool,
    /// It never has a second window, and says so.
    pub single: bool,
    pub directory: Option<String>,
}

/// Where the `.desktop` files are, the first ones winning.
fn places() -> Vec<PathBuf> {
    let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let mut dirs = vec![
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share")),
    ];
    let shared = env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    dirs.extend(shared.split(':').filter(|d| !d.is_empty()).map(PathBuf::from));
    dirs.into_iter().map(|d| d.join("applications")).collect()
}

fn desktops() -> Vec<String> {
    env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .split(':')
        .map(str::to_lowercase)
        .collect()
}

impl Entry {
    pub fn kind(&self) -> Kind {
        KINDS.iter().find(|(name, _)| self.categories.iter().any(|c| c == name)).map_or(Kind::Tools, |(_, kind)| *kind)
    }

    /// Whether a window with this class is one of its own.
    pub fn owns(&self, class: &str) -> bool {
        let class = class.to_lowercase();
        if class.is_empty() || self.terminal {
            return false;
        }
        let id = self.id.to_lowercase();
        let program = self.command.first().and_then(|c| c.rsplit('/').next()).unwrap_or("").to_lowercase();
        [self.class.to_lowercase(), id.clone(), program].contains(&class)
            || id.rsplit('.').next() == Some(class.as_str())
            || class.rsplit('.').next() == Some(id.as_str())
    }
}

/// Splits `Exec` into words as the specification quotes them, and drops the field codes.
pub fn split_exec(exec: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut started = false;
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            '\\' if quoted => {
                if let Some(next) = chars.next() {
                    word.push(next);
                }
            }
            ' ' | '\t' if !quoted => {
                if started || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            '%' => match chars.next() {
                Some('%') => word.push('%'),
                // Files, links, the icon and the name are not given.
                Some(_) => {}
                None => {}
            },
            _ => word.push(c),
        }
    }
    if started || !word.is_empty() {
        words.push(word);
    }
    words.retain(|w| !w.is_empty());
    words
}

/// Reads one file; `None` if it is not a program to show.
pub fn parse(id: &str, text: &str, desktops: &[String]) -> Option<Entry> {
    let mut entry = Entry {
        id: id.to_owned(),
        ..Entry::default()
    };
    let mut inside = false;
    let mut kind = String::new();
    let mut exec = String::new();
    let mut hidden = false;
    let mut only: Option<Vec<String>> = None;
    let mut not: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
            continue;
        }
        if !inside || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        let list = || {
            value
                .split(';')
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        match key.trim() {
            "Type" => kind = value.to_owned(),
            "Name" => entry.name = value.to_owned(),
            "GenericName" => entry.generic = value.to_owned(),
            "Comment" => entry.comment = value.to_owned(),
            "Keywords" => entry.keywords = list(),
            "Categories" => entry.categories = list(),
            "Icon" => entry.icon = value.to_owned(),
            "Exec" => exec = value.to_owned(),
            "StartupWMClass" => entry.class = value.to_owned(),
            "Path" if !value.is_empty() => entry.directory = Some(value.to_owned()),
            "Terminal" => entry.terminal = value == "true",
            "SingleMainWindow" | "X-GNOME-SingleWindow" => entry.single |= value == "true",
            "NoDisplay" | "Hidden" => hidden |= value == "true",
            "OnlyShowIn" => only = Some(list().iter().map(|s| s.to_lowercase()).collect()),
            "NotShowIn" => not = list().iter().map(|s| s.to_lowercase()).collect(),
            _ => {}
        }
    }
    if kind != "Application" || hidden || entry.name.is_empty() || exec.is_empty() {
        return None;
    }
    if only.is_some_and(|only| !only.iter().any(|d| desktops.contains(d)))
        || not.iter().any(|d| desktops.contains(d))
    {
        return None;
    }
    entry.command = split_exec(&exec);
    Some(entry)
}

fn scan(dir: &Path, prefix: &str, seen: &mut HashMap<String, Option<Entry>>, desktops: &[String]) {
    let Ok(list) = fs::read_dir(dir) else {
        return;
    };
    for item in list.flatten() {
        let path = item.path();
        let name = item.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            scan(&path, &format!("{prefix}{name}-"), seen, desktops);
        } else if let Some(stem) = name.strip_suffix(".desktop") {
            let id = format!("{prefix}{stem}");
            if seen.contains_key(&id) {
                continue;
            }
            let entry = fs::read_to_string(&path)
                .ok()
                .and_then(|text| parse(&id, &text, desktops));
            // A hidden file hides the ones under it as well.
            seen.insert(id, entry);
        }
    }
}

/// Every program to show, by name.
pub fn find() -> Vec<Entry> {
    let desktops = desktops();
    let mut seen = HashMap::new();
    for place in places() {
        scan(&place, "", &mut seen, &desktops);
    }
    let mut all: Vec<Entry> = seen.into_values().flatten().collect();
    all.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    all
}

const LATIN: &str = "qwertyuiop[]asdfghjkl;'zxcvbnm,.";
const CYRILLIC: &str = "йцукенгшщзхъфывапролджэячсмитьбю";

/// The same keys on the other layout.
pub fn swap_layout(text: &str) -> String {
    let latin: Vec<char> = LATIN.chars().collect();
    let cyrillic: Vec<char> = CYRILLIC.chars().collect();
    text.chars()
        .map(|c| {
            if let Some(i) = cyrillic.iter().position(|&x| x == c) {
                latin[i]
            } else if let Some(i) = latin.iter().position(|&x| x == c) {
                cyrillic[i]
            } else {
                c
            }
        })
        .collect()
}

/// How well `query` matches `text`: whole, at the start, at a word, inside, or in order.
pub fn score(text: &str, query: &str) -> f32 {
    let name = text.to_lowercase();
    if query.is_empty() {
        return 0.0;
    }
    if let Some(at) = name.find(query) {
        if at == 0 {
            return if name.len() == query.len() { 100.0 } else { 80.0 };
        }
        let before = name[..at].chars().next_back().unwrap_or(' ');
        return if " -_./".contains(before) { 60.0 } else { 40.0 };
    }
    let mut rest = name.chars();
    for c in query.chars() {
        if !rest.any(|x| x == c) {
            return 0.0;
        }
    }
    if query.chars().count() > 1 && name.chars().next() == query.chars().next() {
        15.0
    } else {
        0.0
    }
}

pub fn best(text: &str, query: &str) -> f32 {
    score(text, query).max(0.9 * score(text, &swap_layout(query)))
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Launches {
    launches: HashMap<String, f64>,
}

/// The programs and how often each was started.
pub struct Apps {
    pub list: Vec<Entry>,
    launches: Launches,
}

impl Apps {
    pub fn new(list: Vec<Entry>) -> Self {
        Self {
            list,
            launches: read_state("launches.json").unwrap_or_default(),
        }
    }

    fn often(&self, entry: &Entry) -> f32 {
        let count = self.launches.launches.get(&entry.id).copied().unwrap_or(0.0) as f32;
        (4.0 * (1.0 + count).log2()).min(19.0)
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        let id = id.trim_end_matches(".desktop");
        self.list.iter().find(|e| e.id == id)
    }

    /// The programs that were started, the most often first.
    pub fn usual(&self) -> Vec<&Entry> {
        let mut all: Vec<&Entry> = self.list.iter().filter(|e| self.often(e) > 0.0).collect();
        all.sort_by(|a, b| self.often(b).total_cmp(&self.often(a)));
        all
    }

    /// The program that a window belongs to.
    pub fn owner(&self, class: &str) -> Option<&Entry> {
        self.list.iter().find(|e| e.class.eq_ignore_ascii_case(class) && !class.is_empty()).or_else(|| self.list.iter().find(|e| e.owns(class)))
    }

    /// The programs for a query, the best first.
    pub fn search(&self, query: &str) -> Vec<&Entry> {
        let wanted = query.trim().to_lowercase();
        let mut found: Vec<(&Entry, f32)> = self
            .list
            .iter()
            .filter_map(|entry| {
                if wanted.is_empty() {
                    return Some((entry, 1.0 + self.often(entry)));
                }
                let rating = best(&entry.name, &wanted)
                    .max(0.7 * best(&entry.generic, &wanted))
                    .max(
                        entry
                            .keywords
                            .iter()
                            .map(|w| 0.5 * best(w, &wanted))
                            .fold(0.0, f32::max),
                    );
                (rating >= 10.0).then(|| (entry, rating + self.often(entry)))
            })
            .collect();
        found.sort_by(|(a, x), (b, y)| {
            y.total_cmp(x)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        found.into_iter().map(|(e, _)| e).collect()
    }

    pub fn launch(&mut self, entry: &Entry) {
        *self.launches.launches.entry(entry.id.clone()).or_insert(0.0) += 1.0;
        write_state("launches.json", &self.launches);
        let mut command = entry.command.clone();
        if entry.terminal {
            command.insert(0, "xdg-terminal-exec".into());
        }
        start(&command, entry.directory.as_deref());
    }
}

/// Starts a program apart from the shell.
pub fn start(command: &[String], directory: Option<&str>) {
    let Some((program, args)) = command.split_first() else {
        return;
    };
    let home = env::var("HOME").unwrap_or_else(|_| "/".into());
    let mut child = Command::new(program);
    child
        .args(args)
        .current_dir(directory.unwrap_or(&home))
        .env_remove("mesa_glthread")
        .env_remove("GALLIUM_THREAD")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    std::os::unix::process::CommandExt::process_group(&mut child, 0);
    match child.spawn() {
        // Someone has to wait for it, or it stays a zombie.
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(error) => log::warn!("cannot start {program}: {error}"),
    }
}

/// Runs lines of the shell, as the projects and commands give them.
pub fn run(commands: &[String], directory: Option<&str>) {
    for command in commands {
        start(&["sh".into(), "-c".into(), command.clone()], directory);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_exec() {
        assert_eq!(split_exec("firefox %u"), ["firefox"]);
        assert_eq!(
            split_exec(r#"sh -c "echo \"a b\"" %F"#),
            ["sh", "-c", "echo \"a b\""]
        );
        assert_eq!(split_exec("app --x=100%%"), ["app", "--x=100%"]);
    }

    #[test]
    fn rates_like_the_shell() {
        assert_eq!(score("Firefox", "firefox"), 100.0);
        assert_eq!(score("Firefox", "fire"), 80.0);
        assert_eq!(score("Visual Studio Code", "code"), 60.0);
        assert_eq!(score("Telegram", "gram"), 40.0);
        assert_eq!(score("Telegram", "tgm"), 15.0);
        assert_eq!(best("Firefox", "zq"), 0.0);
        assert_eq!(best("Firefox", "аш"), 0.9 * 80.0);
    }

    #[test]
    fn a_program_has_one_kind() {
        let kind = |categories: &str| {
            parse("x", &format!("[Desktop Entry]\nType=Application\nName=X\nExec=x\nCategories={categories}\n"), &[]).unwrap().kind()
        };
        assert_eq!(kind("Network;WebBrowser;"), Kind::Internet);
        assert_eq!(kind("System;Utility;Core;FileTools;FileManager;"), Kind::Tools);
        assert_eq!(kind("Settings;HardwareSettings;Network;"), Kind::System);
        assert_eq!(kind("Office;Graphics;Viewer;"), Kind::Graphics);
        assert_eq!(kind(""), Kind::Tools);
    }

    #[test]
    fn reads_entries() {
        let text = "[Desktop Entry]\nType=Application\nName=Files\nExec=nautilus --new-window %U\nIcon=org.gnome.Nautilus\nKeywords=folder;manager;\n[Desktop Action new]\nName=New\n";
        let entry = parse("org.gnome.Nautilus", text, &[]).unwrap();
        assert_eq!(entry.command, ["nautilus", "--new-window"]);
        assert_eq!(entry.keywords, ["folder", "manager"]);
        assert!(entry.owns("org.gnome.Nautilus") && entry.owns("nautilus") && !entry.owns("") && !entry.owns("files"));
        assert!(parse("x", "[Desktop Entry]\nType=Application\nName=X\nExec=x\nNoDisplay=true\n", &[]).is_none());
        assert!(parse("x", "[Desktop Entry]\nType=Application\nName=X\nExec=x\nOnlyShowIn=KDE;\n", &["hyprland".into()]).is_none());
    }
}
