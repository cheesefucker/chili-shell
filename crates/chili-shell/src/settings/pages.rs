//! What can be set, by pages and their parts. A row with a key belongs to the file of the config,
//! the others know themselves how to read and write.

use chili_ipc::{ModeRequest, Request};
use toml::Value;

use crate::{
    shell::{LookChange, Message, Shell},
    ui::theme::{Effect, PANEL_EFFECTS, WALL_EFFECTS},
};

pub type Options = &'static [(&'static str, &'static str)];

#[derive(Clone, Copy)]
pub struct Range {
    pub from: f64,
    pub to: f64,
    pub step: f64,
    pub unit: &'static str,
    /// Instead of an even scale: the values it stops at.
    pub stops: &'static [f64],
    pub show: Option<fn(f64) -> String>,
}

pub enum Kind {
    Switch,
    Slider(Range),
    Choice(Options),
    Text(&'static str),
    List(&'static str),
    Checks(Options, usize),
    Button(&'static str, fn(&Shell)),
    /// A part of a popup, by its name, and how tall it is.
    Part(&'static str, fn(&Shell) -> f32),
    /// The program that opens a kind of things.
    Opener(&'static str),
    /// The colours of the tube.
    Tubes,
    /// Whether something the shell needs is here.
    Need(&'static str),
    /// What is missing of all of them, and a key that gets the rest.
    Summary,
}

pub struct Row {
    pub kind: Kind,
    pub title: &'static str,
    pub detail: &'static str,
    pub detail_of: Option<fn(&Shell) -> String>,
    pub words: &'static str,
    /// In the file of the config, like `frame.thickness`.
    pub key: &'static str,
    pub read: Option<fn(&Shell) -> Value>,
    pub write: Option<fn(&Shell, Value)>,
    pub shown: Option<fn(&Shell) -> bool>,
    pub live: Option<fn(&Shell) -> bool>,
    pub wide: bool,
    /// An effect of the look, by its name.
    pub look: Option<&'static str>,
}

impl Row {
    fn new(kind: Kind, title: &'static str) -> Self {
        Self {
            kind,
            title,
            detail: "",
            detail_of: None,
            words: "",
            key: "",
            read: None,
            write: None,
            shown: None,
            live: None,
            wide: false,
            look: None,
        }
    }

    fn key(mut self, key: &'static str) -> Self {
        self.key = key;
        self
    }

    fn detail(mut self, detail: &'static str) -> Self {
        self.detail = detail;
        self
    }

    fn words(mut self, words: &'static str) -> Self {
        self.words = words;
        self
    }

    fn own(mut self, read: fn(&Shell) -> Value, write: fn(&Shell, Value)) -> Self {
        self.read = Some(read);
        self.write = Some(write);
        self
    }

    fn shown(mut self, shown: fn(&Shell) -> bool) -> Self {
        self.shown = Some(shown);
        self
    }

    fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    pub fn is_shown(&self, shell: &Shell) -> bool {
        if let Kind::Need(name) = self.kind {
            return shell.health.borrow().here(name);
        }
        self.shown.is_none_or(|f| f(shell))
    }

    pub fn is_live(&self, shell: &Shell) -> bool {
        self.live.is_none_or(|f| f(shell))
    }

    pub fn detail_text(&self, shell: &Shell) -> String {
        self.detail_of.map_or_else(|| self.detail.to_owned(), |f| f(shell))
    }

    /// Whether it takes a line of its own under its name.
    pub fn below(&self, narrow: bool) -> bool {
        matches!(self.kind, Kind::List(_) | Kind::Checks(..) | Kind::Tubes)
            || narrow && !matches!(self.kind, Kind::Switch | Kind::Button(..) | Kind::Need(_))
    }
}

pub struct Section {
    pub title: &'static str,
    pub rows: Vec<Row>,
    pub shown: Option<fn(&Shell) -> bool>,
}

pub struct Page {
    pub name: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub sections: Vec<Section>,
    /// A whole part instead of rows.
    pub source: Option<&'static str>,
    pub words: &'static str,
    pub shown: Option<fn(&Shell) -> bool>,
    pub badge: Option<fn(&Shell) -> usize>,
}

impl Page {
    pub fn is_shown(&self, shell: &Shell) -> bool {
        self.shown.is_none_or(|f| f(shell))
    }

    /// Sections that have something to show, with the rows they show.
    pub fn visible<'a>(&'a self, shell: &'a Shell) -> impl Iterator<Item = (&'a Section, Vec<&'a Row>)> + 'a {
        self.sections.iter().filter(|s| s.shown.is_none_or(|f| f(shell))).filter_map(move |s| {
            let rows: Vec<&Row> = s.rows.iter().filter(|r| r.is_shown(shell)).collect();
            (!rows.is_empty()).then_some((s, rows))
        })
    }
}

pub struct Group {
    pub title: &'static str,
    pub pages: &'static [&'static str],
}

pub const GROUPS: &[Group] = &[
    Group { title: "Look", pages: &["appearance", "wallpaper", "effects"] },
    Group { title: "Desktop", pages: &["frame", "messages", "calendar", "launcher", "defaults"] },
    Group { title: "Hardware", pages: &["wifi", "bluetooth", "devices", "sound", "display", "input", "pen"] },
    Group { title: "System", pages: &["power", "lock", "start", "health", "about"] },
];

fn section(title: &'static str, rows: Vec<Row>) -> Section {
    Section { title, rows, shown: None }
}

fn page(name: &'static str, title: &'static str, icon: &'static str, sections: Vec<Section>) -> Page {
    Page { name, title, icon, sections, source: None, words: "", shown: None, badge: None }
}

fn switch(key: &'static str, title: &'static str, detail: &'static str) -> Row {
    Row::new(Kind::Switch, title).key(key).detail(detail)
}

fn slider(key: &'static str, title: &'static str, from: f64, to: f64, unit: &'static str) -> Row {
    Row::new(Kind::Slider(Range { from, to, step: 1.0, unit, stops: &[], show: None }), title).key(key)
}

fn text(key: &'static str, title: &'static str, detail: &'static str, hint: &'static str) -> Row {
    Row::new(Kind::Text(hint), title).key(key).detail(detail)
}

fn list(key: &'static str, title: &'static str, detail: &'static str, hint: &'static str) -> Row {
    Row::new(Kind::List(hint), title).key(key).detail(detail)
}

/// How strong the effects of a list are, those that are named.
fn strengths(all: &'static [Effect], names: &[&str]) -> Vec<Row> {
    let row = |effect: &'static Effect| {
        let range = Range { from: 0.0, to: f64::from(effect.most), step: 5.0, unit: "%", stops: &[], show: None };
        let mut row = Row::new(Kind::Slider(range), effect.title).detail(effect.detail).words("effect strength 3d turn tilt distortion");
        row.look = Some(effect.name);
        row.live = Some(|shell| shell.theme.saved.effects);
        row
    };
    all.iter().filter(|e| names.contains(&e.name)).map(row).collect()
}

fn all_effects() -> Section {
    section("Everything", vec![Row::new(Kind::Switch, "Effects")
        .detail("Of the panels and of the wallpaper at once. How strong they are is kept")
        .own(|shell| Value::Boolean(shell.theme.saved.effects), |shell, _| shell.change_look(LookChange::Effects))])
}

fn wait(key: &'static str, title: &'static str) -> Row {
    const STOPS: &[f64] = &[0.0, 60.0, 120.0, 180.0, 300.0, 600.0, 900.0, 1200.0, 1800.0, 2700.0, 3600.0, 7200.0];
    Row::new(
        Kind::Slider(Range { from: 0.0, to: 7200.0, step: 1.0, unit: "", stops: STOPS, show: Some(span) }),
        title,
    )
    .key(key)
}

fn span(seconds: f64) -> String {
    if seconds == 0.0 {
        return "Never".into();
    }
    if seconds < 60.0 {
        return format!("{seconds} s");
    }
    let minutes = (seconds / 60.0).round();
    if minutes < 60.0 {
        format!("{minutes} min")
    } else {
        format!("{} h", (minutes / 6.0).round() / 10.0)
    }
}

fn percent(part: f64) -> String {
    format!("{}%", (part * 100.0).round())
}

fn telling(mut row: Row, detail: fn(&Shell) -> String) -> Row {
    row.detail_of = Some(detail);
    row
}

/// A switch of the start of the computer: when it is there, when it can be used, what it tells.
fn starting(mut row: Row, shown: fn(&Shell) -> bool, live: fn(&Shell) -> bool, detail: fn(&Shell) -> String) -> Row {
    row.shown = Some(shown);
    row.live = Some(live);
    row.detail_of = Some(detail);
    row
}

fn with_note(detail: &str, shell: &Shell, name: &str) -> String {
    let note = shell.health.borrow().start_note(name);
    if note.is_empty() { detail.into() } else { format!("{detail}\n{note}") }
}

pub fn summary() -> Row {
    Row::new(Kind::Summary, "What is missing").words("dependencies packages install health")
}

pub fn need(name: &'static str) -> Row {
    let about = super::health::about(name);
    Row::new(Kind::Need(name), about.title).words(about.words)
}

pub fn pages() -> Vec<Page> {
    vec![
        page("appearance", "Appearance", "palette", vec![
            section("Phosphor", vec![Row::new(Kind::Tubes, "Colours of the tube").words("palette theme")]),
            section("From the wallpaper", vec![
                Row::new(Kind::Choice(&[("dark", "Dark"), ("light", "Light")]), "Ground")
                    .key("theme.mode")
                    .detail("For other programs"),
                Row::new(
                    Kind::Choice(&[("calm", "Calm"), ("accents", "Accents"), ("vibrant", "Vibrant"), ("expressive", "Expressive"), ("neutral", "Neutral"), ("monochrome", "Mono")]),
                    "Mood",
                )
                .key("theme.style")
                .detail("How bold the colours of Wall and of other programs are")
                .wide(),
            ]),
            section("Other programs", vec![
                text("theme.scheme", "Palette file", "A scheme.json to use instead of the wallpaper", "From the wallpaper"),
                Row::new(
                    Kind::Checks(
                        &[("terminals", "Open terminals"), ("kitty", "kitty"), ("gtk", "GTK"), ("qt", "Qt"), ("hyprland", "Hyprland"), ("firefox", "Firefox"), ("telegram", "Telegram"), ("neovim", "Neovim"), ("btop", "btop"), ("cava", "cava"), ("fuzzel", "fuzzel"), ("hyprfm", "HyprFM"), ("kamina", "Kamina")],
                        0,
                    ),
                    "Colours of the shell",
                )
                .key("theme.programs")
                .detail("Who takes them. Some need a line in their own settings, README tells which")
                .words("theme palette programs apps"),
                text("theme.hook", "After a change", "A command. It gets the colours in $CHILI_SCHEME", "Nothing"),
            ]),
        ]),
        page("wallpaper", "Wallpaper", "image", vec![
            Section {
                title: "Pictures",
                rows: vec![Row::new(Kind::Part("pictures", |_| 330.0), "Picture")],
                shown: Some(|shell| shell.config.wallpaper.enabled),
            },
            all_effects(),
            section("Effects", strengths(WALL_EFFECTS, &["wall_crt", "breaks", "vision"])),
            section("Source", vec![
                switch("wallpaper.enabled", "Draw the wallpaper", "Turn off if another program does it"),
                list("wallpaper.dirs", "Folders with pictures", "", "Add a folder, like ~/Pictures"),
            ]),
        ]),
        page("effects", "Panel effects", "crt", vec![
            all_effects(),
            section("Screen", strengths(PANEL_EFFECTS, &["crt", "glow", "motion"])),
            section("Movement", strengths(PANEL_EFFECTS, &["depth", "bend", "trails"])),
            section("Faults", strengths(PANEL_EFFECTS, &["glitches"])),
        ]),
        page("frame", "Frame and bar", "select_window", vec![
            section("Frame", vec![
                slider("frame.thickness", "Thickness", 0.0, 30.0, "px").detail("Around the screen"),
                slider("frame.rounding", "Corners", 0.0, 48.0, "px"),
                switch("frame.windows", "Windows like panels", "Hyprland draws their edges in the colours, width and corners of the panels"),
            ]),
            section("Bar", vec![
                switch("bar.autohide", "Hide by itself", "Until the pointer touches the left edge"),
                slider("bar.workspaces", "Workspaces", 1.0, 10.0, "").detail("That are always on the bar"),
            ]),
            section("Overview", vec![list("overview.special", "Special workspaces", "That are shown even when they are empty", "Add a name, like music")]),
            section("Favourites", vec![list("dock.apps", "Apps that come first", "In the first row of the menu of apps in tablet mode. Names of their desktop files", "Add an app, like firefox")]),
        ]),
        page("messages", "Notifications", "notifications", vec![
            section("Notifications", vec![
                Row::new(Kind::Switch, "Silent")
                    .detail("They only go to the list. Until the shell restarts")
                    .own(|shell| Value::Boolean(shell.notes.borrow().silent), |shell, next| shell.notes.borrow_mut().silent = next.as_bool().unwrap_or(false)),
                slider("notifications.timeout", "Stay on the screen", 1.0, 30.0, "s"),
            ]),
            section("Short messages", vec![Row::new(
                Kind::Checks(&[("layout", "Layout"), ("locks", "Caps and Num"), ("sound", "Sound"), ("power", "Power"), ("connections", "Connections"), ("modes", "Modes")], 0),
                "Tell about",
            )
            .key("toasts.show")
            .detail("In the bottom right corner")]),
        ]),
        page("calendar", "Calendar", "calendar_month", vec![
            section("Calendars", vec![
                telling(Row::new(Kind::List("Add a link or a file"), "Calendars"), |shell| {
                    let wrong: Vec<String> = shell.agenda.borrow().troubles.iter().map(|(name, trouble)| format!("\nNot read: {name}, {trouble}")).collect();
                    format!("Links to iCal files, such as the secret address of Google Calendar, or .ics files and folders. They are kept apart from the config{}", wrong.concat())
                })
                    .words("events ics ical google caldav agenda meetings")
                    .own(
                        |shell| Value::Array(shell.agenda.borrow().calendars().iter().cloned().map(Value::String).collect()),
                        |shell, next| shell.agenda.borrow_mut().set_calendars(names(&next)),
                    ),
            ]),
            section("Your plans", vec![
                Row::new(Kind::Button("arrow_downward", |shell| {
                    let asked = std::process::Command::new("xdg-user-dir").arg("DOWNLOAD").output();
                    let folder = asked.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).ok().filter(|f| !f.is_empty());
                    let folder = folder.or_else(|| std::env::var("HOME").ok()).unwrap_or_default();
                    let path = std::path::Path::new(&folder).join(format!("plans-{}.ics", crate::parts::agenda::today()));
                    match std::fs::write(&path, shell.agenda.borrow().plans.ics()) {
                        Ok(()) => {
                            shell.panels.borrow_mut().close();
                            crate::system::apps::start(&["xdg-open".into(), folder], None);
                        }
                        Err(error) => log::error!("{}: {error}", path.display()),
                    }
                }), "Save them as a file")
                    .detail("An .ics file in the downloads, for any other calendar")
                    .words("export ics ical backup"),
            ]),
            section("Pictures and maps", vec![
                text("calendar.reader", "Server of the model", "It reads plans from pictures, and speaks as OpenAI does: llama.cpp or Ollama. A computer without one asks a paired computer", "http://127.0.0.1:8080").words("ai llm neural network vision screenshot photo import"),
                text("calendar.model", "Model", "Its name there. Without one it is the first that sees pictures", "The first that sees").words("ai llm neural network vision"),
                text("calendar.language", "Language of the plans", "Names and notes are translated into it, such as Russian. Without one they stay as they are in the picture", "That of the picture").words("ai translate translation russian english"),
                switch("calendar.maps", "Maps of the places", "The place of a plan that is opened is looked for on OpenStreetMap").words("map osm address location geo"),
            ]),
            section("Reminders", vec![
                Row::new(
                    Kind::Choice(&[("never", "Never"), ("0", "At once"), ("5", "5 min"), ("10", "10 min"), ("15", "15 min"), ("30", "30 min")]),
                    "Before an event",
                )
                .detail("Of the calendars above, with a button to join the call. Your own plans have reminders of their own")
                .own(
                    |shell| Value::String(shell.agenda.borrow().remind().map_or_else(|| "never".into(), |m| m.to_string())),
                    |shell, next| shell.agenda.borrow_mut().set_remind(next.as_str().and_then(|t| t.parse().ok())),
                )
                .wide(),
            ]),
        ]),
        page("launcher", "Launcher", "apps", vec![
            section("Projects", vec![
                list("projects.dirs", "Folders with projects", "Every folder inside is a project", "Add a folder"),
                text("projects.open", "Open with", "A command. It starts in the folder of the project", ""),
            ]),
            section("Search", vec![
                switch("clipboard.history", "Clipboard history", "Needs wl-clipboard and cliphist"),
                switch("clipboard.forget", "Forget the clipboard", "Clears the history with the lock, sleep and the end of the session"),
            ]),
        ]),
        page("defaults", "Default programs", "open_in_new", vec![section(
            "What opens",
            [
                ("browser", "Browser", "default programs open with web links internet"),
                ("files", "Folders", "default programs open with file manager"),
                ("terminal", "Terminal", "default programs open with console"),
                ("text", "Text", "default programs open with editor code"),
                ("image", "Pictures", "default programs open with images photos viewer"),
                ("video", "Video", "default programs open with player films"),
                ("audio", "Music", "default programs open with player sound"),
                ("documents", "PDF and books", "default programs open with reader documents"),
                ("archives", "Archives", "default programs open with zip"),
                ("mail", "Mail", "default programs open with letters"),
                ("torrents", "Torrents", "default programs open with magnet"),
            ]
            .into_iter()
            .map(|(name, title, words)| Row::new(Kind::Opener(name), title).words(words))
            .collect(),
        )]),
        Page {
            source: Some("wifi"),
            words: "network internet password",
            shown: Some(|shell| shell.system.network.has_wifi),
            ..page("wifi", "Wi-Fi", "wifi", vec![])
        },
        Page {
            source: Some("bluetooth"),
            words: "headphones mouse pair",
            shown: Some(|shell| shell.system.bluetooth.is_some()),
            ..page("bluetooth", "Bluetooth", "bluetooth", vec![])
        },
        Page {
            words: "link pair share computers pc laptop phone android tailscale send files clipboard remote",
            ..page("devices", "Devices", "computer", vec![
                section("This one", vec![switch(
                    "link.enabled",
                    "Link with my devices",
                    "A computer needs chili-shell, a phone the app Chili Link, and all of them the same account of Tailscale. Only those you pair can do anything here",
                )]),
                section("Others", vec![Row::new(
                    Kind::Part("computers", |shell| crate::parts::machines::height(&shell.links)),
                    "Devices",
                )
                .words("pair forget send file")]),
            ])
        },
        Page {
            shown: Some(|shell| !shell.audio.sinks.is_empty()),
            ..page("sound", "Sound", "volume_up", vec![
                section("Volume", vec![Row::new(Kind::Part("sound", |_| 148.0), "Volume").words("mute loud")]),
                section("Devices", vec![Row::new(
                    Kind::Part("devices", |shell| 92.0 + crate::parts::devices::rows(shell) as f32 * 38.0),
                    "Output and input",
                )
                .words("speaker microphone headphones")]),
                section("Programs", vec![Row::new(Kind::Part("mixer", |_| 170.0), "Mixer").words("volume of programs")]),
            ])
        },
        page("display", "Screen", "light_mode", vec![
            section("Light", vec![
                Row::new(Kind::Slider(Range { from: 1.0, to: 100.0, step: 1.0, unit: "%", stops: &[], show: None }), "Brightness")
                    .shown(|shell| shell.state.brightness.is_some())
                    .own(
                        |shell| Value::Integer(shell.state.brightness.unwrap_or(0) as i64),
                        |shell, next| shell.ask(Request::Brightness { percent: number(&next).clamp(1.0, 100.0) as u8 }),
                    ),
                Row::new(Kind::Switch, "Night light")
                    .detail("Warm colours for the evening")
                    .shown(|shell| shell.tools.borrow().has_night)
                    .own(|shell| Value::Boolean(shell.tools.borrow_mut().night()), |shell, next| shell.tools.borrow_mut().set_night(next.as_bool().unwrap_or(false))),
            ]),
            section("Rotation", vec![
                switch("rotation.auto", "Rotate by itself", "In tablet mode. Needs iio-sensor-proxy"),
                Row::new(Kind::Choice(&[("normal", "0°"), ("left", "90°"), ("inverted", "180°"), ("right", "270°")]), "In laptop mode")
                    .key("rotation.laptop")
                    .detail("How the screen stands then")
                    .words("rotate turn orientation portrait vertical upside down"),
                text("rotation.output", "Screen to rotate", "", "The built-in one, or the first"),
            ]),
        ]),
        page("input", "Keys and tablet", "keyboard", vec![
            section("Tablet mode", vec![Row::new(Kind::Choice(&[("auto", "Auto"), ("laptop", "Laptop"), ("tablet", "Tablet")]), "Mode")
                .detail("Auto follows the hinge")
                .own(
                    |shell| {
                        Value::String(match shell.state.forced {
                            None => "auto".into(),
                            Some(chili_ipc::Mode::Laptop) => "laptop".into(),
                            Some(chili_ipc::Mode::Tablet) => "tablet".into(),
                        })
                    },
                    |shell, next| {
                        let mode = match next.as_str() {
                            Some("laptop") => ModeRequest::Laptop,
                            Some("tablet") => ModeRequest::Tablet,
                            _ => ModeRequest::Auto,
                        };
                        shell.ask(Request::Mode { mode });
                    },
                ),
                Row::new(Kind::Choice(&[("left", "Left"), ("right", "Right")]), "Status")
                    .key("tablet.side")
                    .detail("Its side while the screen is wide. On a tall one it is at the top"),
                switch("tablet.desks", "Three fingers", "A swipe to the side takes the desks along").words("workspace desktop gesture"),
                switch("tablet.swipe", "Swipe for programs", "Up from the bottom, in place of the desks. Two resting fingers bring them without it").words("launcher menu"),
                switch("tablet.mobile", "Mobile sites", "Firefox opens all of them as a phone does, from their next load. Its button with a phone excepts one").words("firefox browser web phone"),
                list("tablet.hold", "Hold for the right button", "Programs that do not open their menu under a resting finger. Classes of their windows", "Add a class, like org.telegram.desktop"),
            ]),
            section("On-screen keyboard", vec![
                switch("keyboard.auto", "Open by itself", "When a program with a text field is touched. In some, like Telegram, that is any touch"),
                switch("keyboard.suggest", "Guess the word", "Beside the caret, also when a letter is wrong. Tab takes it, held it is Tab itself").words("prediction autocorrect t9"),
                switch("keyboard.neural_us", "Neural network for English", "Writes the word by the sentence. Off, there is only a list of common words").words("ai llm language model"),
                text("keyboard.model_us", "Model for English", "A link to Hugging Face, in the ONNX format. It is loaded once", "A link to a model").words("ai llm neural network language"),
                switch("keyboard.neural_ru", "Neural network for Russian", "Writes the word by the sentence. Off, there is only a list of common words").words("ai llm language model"),
                text("keyboard.model_ru", "Model for Russian", "A link to Hugging Face, in the ONNX format. It is loaded once", "A link to a model").words("ai llm neural network language"),
                switch("keyboard.learn", "Learn my words", "For the guesses without a neural network. Kept on this computer, not from passwords and terminals"),
                list("keyboard.terminals", "Terminals", "Programs that get signs, Ctrl+C and F keys over the letters. Classes of their windows", "Add a class, like kitty"),
                switch("keyboard.split", "Split", "Halves at the sides, for thumbs"),
                Row::new(
                    Kind::Slider(Range { from: 0.6, to: 1.6, step: 0.05, unit: "", stops: &[], show: Some(|size| format!("{}%", (size * 100.0).round())) }),
                    "Size",
                )
                .key("keyboard.scale"),
                Row::new(
                    Kind::Slider(Range { from: 0.0, to: 1.0, step: 0.05, unit: "", stops: &[], show: Some(|loud| if loud > 0.0 { format!("{}%", (loud * 100.0).round()) } else { "Off".into() }) }),
                    "Sound of the keys",
                )
                .key("keyboard.sound"),
                Row::new(Kind::Checks(&[("us", "English"), ("ru", "Russian")], 1), "Layouts")
                    .key("keyboard.layouts")
                    .detail("After the next login"),
            ]),
        ]),
        Page {
            words: "stylus wacom eraser finger touch radial",
            ..page("pen", "Pen", "stylus", vec![
                section("Try it", vec![Row::new(Kind::Part("pad", |_| 240.0), "Paper").words("test pressure eraser")]),
                section("Touch", vec![{
                    let mut row = switch("pen.only", "Only the pen in programs", "").words("palm fingers touchscreen draw");
                    row.detail_of = Some(|_| {
                        if chili_services::hand::pens().is_empty() {
                            "No pen is found, so the fingers work everywhere".into()
                        } else {
                            "Fingers touch the panels, the keyboard and the edges of the shell".into()
                        }
                    });
                    row
                }]),
                section("Pointer", vec![
                    switch("pen.dot", "A dot under the pen", "Instead of the arrow, while the pen is near").words("cursor pointer stylus"),
                    switch("pen.trail", "Drop", "Around the dot, drawn out into a tail when the pen goes").words("cursor pointer stylus tail trail"),
                ]),
                section("Menu around the hand", vec![
                    Row::new(Kind::Choice(&[("first", "First"), ("second", "Second"), ("eraser", "Eraser"), ("none", "None")]), "Button of the pen")
                        .key("pen.button")
                        .detail("Hold it, point and let go. Let go at once, the menu stays")
                        .words("radial menu stylus")
                        .wide(),
                    switch("pen.fingers", "Two fingers", "Rest them for half a second, go to an item and lift them. On an empty desk one is enough").words("radial menu touch"),
                ]),
                section("Pressure", vec![
                    Row::new(Kind::Slider(Range { from: 0.0, to: 0.5, step: 0.05, unit: "", stops: &[], show: Some(percent) }), "Lightest touch")
                        .key("pen.light")
                        .detail("What is lighter does not draw"),
                    Row::new(Kind::Slider(Range { from: 0.3, to: 1.0, step: 0.05, unit: "", stops: &[], show: Some(percent) }), "Full pressure")
                        .key("pen.hard")
                        .detail("Less for a light hand"),
                ]),
                section("Notes", vec![text("pen.notes", "Notes", "A command for handwriting", "")]),
            ])
        },
        page("power", "Power", "bolt", vec![
            section("Now", vec![
                Row::new(Kind::Choice(&[("power-saver", "Saver"), ("balanced", "Normal"), ("performance", "Turbo")]), "Profile")
                    .shown(|shell| !shell.system.profiles.is_empty())
                    .own(
                        |shell| Value::String(shell.system.profile.clone()),
                        |shell, next| {
                            if let Some(profile) = next.as_str() {
                                crate::system::status::set_profile(&shell.runtime, profile.to_owned());
                            }
                        },
                    ),
                Row::new(Kind::Switch, "Stay awake")
                    .detail("Nothing below happens. Until the shell restarts")
                    .own(|shell| Value::Boolean(shell.awake.get()), |shell, next| shell.awake.set(next.as_bool().unwrap_or(false))),
            ]),
            section("Power button", vec![
                Row::new(Kind::Choice(&[("sleep", "Sleep"), ("lock", "Lock"), ("menu", "Menu"), ("system", "System")]), "When pressed")
                    .key("power.button")
                    .detail("Sleep locks the screen first. System leaves it to logind")
                    .words("power key hardware suspend turn off")
                    .wide(),
            ]),
            section("When nobody is here", vec![
                wait("idle.lock", "Lock"),
                wait("idle.screen_off", "Turn the screen off"),
                wait("idle.sleep", "Sleep"),
                wait("idle.sleep_on_battery", "Sleep on battery"),
            ]),
        ]),
        page("lock", "Lock screen", "lock", vec![section("Lock", vec![
            switch("lock.before_sleep", "Before sleep", "So that it wakes up locked"),
            switch("lock.fingerprint", "Fingerprint", "Besides the password. Needs fprintd"),
            Row::new(
                Kind::Slider(Range { from: 0.0, to: 1.0, step: 0.05, unit: "", stops: &[], show: Some(|loud| if loud > 0.0 { format!("{}%", (loud * 100.0).round()) } else { "Off".into() }) }),
                "Sound of the lock",
            )
            .key("lock.sound")
            .detail("When it locks and opens. Silent when it locks because nobody is here")
            .words("volume click unlock"),
            Row::new(Kind::Button("lock", |shell| shell.ask(Request::Lock)), "Lock now"),
        ])]),
        Page {
            words: "startup boot login greeter",
            // Until the probe has told, so that it can be found and opened at once.
            shown: Some(|shell| {
                let health = shell.health.borrow();
                !health.ready() || health.here("start-login") || health.here("start-logo")
            }),
            ..page("start", "Startup", "power_settings_new", vec![section("From the next start of the computer", vec![
                starting(
                    Row::new(Kind::Switch, "Login screen")
                        .words("greeter greetd ly sddm gdm password session")
                        .own(
                            |shell| Value::Boolean(shell.health.borrow().starts("start-login")),
                            |shell, next| shell.health.borrow_mut().set_start(shell, "start-login", next.as_bool().unwrap_or(false)),
                        ),
                    |shell| shell.health.borrow().here("start-login"),
                    |shell| shell.health.borrow().can_start("start-login"),
                    |shell| with_note("The lock of the shell instead of another login. Off brings the old one back", shell, "start-login"),
                ),
                starting(
                    Row::new(Kind::Switch, "Animated logo")
                        .words("boot splash plymouth grub loader firmware uefi quiet arch")
                        .own(
                            |shell| Value::Boolean(shell.health.borrow().starts("start-logo")),
                            |shell, next| shell.health.borrow_mut().set_start(shell, "start-logo", next.as_bool().unwrap_or(false)),
                        ),
                    |shell| shell.health.borrow().here("start-logo"),
                    |shell| shell.health.borrow().can_start("start-logo"),
                    |shell| with_note("Linux starts without the boot loader and its words. The old loader stays in the boot menu of the firmware", shell, "start-logo"),
                ),
            ])])
        },
        Page {
            badge: Some(|shell| shell.health.borrow().lacking()),
            ..page("health", "Health", "health", super::health::sections())
        },
        page("about", "About", "computer", vec![
            section("Computer", vec![Row::new(Kind::Part("host", |_| 110.0), "Computer").words("kernel uptime linux")]),
            section("Shell", vec![Row::new(
                Kind::Button("restart_alt", |shell| {
                    shell.panels.borrow_mut().close();
                    (shell.post())(Message::Quit);
                }),
                "Restart",
            )
            .detail("The shell starts anew, after an update or when something hangs")
            .words("restart reload daemon")]),
            section("Settings", vec![
                {
                    let mut row = Row::new(
                        Kind::Button("folder_open", |shell| {
                            shell.panels.borrow_mut().close();
                            if let Ok(path) = chili_services::config::path() {
                                crate::system::apps::start(&["xdg-open".into(), path.display().to_string()], None);
                            }
                        }),
                        "File",
                    );
                    row.detail_of = Some(|_| super::prefs::Prefs::new().short_path());
                    row
                },
                Row::new(Kind::Button("restart_alt", |shell| shell.panels.borrow_mut().tidy()), "Arrange the dashboard anew")
                    .detail("Its blocks go back to where they were at first"),
                Row::new(Kind::Button("edit", |shell| {
                    let screen = shell.focused_screen();
                    let mut panels = shell.panels.borrow_mut();
                    panels.show("dashboard", &screen, shell.tablet());
                    panels.edit(true);
                }), "Edit the dashboard")
                    .detail("Its pages, the widgets on them and what is set in each"),
            ]),
        ]),
    ]
}

/// Any number as f64.
pub fn number(value: &Value) -> f64 {
    match value {
        Value::Integer(i) => *i as f64,
        Value::Float(f) => *f,
        _ => 0.0,
    }
}

/// The names of a list or of checks.
pub fn names(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| items.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
        .unwrap_or_default()
}

/// Rows with all the words, by their parts: the title of the page and the part, then the rows.
pub fn find<'a>(pages: &'a [Page], shell: &'a Shell, query: &str) -> Vec<(&'a Page, String, Vec<&'a Row>)> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let fits = |texts: &[&str]| {
        let all = texts.join(" ").to_lowercase();
        words.iter().all(|w| all.contains(w.as_str()))
    };
    let mut found = Vec::new();
    for page in order(pages, shell) {
        if page.source.is_some() {
            if fits(&[page.title, page.words]) {
                found.push((page, page.title.to_owned(), Vec::new()));
            }
            continue;
        }
        for (section, rows) in page.visible(shell) {
            let some: Vec<&Row> = rows
                .into_iter()
                .filter(|row| {
                    let options: Vec<&str> = match &row.kind {
                        Kind::Choice(o) | Kind::Checks(o, _) => o.iter().map(|(_, t)| *t).collect(),
                        _ => Vec::new(),
                    };
                    let detail = row.detail_text(shell);
                    let mut texts = vec![page.title, section.title, row.title, detail.as_str(), row.words];
                    texts.extend(options);
                    fits(&texts)
                })
                .collect();
            if !some.is_empty() {
                found.push((page, format!("{} / {}", page.title, section.title), some));
            }
        }
    }
    found
}

/// The pages that are shown, in the order of their groups.
pub fn order<'a>(pages: &'a [Page], shell: &'a Shell) -> impl Iterator<Item = &'a Page> + 'a {
    GROUPS
        .iter()
        .flat_map(|g| g.pages.iter())
        .filter_map(move |name| pages.iter().find(|p| p.name == *name))
        .filter(move |p| p.is_shown(shell))
}
