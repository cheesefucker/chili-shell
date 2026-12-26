use std::{
    env,
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use serde_json::Value;

#[allow(dead_code)] // read by the overview of windows, still to come
#[derive(Debug, Clone, Default)]
pub struct Monitor {
    pub id: i64,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub scale: f32,
    pub transform: i32,
    pub workspace: i64,
    /// The name of the special workspace shown on it, without `special:`.
    pub special: Option<String>,
    pub focused: bool,
}

#[allow(dead_code)] // read by the overview of windows, still to come
#[derive(Debug, Clone, Default)]
pub struct Workspace {
    pub id: i64,
    pub name: String,
    pub monitor: String,
    pub windows: u32,
}

#[allow(dead_code)] // read by the overview of windows, still to come
#[derive(Debug, Clone, Default)]
pub struct Client {
    /// Another window can get it once this one is closed.
    pub address: String,
    /// What tells it from every other window, also from an earlier one with the same address.
    pub identity: String,
    pub workspace: i64,
    pub workspace_name: String,
    pub at: [i32; 2],
    pub size: [i32; 2],
    pub class: String,
    pub title: String,
    pub focus: i64,
    pub floating: bool,
    pub fullscreen: bool,
    /// It takes the whole screen, and not only the room between the panels.
    pub covers: bool,
    pub pid: i64,
    pub monitor: i64,
}

/// What Hyprland shows, as it was when it was last asked.
#[allow(dead_code)] // read by the overview of windows, still to come
#[derive(Debug, Clone, Default)]
pub struct Hypr {
    pub monitors: Vec<Monitor>,
    pub workspaces: Vec<Workspace>,
    pub clients: Vec<Client>,
    pub active_window: String,
    /// The physical keyboard, the code of its layout in capitals and its name.
    pub keyboard: String,
    pub layout: String,
    pub layout_title: String,
    /// There is something to switch to.
    pub several: bool,
    /// The content goes against the fingers on the touchpad, not with them.
    pub unnatural: bool,
    /// How often its config was read again, which takes away what the shell has set.
    pub reloads: u32,
}

impl Hypr {
    pub fn monitor(&self, name: &str) -> Option<&Monitor> {
        self.monitors.iter().find(|m| m.name == name)
    }

    pub fn focused(&self) -> Option<&Monitor> {
        self.monitors.iter().find(|m| m.focused)
    }

    /// Windows of a workspace, at most eight, as the bar shows them.
    pub fn windows_of(&self, workspace: i64) -> Vec<&Client> {
        self.clients
            .iter()
            .filter(|c| c.workspace == workspace)
            .take(8)
            .collect()
    }
}

fn dir() -> Option<PathBuf> {
    let runtime = env::var_os("XDG_RUNTIME_DIR")?;
    let signature = env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    Some(PathBuf::from(runtime).join("hypr").join(signature))
}

/// Asks Hyprland something on its request socket.
pub fn request(command: &str) -> Result<String> {
    let path = dir().context("not in Hyprland")?.join(".socket.sock");
    let mut stream = UnixStream::connect(path)?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.write_all(command.as_bytes())?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    Ok(answer)
}

/// Whether natural scrolling of the touchpad is off. It is taken for on when nobody answers.
fn unnatural() -> bool {
    let Ok(answer) = request("j/getoption input:touchpad:natural_scroll") else {
        return false;
    };
    let option: Value = serde_json::from_str(&answer).unwrap_or_default();
    match (option["bool"].as_bool(), option["int"].as_i64()) {
        (Some(on), _) => !on,
        (_, Some(on)) => on == 0,
        _ => false,
    }
}

/// What Hyprland is told to do. It is written differently for a config in Lua and for the old one.
#[derive(Debug, Clone, PartialEq)]
pub enum Do {
    Workspace(i64),
    /// Opens or closes a special workspace, by its name without the prefix.
    Special(String),
    /// Also goes to its workspace. A window is chosen as in the rules: `address:0x…`, `pid:…`.
    Focus(String),
    Close(String),
    /// Takes a window to a workspace and stays here.
    Move { window: String, workspace: String },
    /// Moves a floating window by so much.
    Shift { window: String, by: [i32; 2] },
    /// Two windows take the places of each other.
    Swap { window: String, with: String },
    /// The next tile comes to this side of the one in focus.
    Aside(Way),
    /// Makes a window so much wider and taller. Its neighbours give way.
    Resize { window: String, by: [i32; 2] },
    /// Over the whole screen or only between the panels, and back.
    Full { window: String, covers: bool },
    /// Out of the tiles, and back.
    Float(String),
    /// Whether a window slides to its new place and size, or is there at once.
    Glide(String, bool),
    /// The key that browsers and file managers know.
    Back,
    Screens(bool),
    Exit,
    /// The pointer goes to this place.
    Point([i32; 2]),
    /// The compositor finds out what is under the pointer only when it moves. What has come
    /// under a pointer that stands still gets it once it is moved to where it already is.
    Stir,
}

/// A side of a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Left,
    Right,
    Up,
    Down,
}

impl Way {
    fn letter(self) -> char {
        match self {
            Self::Left => 'l',
            Self::Right => 'r',
            Self::Up => 'u',
            Self::Down => 'd',
        }
    }
}

/// A string of Lua. Names come from programs, and must not end the string.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars().filter(|c| !c.is_control()) {
        if matches!(c, '"' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

impl Do {
    fn lua(&self) -> String {
        let inside = match self {
            Self::Workspace(id) => format!("focus({{ workspace = \"{id}\" }})"),
            Self::Special(name) => format!("workspace.toggle_special({})", quoted(name)),
            Self::Focus(window) => format!("focus({{ window = {} }})", quoted(window)),
            Self::Close(window) => format!("window.close({{ window = {} }})", quoted(window)),
            Self::Move { window, workspace } => {
                format!("window.move({{ window = {}, workspace = {}, follow = false }})", quoted(window), quoted(workspace))
            }
            Self::Shift { window, by: [x, y] } => {
                format!("window.move({{ x = {x}, y = {y}, relative = true, window = {} }})", quoted(window))
            }
            Self::Swap { window, with } => format!("window.swap({{ window = {}, target = {} }})", quoted(window), quoted(with)),
            Self::Aside(way) => format!("layout(\"preselect {}\")", way.letter()),
            Self::Resize { window, by: [x, y] } => {
                format!("window.resize({{ x = {x}, y = {y}, relative = true, window = {} }})", quoted(window))
            }
            Self::Full { window, covers } => {
                let mode = if *covers { "fullscreen" } else { "maximized" };
                format!("window.fullscreen({{ mode = \"{mode}\", action = \"toggle\", window = {} }})", quoted(window))
            }
            Self::Float(window) => format!("window.float({{ action = \"toggle\", window = {} }})", quoted(window)),
            Self::Glide(window, on) => {
                let still = if *on { "unset" } else { "1" };
                format!("window.set_prop({{ window = {}, prop = \"no_anim\", value = \"{still}\" }})", quoted(window))
            }
            Self::Back => "send_shortcut({ mods = \"\", key = \"XF86Back\", window = \"activewindow\" })".into(),
            Self::Screens(on) => format!("dpms({{ action = \"{}\" }})", if *on { "enable" } else { "disable" }),
            Self::Exit => "exit()".into(),
            Self::Point([x, y]) => format!("cursor.move({{ x = {x}, y = {y} }})"),
            Self::Stir => "cursor.move({ x = hl.get_cursor_pos().x, y = hl.get_cursor_pos().y })".into(),
        };
        format!("hl.dsp.{inside}")
    }

    fn legacy(&self) -> String {
        let line = match self {
            Self::Workspace(id) => format!("workspace {id}"),
            Self::Special(name) => format!("togglespecialworkspace {name}"),
            Self::Focus(window) => format!("focuswindow {window}"),
            Self::Close(window) => format!("closewindow {window}"),
            Self::Move { window, workspace } => format!("movetoworkspacesilent {workspace},{window}"),
            Self::Shift { window, by: [x, y] } => format!("movewindowpixel {x} {y},{window}"),
            // It is for the window in focus.
            Self::Swap { with, .. } => format!("swapwindow {with}"),
            Self::Aside(way) => format!("layoutmsg preselect {}", way.letter()),
            Self::Resize { window, by: [x, y] } => format!("resizewindowpixel {x} {y},{window}"),
            // It is for the window in focus.
            Self::Full { covers, .. } => format!("fullscreen {}", if *covers { 0 } else { 1 }),
            Self::Float(window) => format!("togglefloating {window}"),
            Self::Glide(window, on) => format!("setprop {window} noanim {}", if *on { "unset" } else { "1" }),
            Self::Back => "sendshortcut ,XF86Back,activewindow".into(),
            Self::Screens(on) => format!("dpms {}", if *on { "on" } else { "off" }),
            Self::Exit => "exit".into(),
            Self::Point([x, y]) => format!("movecursor {x} {y}"),
            Self::Stir => match request("cursorpos").ok().as_deref().and_then(|a| a.trim().split_once(',')) {
                Some((x, y)) => format!("movecursor {} {}", x.trim(), y.trim()),
                None => String::new(),
            },
        };
        line.chars().filter(|c| !c.is_control()).collect()
    }
}

/// Whether the config of Hyprland is in Lua. An answer is remembered.
fn lua() -> bool {
    static LUA: OnceLock<bool> = OnceLock::new();
    if let Some(known) = LUA.get() {
        return *known;
    }
    match request("j/status") {
        Ok(answer) => {
            let status: Value = serde_json::from_str(&answer).unwrap_or_default();
            *LUA.get_or_init(|| status["configProvider"] == "lua")
        }
        Err(_) => false,
    }
}

/// Sends a command and tells when Hyprland did not like it.
fn tell(command: &str) {
    match request(command) {
        Ok(answer) if answer.split_whitespace().all(|word| word == "ok") => {}
        Ok(answer) => log::warn!("hyprland does not take {command:?}: {}", answer.trim()),
        Err(error) => log::warn!("hyprland: {error:#}"),
    }
}

/// Does it on a thread of its own, one after another as they were asked for.
fn later(work: impl FnOnce() + Send + 'static) {
    type Work = Box<dyn FnOnce() + Send>;
    static LINE: OnceLock<mpsc::Sender<Work>> = OnceLock::new();
    let line = LINE.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Work>();
        thread::spawn(move || rx.into_iter().for_each(|work| work()));
        tx
    });
    let _ = line.send(Box::new(work));
}

/// Hides the pointer, or shows it again.
pub fn hide_cursor(hidden: bool) {
    later(move || {
        tell(&if lua() { format!("eval hl.config({{ cursor = {{ invisible = {hidden} }} }})") } else { format!("keyword cursor:invisible {hidden}") });
    });
}

/// Tells Hyprland to do something, without waiting for it.
pub fn run(what: Do) {
    later(move || {
        let line = if lua() { what.lua() } else { what.legacy() };
        tell(&format!("dispatch {line}"));
    });
}

/// Does all of it at once, so that nothing is seen of what is between, and looks right away how the
/// windows stand after it: Hyprland does not tell when two of them have changed places.
pub fn all(what: Vec<Do>) {
    later(move || {
        let lines: Vec<String> = what.iter().map(|w| format!("dispatch {}", if lua() { w.lua() } else { w.legacy() })).collect();
        tell(&format!("[[BATCH]]{}", lines.join(";")));
        if let Ok(asker) = ASKER.lock()
            && let Some(asker) = asker.as_ref()
        {
            let _ = asker.send(Due::Now);
        }
    });
}

/// Puts a tile to a side of another one, on the workspace of that one. It leaves the tiles for a
/// moment, and comes back where the other one makes room.
pub fn beside(window: &str, other: &str, way: Way, workspace: String) -> Vec<Do> {
    vec![
        Do::Move { window: window.into(), workspace: "special:chili-hand".into() },
        Do::Focus(other.into()),
        Do::Aside(way),
        Do::Move { window: window.into(), workspace },
        Do::Focus(window.into()),
    ]
}

/// Does something with the window that has the focus, or with another once it has it.
pub fn after(window: Option<String>, work: impl FnOnce() + Send + 'static) {
    later(move || {
        if let Some(window) = window {
            let what = Do::Focus(window);
            tell(&format!("dispatch {}", if lua() { what.lua() } else { what.legacy() }));
            // The program hears of it a little later.
            thread::sleep(Duration::from_millis(60));
        }
        work();
    });
}

/// Where the pointer is, over all the screens.
pub fn pointer() -> Option<[f32; 2]> {
    let answer = request("cursorpos").inspect_err(|error| log::warn!("hyprland: {error:#}")).ok()?;
    let (x, y) = answer.trim().split_once(',')?;
    Some([x.trim().parse().ok()?, y.trim().parse().ok()?])
}

/// Shows another theme of cursors, and waits until it is there. The settings of GTK stay as they
/// are: this is not the choice of the user.
pub fn cursor(theme: &str, size: u32) {
    let synced = request("j/getoption cursor:sync_gsettings_theme")
        .ok()
        .and_then(|answer| serde_json::from_str::<Value>(&answer).ok())
        .is_some_and(|option| option["bool"].as_bool().or_else(|| option["int"].as_i64().map(|i| i != 0)).unwrap_or(false));
    let sync = |on: bool| {
        if synced {
            tell(&if lua() {
                format!("eval hl.config({{ cursor = {{ sync_gsettings_theme = {on} }} }})")
            } else {
                format!("keyword cursor:sync_gsettings_theme {on}")
            });
        }
    };
    sync(false);
    tell(&format!("setcursor {theme} {size}"));
    sync(true);
}

/// The part of the pressure of a pen that the programs get, from the lightest to the full one.
pub fn press(light: f64, hard: f64) {
    // What was not changed is left to the pen.
    let light = if light <= 0.0 { -1.0 } else { light };
    let hard = if hard >= 1.0 { -1.0 } else { hard };
    later(move || {
        tell(&if lua() {
            format!("eval hl.config({{ input = {{ tablettool = {{ pressure_range_min = {light:.2}, pressure_range_max = {hard:.2} }} }} }})")
        } else {
            format!("[[BATCH]]keyword input:tablettool:pressure_range_min {light:.2}; keyword input:tablettool:pressure_range_max {hard:.2}")
        });
    });
}

/// The shell moves its own layers. Hyprland would fade and slide them on top of that.
pub fn still() {
    later(|| {
        tell(if lua() {
            "eval hl.layer_rule({ name = \"chili-still\", match = { namespace = \"^chili-.*$\" }, no_anim = true })"
        } else {
            "keyword layerrule noanim,^(chili-.*)$"
        });
    });
}

/// The edges that windows wear: those of the plates.
#[derive(Debug, Clone, PartialEq)]
pub struct Dress {
    /// The edge of the active window and of the others, as `rrggbb`.
    pub lit: String,
    pub edge: String,
    pub width: u32,
    /// Hyprland draws the edge outside of the corner, so it is smaller by the width.
    pub corner: u32,
}

/// Windows take these edges, or what the config of Hyprland says.
pub fn dress(dress: Option<Dress>) {
    later(move || {
        let Some(Dress { lit, edge, width, corner }) = dress else {
            tell("reload config-only");
            return;
        };
        if lua() {
            tell(&format!(
                "eval hl.config({{ general = {{ border_size = {width}, col = {{ active_border = {{ colors = {{ \"rgba({lit}ff)\" }}, angle = 0 }}, inactive_border = {{ colors = {{ \"rgba({edge}ff)\" }}, angle = 0 }} }} }}, decoration = {{ rounding = {corner}, rounding_power = 2 }} }})"
            ));
        } else {
            tell(&format!(
                "[[BATCH]]keyword general:border_size {width}; keyword general:col.active_border rgba({lit}ff); keyword general:col.inactive_border rgba({edge}ff); keyword decoration:rounding {corner}; keyword decoration:rounding_power 2"
            ));
        }
    });
}

/// What the windows wore before they went bare: the gaps, the border and the corners.
#[derive(Clone)]
struct Worn {
    out: Vec<i64>,
    inside: Vec<i64>,
    border: i64,
    corner: i64,
}

fn worn() -> Option<Worn> {
    let read = |name: &str| json(&format!("getoption {name}")).ok();
    let sides = |v: Value| -> Vec<i64> {
        let text = v["css"].as_str().or(v["custom"].as_str()).unwrap_or("").to_owned();
        text.split_whitespace().filter_map(|w| w.parse().ok()).collect()
    };
    Some(Worn {
        out: Some(sides(read("general:gaps_out")?)).filter(|s| s.len() == 4)?,
        inside: Some(sides(read("general:gaps_in")?)).filter(|s| s.len() == 4)?,
        border: read("general:border_size")?["int"].as_i64()?,
        corner: read("decoration:rounding")?["int"].as_i64()?,
    })
}

fn wear(to: &Worn) {
    if lua() {
        let sides = |s: &[i64]| format!("{{ top = {}, right = {}, bottom = {}, left = {} }}", s[0], s[1], s[2], s[3]);
        tell(&format!(
            "eval hl.config({{ general = {{ gaps_out = {}, gaps_in = {}, border_size = {} }}, decoration = {{ rounding = {} }} }})",
            sides(&to.out),
            sides(&to.inside),
            to.border,
            to.corner
        ));
    } else {
        let sides = |s: &[i64]| s.iter().map(i64::to_string).collect::<Vec<_>>().join(" ");
        tell(&format!(
            "[[BATCH]]keyword general:gaps_out {}; keyword general:gaps_in {}; keyword general:border_size {}; keyword decoration:rounding {}",
            sides(&to.out),
            sides(&to.inside),
            to.border,
            to.corner
        ));
    }
}

/// Some programs ask to be maximized when they start, as they were when they were closed, and would
/// lie over what is on the workspace already. Alone a window has the whole screen without that.
fn share(on: bool) {
    if lua() {
        tell(&format!("eval hl.window_rule({{ name = \"chili-share\", match = {{ class = \".*\" }}, suppress_event = \"maximize\", enabled = {on} }})"));
    } else if on {
        tell("keyword windowrule suppressevent maximize, class:.*");
    }
}

/// On a tablet a window goes from edge to edge, with nothing around it. `fresh` tells that the
/// config was read again, so what the windows wear now is its own.
pub fn bare(on: bool, fresh: bool) {
    static BEFORE: Mutex<Option<Worn>> = Mutex::new(None);
    later(move || {
        let Ok(mut before) = BEFORE.lock() else { return };
        // There is no rule to take away before the first time.
        if on || before.is_some() {
            share(on);
        }
        if on {
            if fresh || before.is_none() {
                *before = worn();
            }
            wear(&Worn { out: vec![0; 4], inside: vec![2; 4], border: 0, corner: 0 });
        } else if let Some(worn) = before.take() {
            // A shell that began while they were bare does not know what they wore.
            if worn.out.iter().all(|s| *s == 0) {
                tell("reload config-only");
            } else {
                wear(&worn);
            }
        }
    });
}

fn json(command: &str) -> Result<Value> {
    Ok(serde_json::from_str(&request(&format!("j/{command}"))?)?)
}

fn int(v: &Value, key: &str) -> i64 {
    v[key].as_i64().unwrap_or(0)
}

fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_owned()
}

fn monitors() -> Result<Vec<Monitor>> {
    Ok(json("monitors")?
        .as_array()
        .context("monitors")?
        .iter()
        .map(|m| {
            let special = m["specialWorkspace"]["name"]
                .as_str()
                .filter(|n| !n.is_empty())
                .map(|n| n.trim_start_matches("special:").to_owned());
            Monitor {
                id: int(m, "id"),
                name: text(m, "name"),
                x: int(m, "x") as i32,
                y: int(m, "y") as i32,
                width: int(m, "width") as i32,
                height: int(m, "height") as i32,
                scale: m["scale"].as_f64().unwrap_or(1.0) as f32,
                transform: int(m, "transform") as i32,
                workspace: int(&m["activeWorkspace"], "id"),
                special,
                focused: m["focused"].as_bool().unwrap_or(false),
            }
        })
        .collect())
}

fn workspaces() -> Result<Vec<Workspace>> {
    Ok(json("workspaces")?
        .as_array()
        .context("workspaces")?
        .iter()
        .map(|w| Workspace {
            id: int(w, "id"),
            name: text(w, "name"),
            monitor: text(w, "monitor"),
            windows: int(w, "windows") as u32,
        })
        .collect())
}

fn clients() -> Result<Vec<Client>> {
    Ok(json("clients")?
        .as_array()
        .context("clients")?
        .iter()
        .filter(|c| c["mapped"].as_bool().unwrap_or(true))
        .map(|c| {
            let pair = |key: &str| {
                [
                    c[key][0].as_i64().unwrap_or(0) as i32,
                    c[key][1].as_i64().unwrap_or(0) as i32,
                ]
            };
            Client {
                address: text(c, "address"),
                // An older Hyprland does not number its windows.
                identity: c["stableId"].as_str().map_or_else(|| format!("pid {}", int(c, "pid")), str::to_owned),
                workspace: int(&c["workspace"], "id"),
                workspace_name: text(&c["workspace"], "name"),
                at: pair("at"),
                size: pair("size"),
                class: text(c, "class"),
                title: text(c, "title"),
                focus: int(c, "focusHistoryID"),
                floating: c["floating"].as_bool().unwrap_or(false),
                fullscreen: int(c, "fullscreen") > 0,
                covers: int(c, "fullscreen") & 2 != 0,
                pid: int(c, "pid"),
                monitor: int(c, "monitor"),
            }
        })
        .collect())
}

/// The on-screen keyboard is a device too, but its layout is its own business.
fn keyboard() -> (String, String, String, bool) {
    let Ok(devices) = json("devices") else {
        return Default::default();
    };
    let physical: Vec<&Value> = devices["keyboards"]
        .as_array()
        .map(|k| {
            k.iter()
                .filter(|k| !text(k, "name").starts_with("hl-virtual-keyboard"))
                .collect()
        })
        .unwrap_or_default();
    let Some(current) = physical
        .iter()
        .find(|k| k["main"].as_bool().unwrap_or(false))
        .or_else(|| physical.iter().find(|k| text(k, "layout").contains(',')))
    else {
        return Default::default();
    };
    let layout = text(current, "layout");
    let index = int(current, "active_layout_index").max(0) as usize;
    let code = layout.split(',').nth(index).unwrap_or("").trim().to_owned();
    let title = match code.as_str() {
        "us" | "gb" => "English".to_owned(),
        "ru" => "Russian".to_owned(),
        "ua" => "Ukrainian".to_owned(),
        "de" => "German".to_owned(),
        "fr" => "French".to_owned(),
        "es" => "Spanish".to_owned(),
        _ => text(current, "active_keymap"),
    };
    (text(current, "name"), code.to_uppercase(), title, layout.contains(','))
}

/// Switches the physical keyboard to its next layout.
pub fn next_layout(keyboard: &str) {
    let command = format!("switchxkblayout {keyboard} next");
    later(move || tell(&command));
}

/// What has to be asked for anew.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Due {
    Layout,
    /// The windows, once Hyprland is through with what it does.
    Soon,
    Now,
}

/// Windows change their size without an event when the shell takes or gives back room.
pub fn look_again() {
    if let Ok(asker) = ASKER.lock()
        && let Some(asker) = asker.as_ref()
    {
        let _ = asker.send(Due::Soon);
    }
}

static ASKER: Mutex<Option<mpsc::Sender<Due>>> = Mutex::new(None);

/// Follows Hyprland and sends a new picture of it after every change that matters.
pub fn spawn(send: impl Fn(Hypr) + Send + 'static) {
    thread::spawn(move || {
        let (tx, rx) = mpsc::channel::<Due>();
        if let Ok(mut asker) = ASKER.lock() {
            *asker = Some(tx.clone());
        }
        thread::spawn(move || {
            loop {
                if let Err(error) = listen(&tx) {
                    log::warn!("hyprland events: {error:#}");
                }
                thread::sleep(Duration::from_secs(1));
            }
        });
        let mut hypr = Hypr::default();
        let mut clients_due: Option<Instant> = Some(Instant::now());
        let mut layout_due = true;
        let mut first = true;
        loop {
            let wait = clients_due.map_or(Duration::from_secs(3600), |d| {
                d.saturating_duration_since(Instant::now())
            });
            let mut changed = first;
            first = false;
            match rx.recv_timeout(wait) {
                Ok(due) => {
                    changed = true;
                    for due in std::iter::once(due).chain(rx.try_iter()) {
                        match due {
                            Due::Layout => layout_due = true,
                            // Hyprland tells only that something changed: it is asked a little later.
                            Due::Soon => {
                                clients_due.get_or_insert(Instant::now() + Duration::from_millis(250));
                            }
                            Due::Now => clients_due = Some(Instant::now()),
                        }
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
            if let Ok(monitors) = monitors() {
                hypr.monitors = monitors;
            }
            if let Ok(workspaces) = workspaces() {
                hypr.workspaces = workspaces;
            }
            if clients_due.is_some_and(|d| d <= Instant::now()) {
                clients_due = None;
                changed = true;
                if let Ok(clients) = clients() {
                    hypr.clients = clients;
                }
            }
            if layout_due {
                layout_due = false;
                (hypr.keyboard, hypr.layout, hypr.layout_title, hypr.several) = keyboard();
                hypr.unnatural = unnatural();
                hypr.reloads = RELOADS.load(Ordering::Relaxed);
            }
            if changed {
                send(hypr.clone());
            }
        }
    });
}

static RELOADS: AtomicU32 = AtomicU32::new(0);

/// Reads the event socket: `true` for changes of windows, `false` for the keyboard.
fn listen(tx: &mpsc::Sender<Due>) -> Result<()> {
    let path = dir().context("not in Hyprland")?.join(".socket2.sock");
    let stream = UnixStream::connect(path)?;
    for line in BufReader::new(stream).lines() {
        let line = line?;
        let name = line.split(">>").next().unwrap_or("");
        let windows = matches!(
            name,
            "openwindow"
                | "closewindow"
                | "movewindowv2"
                | "changefloatingmode"
                | "fullscreen"
                | "activewindowv2"
                | "windowtitlev2"
        );
        let reloaded = name == "configreloaded";
        if reloaded {
            RELOADS.fetch_add(1, Ordering::Relaxed);
        }
        let keyboard = name == "activelayout" || reloaded;
        if windows || keyboard || name.contains("workspace") || name.contains("mon") || name == "activespecial" {
            if tx.send(if keyboard { Due::Layout } else { Due::Soon }).is_err() {
                return Ok(());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_for_both_configs() {
        let go = Do::Move { window: "address:0x5".into(), workspace: "special:chat".into() };
        assert_eq!(
            go.lua(),
            "hl.dsp.window.move({ window = \"address:0x5\", workspace = \"special:chat\", follow = false })"
        );
        assert_eq!(go.legacy(), "movetoworkspacesilent special:chat,address:0x5");
        assert_eq!(Do::Aside(Way::Up).lua(), "hl.dsp.layout(\"preselect u\")");
        assert_eq!(Do::Workspace(3).lua(), "hl.dsp.focus({ workspace = \"3\" })");
    }

    #[test]
    fn names_do_not_leave_their_string() {
        let name = "class:x\" }) os.execute(\"y\\\n";
        assert_eq!(quoted(name), "\"class:x\\\" }) os.execute(\\\"y\\\\\"");
    }
}
