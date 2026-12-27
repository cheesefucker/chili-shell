//! Widgets of other programs: a folder with `widget.toml` and a program that prints what is to be
//! seen, one line of JSON for each picture. The README tells how to write them.

use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Read, Write},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{ChildStdin, Command, Stdio},
    sync::{Arc, Mutex},
    thread::Thread,
    time::{Duration, Instant},
};

use serde::Deserialize;

use crate::dash::{Ask, Column, Setting};

/// The kinds of other programs begin with it, so that they are never those of the shell.
pub const MARK: &str = "x:";
/// A line longer than this is no picture.
const LONGEST: u64 = 256 * 1024;

#[derive(Debug, Clone)]
pub struct Custom {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub about: String,
    pub size: [f32; 2],
    pub settings: Vec<Setting>,
    command: Vec<String>,
    folder: PathBuf,
    /// The program ends after a picture, and is asked again after this.
    interval: Option<Duration>,
}

#[derive(Deserialize)]
struct Manifest {
    name: String,
    command: Vec<String>,
    #[serde(default = "icon")]
    icon: String,
    #[serde(default)]
    description: String,
    #[serde(default = "width")]
    width: f32,
    #[serde(default = "height")]
    height: f32,
    interval: Option<f32>,
    #[serde(default)]
    settings: Vec<Asked>,
}

#[derive(Deserialize)]
struct Asked {
    key: String,
    title: Option<String>,
    #[serde(default, rename = "type")]
    of: Type,
    default: Option<toml::Value>,
    #[serde(default)]
    options: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Type {
    #[default]
    Text,
    City,
    Toggle,
    Choice,
}

fn icon() -> String {
    "extension".into()
}

fn width() -> f32 {
    375.0
}

fn height() -> f32 {
    200.0
}

fn read(folder: &Path) -> Result<Custom, String> {
    let text = std::fs::read_to_string(folder.join("widget.toml")).map_err(|e| e.to_string())?;
    let name = folder.file_name().and_then(|n| n.to_str()).ok_or("its name is no text")?;
    parse(&text, name, folder)
}

fn parse(text: &str, id: &str, folder: &Path) -> Result<Custom, String> {
    // These have a meaning in the names of widgets.
    if id.contains(['#', '/']) {
        return Err("its name has # or /".into());
    }
    let manifest: Manifest = toml::from_str(text).map_err(|e| e.to_string())?;
    if manifest.command.is_empty() {
        return Err("command is empty".into());
    }
    let settings = manifest
        .settings
        .into_iter()
        .map(|s| Setting {
            title: s.title.unwrap_or_else(|| s.key.clone()),
            key: s.key,
            ask: match s.of {
                Type::Text => Ask::Text,
                Type::City => Ask::City,
                Type::Toggle => Ask::Toggle,
                Type::Choice => Ask::Choice(s.options),
            },
            default: match s.default {
                Some(toml::Value::String(text)) => text,
                Some(other) => other.to_string(),
                None => String::new(),
            },
        })
        .collect();
    Ok(Custom {
        id: format!("{MARK}{id}"),
        name: manifest.name,
        icon: manifest.icon,
        about: manifest.description,
        size: [manifest.width.clamp(200.0, 929.0), manifest.height.clamp(60.0, 720.0)],
        settings,
        command: manifest.command,
        folder: folder.to_owned(),
        interval: manifest.interval.map(|s| Duration::from_secs_f32(s.clamp(1.0, 86400.0))),
    })
}

/// The folders with widgets: that of the user first, and then those of the system.
fn folders() -> Vec<PathBuf> {
    let own = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    let system = std::env::var("XDG_DATA_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    own.into_iter().chain(system.split(':').map(PathBuf::from)).map(|d| d.join("chili-shell/widgets")).collect()
}

pub fn find() -> Vec<Custom> {
    let mut all: BTreeMap<String, Custom> = BTreeMap::new();
    for entry in folders().iter().filter_map(|f| std::fs::read_dir(f).ok()).flatten().flatten() {
        let folder = entry.path();
        if !folder.join("widget.toml").exists() {
            continue;
        }
        match read(&folder) {
            Ok(custom) => {
                all.entry(custom.id.clone()).or_insert(custom);
            }
            Err(error) => log::warn!("the widget {}: {error}", folder.display()),
        }
    }
    all.into_values().collect()
}

impl Custom {
    pub fn column(&self) -> Column {
        match self.size[0] {
            w if w <= 400.0 => Column::Right,
            w if w <= 560.0 => Column::Left,
            _ => Column::Wide,
        }
    }

    pub fn interval(&self) -> Option<Duration> {
        self.interval
    }

    fn command(&self, widget: &str, settings: &BTreeMap<String, String>, event: Option<&str>) -> Command {
        let program = Path::new(&self.command[0]);
        // Beside the manifest, or anywhere in the PATH.
        let mut command = if self.command[0].contains('/') { Command::new(self.folder.join(program)) } else { Command::new(program) };
        command
            .args(&self.command[1..])
            .current_dir(&self.folder)
            .env("CHILI_WIDGET", widget)
            .env("CHILI_WIDTH", self.size[0].to_string())
            .env("CHILI_HEIGHT", self.size[1].to_string())
            .env("CHILI_SETTINGS", serde_json::to_string(settings).unwrap_or_default())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // What it starts goes with it.
            .process_group(0);
        for (key, text) in settings {
            let key: String = key.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { '_' }).collect();
            // A variable cannot hold a zero.
            command.env(format!("CHILI_SETTING_{key}"), text.replace('\0', ""));
        }
        if let Some(event) = event {
            command.env("CHILI_EVENT", event);
        }
        command
    }
}

/// What a program wants to be seen.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Picture {
    pub title: String,
    pub items: Vec<Item>,
    /// What stays at the bottom while the rest scrolls.
    pub foot: Vec<Item>,
    /// The end of the items stays in sight as they grow.
    pub follow: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Item {
    Text {
        text: String,
        #[serde(default)]
        size: Size,
        #[serde(default)]
        tone: String,
        #[serde(default)]
        align: Align,
        #[serde(default)]
        id: String,
    },
    Icon {
        icon: String,
        #[serde(default)]
        size: Size,
        #[serde(default)]
        tone: String,
        #[serde(default)]
        align: Align,
        #[serde(default)]
        id: String,
    },
    /// A name on the left and its value on the right.
    Pair {
        left: String,
        right: String,
        #[serde(default)]
        tone: String,
        #[serde(default)]
        id: String,
    },
    /// From 0 to 1.
    Meter { value: f32 },
    /// Up to 40 values from 0 to 1.
    Chart { values: Vec<f32> },
    Button {
        #[serde(default)]
        text: String,
        #[serde(default)]
        icon: String,
        #[serde(default)]
        active: bool,
        id: String,
    },
    /// A line to write in; Enter sends it.
    Input {
        id: String,
        #[serde(default)]
        hint: String,
    },
    /// Side by side, all as wide.
    Row {
        items: Vec<Item>,
        #[serde(default = "gap")]
        gap: f32,
    },
    Rule,
    Space {
        #[serde(default = "space")]
        size: f32,
    },
    /// Of a newer version.
    #[serde(other)]
    Unknown,
}

fn gap() -> f32 {
    8.0
}

fn space() -> f32 {
    12.0
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    Small,
    #[default]
    Normal,
    Big,
    Huge,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// The last picture of a widget, to begin with when it is seen again.
#[derive(Debug, Clone)]
pub struct Shown {
    pub picture: Result<Picture, String>,
    pub at: Instant,
    /// With which settings it was made.
    pub settings: BTreeMap<String, String>,
}

#[derive(Default)]
struct Inside {
    stops: bool,
    /// The program that runs now: its group and its input.
    child: Option<(i32, ChildStdin)>,
    /// What the next run is told.
    event: Option<String>,
}

/// Runs the program of a widget while the widget is seen.
pub struct Runner {
    inside: Arc<Mutex<Inside>>,
    thread: Option<Thread>,
    pub settings: BTreeMap<String, String>,
}

impl Runner {
    /// `rest` is how long the picture that is there is still good.
    pub fn start(custom: Custom, widget: String, settings: BTreeMap<String, String>, rest: Duration, tell: impl Fn(Result<Picture, String>) + Send + 'static) -> Self {
        let inside = Arc::new(Mutex::new(Inside::default()));
        let shared = inside.clone();
        let given = settings.clone();
        let thread = std::thread::Builder::new()
            .name("chili-widget".into())
            .spawn(move || {
                wait(&shared, rest);
                loop {
                    if let Err(error) = run(&shared, &custom, &widget, &given, &tell) {
                        log::warn!("the widget {widget}: {error}");
                        tell(Err(error));
                    }
                    let Some(interval) = custom.interval else { break };
                    wait(&shared, interval);
                    if shared.lock().map_or(true, |i| i.stops) {
                        break;
                    }
                }
            })
            .ok()
            .map(|handle| handle.thread().clone());
        Self { inside, thread, settings }
    }

    /// A click on something with a name.
    pub fn click(&self, id: &str) {
        self.tell(serde_json::json!({ "event": "click", "id": id }).to_string());
    }

    /// What was written into a line.
    pub fn text(&self, id: &str, text: &str) {
        self.tell(serde_json::json!({ "event": "text", "id": id, "text": text }).to_string());
    }

    /// A program that has ended is started for it.
    fn tell(&self, event: String) {
        if let Ok(mut inside) = self.inside.lock() {
            match inside.child.as_mut() {
                Some((_, input)) => {
                    let _ = writeln!(input, "{event}");
                }
                None => inside.event = Some(event),
            }
        }
        if let Some(thread) = &self.thread {
            thread.unpark();
        }
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        if let Ok(mut inside) = self.inside.lock() {
            inside.stops = true;
            if let Some((group, _)) = inside.child.take() {
                end(group);
            }
        }
        if let Some(thread) = &self.thread {
            thread.unpark();
        }
    }
}

fn end(group: i32) {
    unsafe {
        libc::kill(-group, libc::SIGTERM);
    }
}

/// Sleeps until the time has come, somebody clicks or it is over.
fn wait(inside: &Mutex<Inside>, rest: Duration) {
    let until = Instant::now() + rest;
    loop {
        if inside.lock().map_or(true, |i| i.stops || i.event.is_some()) {
            return;
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return;
        }
        std::thread::park_timeout(left);
    }
}

/// Runs the program once, up to its end, and tells every picture it prints.
fn run(
    inside: &Mutex<Inside>,
    custom: &Custom,
    widget: &str,
    settings: &BTreeMap<String, String>,
    tell: &impl Fn(Result<Picture, String>),
) -> Result<(), String> {
    let mut child = {
        let mut inside = inside.lock().map_err(|e| e.to_string())?;
        if inside.stops {
            return Ok(());
        }
        let event = inside.event.take();
        let mut child = custom.command(widget, settings, event.as_deref()).spawn().map_err(|e| format!("{}: {e}", custom.command[0]))?;
        if let Some(input) = child.stdin.take() {
            inside.child = Some((child.id() as i32, input));
        }
        child
    };
    let mut told = false;
    let mut wrong = None;
    if let Some(output) = child.stdout.take() {
        let mut output = BufReader::new(output);
        loop {
            let mut line = Vec::new();
            match output.by_ref().take(LONGEST).read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) if line.trim_ascii().is_empty() => {}
                Ok(_) => {
                    told = true;
                    let picture = serde_json::from_slice::<Picture>(&line).map_err(|e| format!("not a picture: {e}"));
                    let bad = picture.is_err();
                    if let Err(error) = &picture {
                        log::warn!("the widget {widget}: {error}");
                    }
                    tell(picture);
                    if bad && line.len() as u64 == LONGEST {
                        wrong = Some("a line is too long".to_owned());
                        break;
                    }
                }
            }
        }
    }
    // It prints nothing more, so what is left of it goes.
    let stops = {
        let mut inside = inside.lock().map_err(|e| e.to_string())?;
        if let Some((group, _)) = inside.child.take() {
            end(group);
        }
        inside.stops
    };
    let status = child.wait().map_err(|e| e.to_string())?;
    match wrong {
        _ if stops => Ok(()),
        Some(wrong) => Err(wrong),
        None if told => Ok(()),
        None => Err(format!("it printed nothing, {status}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(5);

    fn custom(command: &str, interval: &str) -> Custom {
        let text = format!("name = 'Test'\ncommand = ['sh', '-c', '''{command}''']\n{interval}\n[[settings]]\nkey = 'my-city'\ndefault = true\n");
        parse(&text, "test", Path::new("/tmp")).unwrap()
    }

    fn heard(custom: &Custom, settings: &[(&str, &str)]) -> (Runner, std::sync::mpsc::Receiver<Result<Picture, String>>) {
        let (tell, told) = std::sync::mpsc::channel();
        let settings = settings.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
        let runner = Runner::start(custom.clone(), "x:test".into(), settings, Duration::ZERO, move |p| {
            let _ = tell.send(p);
        });
        (runner, told)
    }

    #[test]
    fn a_manifest_is_read() {
        let custom = custom("true", "interval = 30");
        assert_eq!((custom.id.as_str(), custom.size, custom.interval), ("x:test", [375.0, 200.0], Some(Duration::from_secs(30))));
        assert_eq!((custom.settings[0].title.as_str(), custom.settings[0].default.as_str()), ("my-city", "true"));
        assert!(parse("name = 'a'\ncommand = []", "a", Path::new("/")).is_err());
        assert!(parse("name = 'a'\ncommand = ['a']", "a#1", Path::new("/")).is_err());
    }

    #[test]
    fn pictures_are_read() {
        let text = r#"{"title":"T","items":[{"type":"text","text":"a","size":"huge","tone":"accent"},{"type":"row","items":[{"type":"button","id":"b","icon":"add"}]},{"type":"rule"},{"type":"hologram","x":1}],"foot":[{"type":"input","id":"ask","hint":"?"}],"follow":true}"#;
        let picture: Picture = serde_json::from_str(text).unwrap();
        assert_eq!(picture.items.len(), 4);
        assert_eq!(picture.items[3], Item::Unknown);
        assert_eq!(picture.foot, [Item::Input { id: "ask".into(), hint: "?".into() }]);
        assert!(picture.follow);
    }

    #[test]
    fn a_program_that_stays_hears_clicks_and_goes_with_its_widget() {
        let custom = custom(r#"echo "{\"title\":\"$CHILI_SETTING_MY_CITY $$\"}"; while read -r line; do echo "$line" | grep -q '"text":"hi"' && echo '{"title":"written"}' || echo '{"title":"clicked"}'; done; sleep 60"#, "");
        let (runner, told) = heard(&custom, &[("my-city", "Rome")]);
        let title = told.recv_timeout(LONG).unwrap().unwrap().title;
        let (city, process) = title.split_once(' ').unwrap();
        assert_eq!(city, "Rome");
        runner.click("a");
        assert_eq!(told.recv_timeout(LONG).unwrap().unwrap().title, "clicked");
        runner.text("b", "hi");
        assert_eq!(told.recv_timeout(LONG).unwrap().unwrap().title, "written");
        drop(runner);
        // The thread ends after the program, and then nobody can tell any more.
        assert!(told.recv_timeout(LONG).is_err());
        assert!(!Path::new("/proc").join(process).exists());
    }

    #[test]
    fn a_click_runs_a_program_that_has_ended() {
        let custom = custom(r#"echo "{\"title\":\"${CHILI_EVENT:+event}\"}""#, "interval = 60");
        let (runner, told) = heard(&custom, &[]);
        assert_eq!(told.recv_timeout(LONG).unwrap().unwrap().title, "");
        std::thread::sleep(Duration::from_millis(200));
        runner.click("a");
        assert_eq!(told.recv_timeout(LONG).unwrap().unwrap().title, "event");
    }

    #[test]
    fn what_is_wrong_is_told() {
        let (_runner, told) = heard(&custom("echo hello", ""), &[]);
        assert!(told.recv_timeout(LONG).unwrap().is_err());
        let (_runner, told) = heard(&custom("exit 3", ""), &[]);
        assert!(told.recv_timeout(LONG).unwrap().unwrap_err().contains('3'));
    }
}
