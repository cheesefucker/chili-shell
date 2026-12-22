use std::{
    env,
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::mpsc,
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
    pub address: String,
    pub workspace: i64,
    pub workspace_name: String,
    pub at: [i32; 2],
    pub size: [i32; 2],
    pub class: String,
    pub title: String,
    pub focus: i64,
    pub floating: bool,
    pub fullscreen: bool,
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

/// Runs a dispatcher without waiting for its answer.
pub fn dispatch(command: impl Into<String>) {
    let command = command.into();
    thread::spawn(move || {
        if let Err(error) = request(&format!("dispatch {command}")) {
            log::warn!("hyprland: {error:#}");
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
                workspace: int(&c["workspace"], "id"),
                workspace_name: text(&c["workspace"], "name"),
                at: pair("at"),
                size: pair("size"),
                class: text(c, "class"),
                title: text(c, "title"),
                focus: int(c, "focusHistoryID"),
                floating: c["floating"].as_bool().unwrap_or(false),
                fullscreen: int(c, "fullscreen") > 0,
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
    dispatch_raw(format!("switchxkblayout {keyboard} next"));
}

fn dispatch_raw(command: String) {
    thread::spawn(move || {
        if let Err(error) = request(&command) {
            log::warn!("hyprland: {error:#}");
        }
    });
}

/// Follows Hyprland and sends a new picture of it after every change that matters.
pub fn spawn(send: impl Fn(Hypr) + Send + 'static) {
    thread::spawn(move || {
        let (tx, rx) = mpsc::channel::<bool>();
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
                Ok(windows) => {
                    changed = true;
                    if windows {
                        // Hyprland tells only that something changed: it is asked a little later.
                        clients_due.get_or_insert(Instant::now() + Duration::from_millis(250));
                    } else {
                        layout_due = true;
                    }
                    while let Ok(windows) = rx.try_recv() {
                        if windows {
                            clients_due
                                .get_or_insert(Instant::now() + Duration::from_millis(250));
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
            }
            if changed {
                send(hypr.clone());
            }
        }
    });
}

/// Reads the event socket: `true` for changes of windows, `false` for the keyboard.
fn listen(tx: &mpsc::Sender<bool>) -> Result<()> {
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
        let keyboard = name == "activelayout";
        if windows || keyboard || name.contains("workspace") || name.contains("mon") || name == "activespecial" {
            if tx.send(!keyboard).is_err() {
                return Ok(());
            }
        }
    }
    Ok(())
}
