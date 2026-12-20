//! Which programs open what: links, folders, files, and the terminal.
//!
//! The choice goes to `mimeapps.list` and `xdg-terminals.list`, to the variables that programs
//! of the terminal read, and to the service behind "Show in folder".

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::{Context, Result};
use chili_ipc::{Application, Choice, Opener};

use crate::{config, programs::write};

const DEFAULTS: &str = "Default Applications";
const ADDED: &str = "Added Associations";
const MARKER: &str = "# Written by chili-shell";
/// The tool that did this before the shell. Its files are still ours.
const OLD_MARKER: &str = "# Written by defaultctl";
/// Settings of shells and Hyprland may read it already, so it keeps the name that tool gave it.
const VARIABLES: &str = "environment.d/90-defaultctl.conf";
const TERMINAL_EXEC: &str = "xdg-terminal-exec";
const FILE_MANAGER: &str = "org.freedesktop.FileManager1";
/// Programs that can show files for others, but do not say so in a file of their package.
const SERVES: [(&str, &str); 1] = [("kamina", "--service")];

struct Kind {
    id: &'static str,
    title: &'static str,
    /// Always set. The first one decides what is shown as the current program.
    types: &'static [&'static str],
    /// Types that start so are set too, if the program opens them and no other kind has them.
    prefixes: &'static [&'static str],
    variables: &'static [&'static str],
    /// What to open to see that it works.
    sample: &'static str,
}

impl Kind {
    fn terminal(&self) -> bool {
        self.id == "terminal"
    }

    fn files(&self) -> bool {
        self.id == "files"
    }
}

const fn kind(
    id: &'static str,
    title: &'static str,
    types: &'static [&'static str],
    prefixes: &'static [&'static str],
) -> Kind {
    Kind {
        id,
        title,
        types,
        prefixes,
        variables: &[],
        sample: "",
    }
}

const KINDS: [Kind; 11] = [
    Kind {
        variables: &["BROWSER"],
        sample: "https://archlinux.org",
        ..kind(
            "browser",
            "Browser",
            &[
                "x-scheme-handler/http",
                "x-scheme-handler/https",
                "text/html",
                "application/xhtml+xml",
                "x-scheme-handler/about",
                "x-scheme-handler/unknown",
            ],
            &[],
        )
    },
    Kind {
        sample: "~/",
        ..kind("files", "Folders", &["inode/directory"], &[])
    },
    Kind {
        variables: &["TERMINAL"],
        sample: "terminal",
        ..kind("terminal", "Terminal", &[], &[])
    },
    Kind {
        variables: &["EDITOR", "VISUAL"],
        ..kind(
            "text",
            "Text",
            &[
                "text/plain",
                "text/markdown",
                "application/json",
                "application/x-shellscript",
                "text/x-log",
            ],
            &["text/x-"],
        )
    },
    kind(
        "image",
        "Pictures",
        &["image/png", "image/jpeg", "image/gif", "image/webp"],
        &["image/"],
    ),
    kind(
        "video",
        "Video",
        &["video/mp4", "video/x-matroska", "video/webm"],
        &["video/"],
    ),
    kind(
        "audio",
        "Music",
        &["audio/mpeg", "audio/flac", "audio/ogg"],
        &["audio/"],
    ),
    kind(
        "documents",
        "PDF and books",
        &["application/pdf", "application/epub+zip", "image/vnd.djvu"],
        &[],
    ),
    kind(
        "archives",
        "Archives",
        &[
            "application/zip",
            "application/x-tar",
            "application/x-compressed-tar",
            "application/x-xz-compressed-tar",
            "application/x-bzip2-compressed-tar",
            "application/x-zstd-compressed-tar",
            "application/gzip",
            "application/x-7z-compressed",
            "application/vnd.rar",
            "application/x-rar",
        ],
        &[],
    ),
    kind("mail", "Mail", &["x-scheme-handler/mailto"], &[]),
    kind(
        "torrents",
        "Torrents",
        &["application/x-bittorrent", "x-scheme-handler/magnet"],
        &[],
    ),
];

/// A program, as its `.desktop` file describes it.
struct Entry {
    id: String,
    name: String,
    icon: String,
    /// Without places for files.
    exec: String,
    types: HashSet<String>,
    emulator: bool,
    hidden: bool,
    in_terminal: bool,
}

impl Entry {
    /// What `Exec` runs, after a leading `env NAME=...`.
    fn program(&self) -> &str {
        let mut parts = self.exec.split_whitespace();
        let first = parts.next().unwrap_or_default();
        if basename(first) == "env" {
            parts.find(|part| !part.contains('=')).unwrap_or_default()
        } else {
            first
        }
    }
}

/// One `mimeapps.list`.
struct List {
    defaults: HashMap<String, Vec<String>>,
    added: HashMap<String, Vec<String>>,
}

/// A file that tells the session bus who to start for a name.
struct Service {
    path: PathBuf,
    exec: String,
    ours: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Handler {
    Set(String),
    /// It is set, but not installed.
    Missing(String),
    /// Nobody chose it, `xdg-open` takes it by itself.
    Found(String),
    Nothing,
}

/// Everything that is installed and chosen, as it was when it was read.
pub struct Defaults {
    entries: Vec<Entry>,
    places: Places,
    lists: Vec<List>,
    caches: Vec<HashMap<String, Vec<String>>>,
}

struct Places {
    config: PathBuf,
    data: PathBuf,
    config_dirs: Vec<PathBuf>,
    data_dirs: Vec<PathBuf>,
    /// Names of the desktop in lower case. Files with them in front are read first.
    desktops: Vec<String>,
}

impl Places {
    fn find() -> Result<Self> {
        let dirs = |name: &str, usual: &str| {
            let text = env::var(name).ok().filter(|text| !text.is_empty());
            env::split_paths(text.as_deref().unwrap_or(usual)).collect()
        };
        Ok(Self {
            config: config::home()?,
            data: env::var_os("XDG_DATA_HOME")
                .filter(|path| !path.is_empty())
                .map_or_else(|| config::expand_home("~/.local/share"), PathBuf::from),
            config_dirs: dirs("XDG_CONFIG_DIRS", "/etc/xdg"),
            data_dirs: dirs("XDG_DATA_DIRS", "/usr/local/share:/usr/share"),
            desktops: env::var("XDG_CURRENT_DESKTOP")
                .unwrap_or_default()
                .split(':')
                .filter(|name| !name.is_empty())
                .map(str::to_lowercase)
                .collect(),
        })
    }

    fn configs(&self) -> impl Iterator<Item = &PathBuf> {
        std::iter::once(&self.config).chain(&self.config_dirs)
    }

    fn datas(&self) -> impl Iterator<Item = &PathBuf> {
        std::iter::once(&self.data).chain(&self.data_dirs)
    }

    /// A file and those of the desktop that go before it.
    fn variants(&self, dir: &Path, name: &str) -> Vec<PathBuf> {
        self.desktops
            .iter()
            .map(|desktop| dir.join(format!("{desktop}-{name}")))
            .chain([dir.join(name)])
            .collect()
    }
}

impl Defaults {
    pub fn read() -> Result<Self> {
        Ok(Self::read_from(Places::find()?))
    }

    fn read_from(places: Places) -> Self {
        let mut entries = Vec::new();
        let mut seen = HashSet::new();
        let mut caches = Vec::new();
        let mut lists = Vec::new();
        for dir in places.configs() {
            lists.extend(places.variants(dir, "mimeapps.list"));
        }
        for dir in places.datas() {
            let dir = dir.join("applications");
            collect(&dir, &dir, &mut seen, &mut entries);
            lists.extend(places.variants(&dir, "mimeapps.list"));
            if let Ok(text) = fs::read_to_string(dir.join("mimeinfo.cache")) {
                caches.push(split_all(group(&text, "MIME Cache")));
            }
        }
        entries.sort_by_key(|entry| (entry.name.to_lowercase(), entry.id.clone()));
        Self {
            entries,
            lists: lists
                .iter()
                .filter_map(|path| fs::read_to_string(path).ok())
                .map(|text| List {
                    defaults: split_all(group(&text, DEFAULTS)),
                    added: split_all(group(&text, ADDED)),
                })
                .collect(),
            caches,
            places,
        }
    }

    /// Every kind with its program and those that could take its place.
    pub fn openers(&self) -> Vec<Opener> {
        KINDS.iter().map(|kind| self.opener(kind)).collect()
    }

    /// All programs, for what is not among the candidates.
    pub fn programs(&self) -> Vec<Application> {
        self.entries
            .iter()
            .filter(|entry| !entry.hidden)
            .map(|entry| application(entry, 0))
            .collect()
    }

    /// Makes a program the one for its kind, or leaves the choice to the system again.
    pub fn choose(&self, kind: &str, program: Option<&str>) -> Result<()> {
        let kind = KINDS
            .iter()
            .find(|other| other.id == kind)
            .with_context(|| {
                let names: Vec<&str> = KINDS.iter().map(|kind| kind.id).collect();
                format!("no such kind: {kind:?}, there are {}", names.join(", "))
            })?;
        let entry = program.map(|name| self.search(name)).transpose()?;
        if kind.terminal() {
            self.write_terminal(entry)?;
        } else {
            let types = self.types(kind);
            let types = types
                .iter()
                .filter(|name| entry.is_none_or(|entry| self.covers(kind, entry, name)));
            self.write_types(&types.map(String::as_str).collect::<Vec<_>>(), entry)?;
        }
        self.write_variables(kind.variables, entry.map(Entry::program))?;
        if kind.files() {
            self.write_service(entry)?;
        }
        Ok(())
    }

    /// By the name of the file, with or without its ending, or by the name that people see.
    fn search(&self, name: &str) -> Result<&Entry> {
        let name = name.to_lowercase();
        let by_id = self.entries.iter().find(|entry| {
            let id = entry.id.to_lowercase();
            id == name || id.trim_end_matches(".desktop") == name
        });
        by_id
            .or_else(|| {
                let mut found = self
                    .entries
                    .iter()
                    .filter(|entry| entry.name.to_lowercase() == name);
                found.next().filter(|_| found.next().is_none())
            })
            .with_context(|| format!("no such program, or more than one: {name:?}"))
    }

    fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    /// The types of a kind: its own, then those that installed programs open.
    fn types(&self, kind: &Kind) -> Vec<String> {
        let known: HashSet<&str> = KINDS.iter().flat_map(|kind| kind.types).copied().collect();
        let opened: BTreeSet<&String> =
            self.entries.iter().flat_map(|entry| &entry.types).collect();
        let more = opened.into_iter().filter(|name| {
            !known.contains(name.as_str())
                && kind.prefixes.iter().any(|prefix| name.starts_with(prefix))
        });
        kind.types
            .iter()
            .map(|name| (*name).to_owned())
            .chain(more.cloned())
            .collect()
    }

    /// A program gets what belongs to the kind, and of the rest only what it says it opens.
    fn covers(&self, kind: &Kind, entry: &Entry, name: &str) -> bool {
        kind.types.contains(&name) || entry.types.contains(name)
    }

    fn handler(&self, name: &str) -> Handler {
        let installed = |ids: &[String]| ids.iter().find(|id| self.entry(id).is_some()).cloned();
        let chosen: Vec<&Vec<String>> = self
            .lists
            .iter()
            .filter_map(|list| list.defaults.get(name))
            .collect();
        if let Some(id) = chosen.iter().find_map(|ids| installed(ids)) {
            return Handler::Set(id);
        }
        if let Some(id) = chosen.first().and_then(|ids| ids.first()) {
            return Handler::Missing(id.clone());
        }
        let added = self.lists.iter().map(|list| &list.added);
        added
            .chain(&self.caches)
            .filter_map(|list| list.get(name))
            .find_map(|ids| installed(ids))
            .map_or(Handler::Nothing, Handler::Found)
    }

    fn terminal(&self) -> Handler {
        let dirs = self.places.configs().cloned();
        let shared = self.places.data_dirs.iter();
        let order: Vec<String> = dirs
            .chain(shared.map(|dir| dir.join(TERMINAL_EXEC)))
            .flat_map(|dir| self.places.variants(&dir, "xdg-terminals.list"))
            .filter_map(|path| fs::read_to_string(path).ok())
            .flat_map(|text| {
                let ids = text.lines().filter_map(terminal_id);
                ids.map(str::to_owned).collect::<Vec<_>>()
            })
            .collect();
        let works = |id: &&String| self.entry(id).is_some_and(|entry| entry.emulator);
        if let Some(id) = order.iter().find(works) {
            return Handler::Set(id.clone());
        }
        if let Some(id) = order.first() {
            return Handler::Missing(id.clone());
        }
        self.entries
            .iter()
            .find(|entry| entry.emulator)
            .map_or(Handler::Nothing, |entry| Handler::Found(entry.id.clone()))
    }

    fn opener(&self, kind: &Kind) -> Opener {
        let types = self.types(kind);
        let handlers: Vec<Handler> = if kind.terminal() {
            vec![self.terminal()]
        } else {
            types.iter().map(|name| self.handler(name)).collect()
        };
        let set = handlers.iter().find_map(|handler| match handler {
            Handler::Set(id) => Some(id),
            _ => None,
        });
        let (mut opens, mut total) = (0, 0);
        let (choice, id) = match (&handlers[0], set) {
            (Handler::Missing(id), None) => (Choice::Missing, Some(id)),
            (Handler::Found(id), None) => (Choice::Nobody, Some(id)),
            (_, None) => (Choice::Nobody, None),
            (first, Some(id)) => {
                let entry = self.entry(id);
                let mine = types
                    .iter()
                    .zip(&handlers)
                    .filter(|(name, _)| entry.is_some_and(|entry| self.covers(kind, entry, name)));
                for (_, handler) in mine {
                    total += 1;
                    opens += usize::from(*handler == Handler::Set(id.clone()));
                }
                // The first type is the one that matters most.
                let whole = opens == total && matches!(first, Handler::Set(_));
                (if whole { Choice::Set } else { Choice::Part }, Some(id))
            }
        };
        let entry = id.and_then(|id| self.entry(id));
        let count = |entry: &Entry| {
            if kind.terminal() {
                usize::from(entry.emulator)
            } else {
                let opened = types.iter().filter(|name| entry.types.contains(*name));
                opened.count()
            }
        };
        let mut programs: Vec<Application> = self
            .entries
            .iter()
            .filter(|entry| !entry.hidden || Some(&entry.id) == id)
            .map(|entry| application(entry, count(entry)))
            .filter(|program| program.opens > 0 || Some(&program.id) == id)
            .collect();
        programs.sort_by_key(|program| std::cmp::Reverse(program.opens));
        Opener {
            id: kind.id.into(),
            title: kind.title.into(),
            choice,
            program: id.map(|id| {
                entry.map_or_else(
                    || Application {
                        id: id.clone(),
                        name: id.trim_end_matches(".desktop").into(),
                        ..Application::default()
                    },
                    |entry| application(entry, count(entry)),
                )
            }),
            opens,
            total,
            note: self.note(kind, entry, choice),
            sample: match kind.sample.strip_prefix("~/") {
                Some(_) => config::expand_home(kind.sample).display().to_string(),
                None => kind.sample.into(),
            },
            programs,
        }
    }

    /// What does not work as one would think.
    fn note(&self, kind: &Kind, entry: Option<&Entry>, choice: Choice) -> String {
        let Some(entry) = entry else {
            return String::new();
        };
        if (kind.terminal() || entry.in_terminal) && !in_path(TERMINAL_EXEC) {
            return format!("It needs {TERMINAL_EXEC} to open");
        }
        if !kind.files() || choice == Choice::Nobody {
            return String::new();
        }
        let services = self.services();
        let Some(first) = services.first() else {
            return if serves(entry).is_some() {
                "Choose it again, and \"Show in folder\" opens it too".into()
            } else {
                "Nothing opens for \"Show in folder\"".into()
            };
        };
        // The bus takes any of those that lie in one directory.
        let dir = first.path.parent();
        let rivals: Vec<&Service> = services
            .iter()
            .filter(|service| service.path.parent() == dir)
            .collect();
        if rivals.iter().all(|service| runs(service, entry)) {
            return String::new();
        }
        let names: BTreeSet<String> = rivals
            .iter()
            .map(|service| self.owner(service))
            .filter(|name| *name != entry.name)
            .collect();
        let names = names.into_iter().collect::<Vec<_>>().join(" or ");
        if serves(entry).is_some() || services.iter().any(|service| runs(service, entry)) {
            format!("\"Show in folder\" opens {names}. Choose it again to change that")
        } else {
            format!("\"Show in folder\" opens {names}, it cannot do that itself")
        }
    }

    fn owner(&self, service: &Service) -> String {
        let mut found: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|entry| !entry.hidden && runs(service, entry))
            .collect();
        // A package may have more programs than its file manager.
        found.sort_by_key(|entry| !entry.types.contains("inode/directory"));
        found.first().map_or_else(
            || basename(first_word(&service.exec)).to_owned(),
            |entry| entry.name.clone(),
        )
    }

    fn write_types(&self, types: &[&str], entry: Option<&Entry>) -> Result<()> {
        let id = entry.map(|entry| entry.id.as_str());
        for path in self.places.variants(&self.places.config, "mimeapps.list") {
            // What is in the file of the desktop would win over the choice.
            let own = path == self.places.config.join("mimeapps.list");
            if own || path.exists() {
                let old = read(&path)?;
                let new = with_types(&old, types, id.filter(|_| own));
                if new != old {
                    write(&path, &new)?;
                }
            }
        }
        Ok(())
    }

    fn write_terminal(&self, entry: Option<&Entry>) -> Result<()> {
        let id = entry.map(|entry| entry.id.as_str());
        let own = self.places.config.join("xdg-terminals.list");
        let name = "xdg-terminals.list";
        for path in self.places.variants(&self.places.config, name) {
            if path.exists() || path == own && id.is_some() {
                write(&path, with_terminal(&read(&path)?, id))?;
            }
        }
        Ok(())
    }

    /// Programs that are started later by systemd get them at once, the others read the file.
    fn write_variables(&self, names: &[&str], program: Option<&str>) -> Result<()> {
        if names.is_empty() {
            return Ok(());
        }
        let path = self.places.config.join(VARIABLES);
        let old = read(&path)?;
        let new = with_variables(&old, names, program);
        if new != old {
            write(&path, &new)?;
        }
        let mut systemctl = Command::new("systemctl");
        systemctl.arg("--user");
        match program {
            Some(program) => systemctl
                .arg("set-environment")
                .args(names.iter().map(|name| format!("{name}={program}"))),
            None => systemctl.arg("unset-environment").args(names),
        };
        quiet(&mut systemctl);
        Ok(())
    }

    /// In the order in which the session bus reads them.
    fn services(&self) -> Vec<Service> {
        let mut services = Vec::new();
        for dir in self.places.datas() {
            let mut paths: Vec<PathBuf> = fs::read_dir(dir.join("dbus-1/services"))
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path())
                .collect();
            paths.sort();
            for path in paths {
                let text = fs::read_to_string(&path).unwrap_or_default();
                let mut fields = group(&text, "D-BUS Service");
                if fields.get("Name").is_some_and(|name| name == FILE_MANAGER) {
                    services.push(Service {
                        exec: fields.remove("Exec").unwrap_or_default(),
                        ours: [MARKER, OLD_MARKER]
                            .iter()
                            .any(|marker| text.starts_with(marker)),
                        path,
                    });
                }
            }
        }
        services
    }

    /// Lets the chosen program show files for the others. One that cannot changes nothing.
    fn write_service(&self, entry: Option<&Entry>) -> Result<()> {
        let path = self
            .places
            .data
            .join(format!("dbus-1/services/{FILE_MANAGER}.service"));
        let services = self.services();
        let ours = services
            .iter()
            .any(|service| service.ours && service.path == path);
        let source = entry.and_then(|entry| {
            let known = services
                .iter()
                .find(|service| !service.ours && runs(service, entry));
            match known {
                Some(service) => fs::read_to_string(&service.path).ok(),
                None => serves(entry)
                    .map(|exec| format!("[D-BUS Service]\nName={FILE_MANAGER}\nExec={exec}\n")),
            }
        });
        match source {
            Some(text) => write(&path, format!("{MARKER}\n{text}"))?,
            None if ours => {
                fs::remove_file(&path).with_context(|| format!("{}", path.display()))?;
            }
            None => return Ok(()),
        }
        quiet(Command::new("busctl").args([
            "--user",
            "call",
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "ReloadConfig",
        ]));
        Ok(())
    }
}

fn application(entry: &Entry, opens: usize) -> Application {
    Application {
        id: entry.id.clone(),
        name: entry.name.clone(),
        icon: entry.icon.clone(),
        opens,
    }
}

fn first_word(text: &str) -> &str {
    text.split_whitespace().next().unwrap_or_default()
}

fn basename(program: &str) -> &str {
    program.rsplit('/').next().unwrap_or(program)
}

fn runs(service: &Service, entry: &Entry) -> bool {
    let program = basename(first_word(&service.exec)).to_lowercase();
    program == basename(entry.program()).to_lowercase()
}

/// The command of a program that can show files, though its package does not tell the bus.
fn serves(entry: &Entry) -> Option<String> {
    let name = basename(entry.program());
    let (_, option) = SERVES.iter().find(|(program, _)| *program == name)?;
    // The bus wants to know the whole path.
    let path = find(entry.program())?;
    Some(format!("{} {option}", path.display()))
}

fn find(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        return Some(PathBuf::from(program)).filter(|path| path.is_file());
    }
    env::split_paths(&env::var_os("PATH")?)
        .map(|dir| dir.join(program))
        .find(|path| path.is_file())
}

fn in_path(program: &str) -> bool {
    find(program).is_some()
}

fn quiet(command: &mut Command) {
    let result = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if let Err(error) = result {
        log::warn!("{}: {error}", command.get_program().display());
    }
}

fn read(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        other => other.with_context(|| format!("{}", path.display())),
    }
}

/// The fields of one group. The first of those with the same name counts.
fn group(text: &str, name: &str) -> HashMap<String, String> {
    let mut fields = HashMap::new();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if let Some(head) = line.strip_prefix('[') {
            inside = head.strip_suffix(']') == Some(name);
        } else if inside && let Some((key, rest)) = line.split_once('=') {
            fields
                .entry(key.trim().to_owned())
                .or_insert_with(|| rest.trim().to_owned());
        }
    }
    fields
}

/// `a;b;`
fn split(text: &str) -> Vec<String> {
    text.split(';')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

fn split_all(fields: HashMap<String, String>) -> HashMap<String, Vec<String>> {
    fields
        .into_iter()
        .map(|(key, list)| (key, split(&list)))
        .collect()
}

fn collect(root: &Path, dir: &Path, seen: &mut HashSet<String>, entries: &mut Vec<Entry>) {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect(root, &path, seen, entries);
        } else if path.extension().is_some_and(|ending| ending == "desktop")
            && let Ok(place) = path.strip_prefix(root)
        {
            let id = place.to_string_lossy().replace('/', "-");
            // One of the user hides that of the system, even if it only says to forget it.
            if seen.insert(id.clone()) {
                entries.extend(
                    fs::read_to_string(&path)
                        .ok()
                        .and_then(|text| parse(id, &text)),
                );
            }
        }
    }
}

fn parse(id: String, text: &str) -> Option<Entry> {
    let mut fields = group(text, "Desktop Entry");
    let yes = |key: &str| fields.get(key).is_some_and(|field| field == "true");
    let (hidden, in_terminal, gone) = (yes("NoDisplay"), yes("Terminal"), yes("Hidden"));
    let mut take = |key: &str| fields.remove(key).unwrap_or_default();
    let needed = take("TryExec");
    if take("Type") != "Application" || gone || !needed.is_empty() && !in_path(&needed) {
        return None;
    }
    let exec = take("Exec");
    Some(Entry {
        name: Some(take("Name"))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| id.trim_end_matches(".desktop").to_owned()),
        icon: take("Icon"),
        exec: exec
            .split_whitespace()
            .filter(|part| !part.starts_with('%'))
            .collect::<Vec<_>>()
            .join(" "),
        types: split(&take("MimeType")).into_iter().collect(),
        emulator: split(&take("Categories")).contains(&"TerminalEmulator".to_owned()),
        hidden,
        in_terminal,
        id,
    })
}

/// `id`, `+id` and `id:action`. Comments and what is excluded are no programs.
fn terminal_id(line: &str) -> Option<&str> {
    let line = line.trim();
    if line.is_empty() || line.starts_with(['#', '-', '/']) {
        return None;
    }
    line.strip_prefix('+').unwrap_or(line).split(':').next()
}

fn joined(lines: &[String]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// Gives the types to a program, or to nobody. The rest of the file stays as it is.
fn with_types(text: &str, types: &[&str], id: Option<&str>) -> String {
    let head = format!("[{DEFAULTS}]");
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mut left: Vec<&str> = types.to_vec();
    let mut inside = false;
    lines.retain_mut(|line| {
        if line.trim_start().starts_with('[') {
            inside = line.trim() == head;
        } else if inside
            && let Some((key, _)) = line.split_once('=')
            && let Some(name) = types.iter().find(|name| **name == key.trim())
        {
            // One that is there twice counts once.
            let first = left.iter().position(|other| other == name);
            let Some((id, place)) = id.zip(first) else {
                return false;
            };
            left.remove(place);
            *line = format!("{name}={id}");
        }
        true
    });
    let Some(id) = id.filter(|_| !left.is_empty()) else {
        return joined(&lines);
    };
    let start = lines
        .iter()
        .position(|line| line.trim() == head)
        .unwrap_or_else(|| {
            if lines.last().is_some_and(|line| !line.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push(head);
            lines.len() - 1
        });
    let mut end = lines[start + 1..]
        .iter()
        .position(|line| line.trim_start().starts_with('['))
        .map_or(lines.len(), |length| start + 1 + length);
    while end > start + 1 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    lines.splice(end..end, left.iter().map(|name| format!("{name}={id}")));
    joined(&lines)
}

/// Puts a terminal before the others, or takes all of them away.
fn with_terminal(text: &str, id: Option<&str>) -> String {
    let mut lines: Vec<String> = text
        .lines()
        .filter(|line| match (terminal_id(line), id) {
            (Some(other), Some(id)) => other != id,
            (Some(_), None) => false,
            (None, _) => true,
        })
        .map(str::to_owned)
        .collect();
    if let Some(id) = id {
        let place = lines
            .iter()
            .position(|line| !line.trim_start().starts_with('#'))
            .unwrap_or(lines.len());
        lines.insert(place, id.to_owned());
    }
    joined(&lines)
}

/// Sets the variables to a program, or takes them away.
fn with_variables(text: &str, names: &[&str], program: Option<&str>) -> String {
    let mut lines: Vec<String> = text
        .lines()
        .filter(|line| {
            let name = line.split('=').next().unwrap_or_default().trim();
            !names.contains(&name) && !line.starts_with(OLD_MARKER) && !line.starts_with(MARKER)
        })
        .map(str::to_owned)
        .collect();
    lines.insert(
        0,
        format!("{MARKER}: the programs that were chosen in the settings"),
    );
    if let Some(program) = program {
        lines.extend(names.iter().map(|name| format!("{name}=\"{program}\"")));
    }
    joined(&lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "[Added Associations]\nimage/png=a.desktop;\n\n[Default Applications]\ntext/html=old.desktop\nimage/png=b.desktop\n\n[Removed Associations]\ntext/html=c.desktop\n";

    #[test]
    fn types_change_in_their_place() {
        let text = with_types(LIST, &["text/html", "video/mp4"], Some("new.desktop"));
        assert_eq!(
            text,
            "[Added Associations]\nimage/png=a.desktop;\n\n[Default Applications]\ntext/html=new.desktop\nimage/png=b.desktop\nvideo/mp4=new.desktop\n\n[Removed Associations]\ntext/html=c.desktop\n"
        );
        assert_eq!(
            with_types(&text, &["text/html", "video/mp4"], Some("new.desktop")),
            text
        );
        let without = with_types(&text, &["text/html", "video/mp4"], None);
        assert_eq!(without, LIST.replace("text/html=old.desktop\n", ""));
        assert_eq!(
            with_types("", &["a/b"], Some("x.desktop")),
            "[Default Applications]\na/b=x.desktop\n"
        );
    }

    #[test]
    fn a_terminal_goes_before_the_others() {
        let text = "# mine\nfoot.desktop\nkitty.desktop:new-window\n-xterm.desktop\n";
        assert_eq!(
            with_terminal(text, Some("kitty.desktop")),
            "# mine\nkitty.desktop\nfoot.desktop\n-xterm.desktop\n"
        );
        assert_eq!(with_terminal(text, None), "# mine\n-xterm.desktop\n");
    }

    #[test]
    fn variables_take_over_the_old_file() {
        let old = "# Written by defaultctl: something\nEDITOR=nvim\nBROWSER=firefox\n";
        let text = with_variables(old, &["BROWSER"], Some("my browser"));
        assert!(text.starts_with(MARKER) && !text.contains(OLD_MARKER));
        assert!(text.ends_with("\nEDITOR=nvim\nBROWSER=\"my browser\"\n"));
        assert!(!with_variables(&text, &["BROWSER"], None).contains("BROWSER"));
    }

    /// A home with two players and two file managers.
    fn sample(name: &str) -> Places {
        let root = env::temp_dir().join(format!("chili-defaults-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let data = root.join("share");
        let apps = data.join("applications");
        let services = data.join("dbus-1/services");
        fs::create_dir_all(&apps).unwrap();
        fs::create_dir_all(&services).unwrap();
        fs::create_dir_all(root.join("config")).unwrap();
        let entry = |id: &str, exec: &str, types: &str| {
            let text = format!(
                "[Desktop Entry]\nType=Application\nName={id}\nExec={exec} %U\nMimeType={types}\n"
            );
            fs::write(apps.join(format!("{id}.desktop")), text).unwrap();
        };
        entry(
            "big",
            "env A=b /usr/bin/big",
            "video/mp4;video/webm;video/x-matroska;video/avi;",
        );
        entry("small", "small", "video/mp4;");
        entry("folders", "folders", "inode/directory;");
        entry("other", "other", "inode/directory;");
        for name in ["folders", "other"] {
            let text =
                format!("[D-BUS Service]\nName={FILE_MANAGER}\nExec=/usr/bin/{name} --daemon\n");
            fs::write(services.join(format!("{name}.service")), text).unwrap();
        }
        fs::write(
            apps.join("mimeinfo.cache"),
            "[MIME Cache]\nvideo/mp4=small.desktop;big.desktop;\n",
        )
        .unwrap();
        Places {
            config: root.join("config"),
            data: root.join("home"),
            config_dirs: Vec::new(),
            data_dirs: vec![data],
            desktops: vec!["hyprland".into()],
        }
    }

    fn again(defaults: Defaults) -> Defaults {
        Defaults::read_from(defaults.places)
    }

    fn opener(defaults: &Defaults, id: &str) -> Opener {
        let mut all = defaults.openers();
        all.swap_remove(all.iter().position(|opener| opener.id == id).unwrap())
    }

    #[test]
    fn a_program_gets_what_it_opens() {
        let places = sample("video");
        let desktop = places.config.join("hyprland-mimeapps.list");
        fs::write(
            &desktop,
            "[Default Applications]\nvideo/mp4=small.desktop\n",
        )
        .unwrap();
        let defaults = Defaults::read_from(places);
        let before = opener(&defaults, "video");
        assert_eq!(before.choice, Choice::Part);
        assert_eq!(before.programs[0].name, "big");

        let types = ["video/mp4", "video/avi"];
        defaults
            .write_types(&types, defaults.entry("big.desktop"))
            .unwrap();
        let defaults = again(defaults);
        let half = opener(&defaults, "video");
        assert_eq!((half.choice, half.opens, half.total), (Choice::Part, 2, 4));

        defaults.choose("video", Some("Big")).unwrap();
        let defaults = again(defaults);
        assert_eq!(opener(&defaults, "video").choice, Choice::Set);
        assert!(!fs::read_to_string(desktop).unwrap().contains("small"));

        defaults.choose("video", None).unwrap();
        let after = opener(&again(defaults), "video");
        assert_eq!(after.choice, Choice::Nobody);
        assert_eq!(after.program.unwrap().id, "small.desktop");
    }

    #[test]
    fn one_that_is_gone_is_told() {
        let places = sample("gone");
        fs::write(
            places.config.join("mimeapps.list"),
            "[Default Applications]\ninode/directory=lost.desktop\n",
        )
        .unwrap();
        let files = opener(&Defaults::read_from(places), "files");
        assert_eq!(files.choice, Choice::Missing);
        assert_eq!(files.program.unwrap().name, "lost");
    }

    #[test]
    fn the_file_manager_shows_files_for_others() {
        let defaults = Defaults::read_from(sample("files"));
        let service = defaults
            .places
            .data
            .join(format!("dbus-1/services/{FILE_MANAGER}.service"));
        defaults
            .write_types(&["inode/directory"], defaults.entry("other.desktop"))
            .unwrap();
        let defaults = again(defaults);
        assert!(
            opener(&defaults, "files")
                .note
                .contains("opens folders. Choose it again")
        );
        defaults
            .write_service(defaults.entry("other.desktop"))
            .unwrap();
        let text = fs::read_to_string(&service).unwrap();
        assert!(text.starts_with(MARKER) && text.contains("/usr/bin/other"));
        assert_eq!(opener(&defaults, "files").note, "");
        defaults.write_service(None).unwrap();
        assert!(!service.exists());
    }
}
