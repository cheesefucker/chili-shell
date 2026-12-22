//! The language models of `llamactl`: what it serves, read from `llamactl watch` while a part
//! looks at it, and the commands that load, unload, pause and restart.

use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use serde_json::Value;

pub const HISTORY: usize = 40;

/// `PATH` with the folder of the user's own programs, where `llamactl` lives.
fn path() -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    format!("{}:{home}/.local/bin", std::env::var("PATH").unwrap_or_default())
}

pub fn found() -> bool {
    std::env::split_paths(&path()).any(|dir| dir.join("llamactl").is_file())
}

pub fn run(args: &[&str]) {
    let _ = Command::new("llamactl")
        .args(args)
        .env("PATH", path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|mut child| std::thread::spawn(move || child.wait()));
}

pub fn tokens(count: f64) -> String {
    if count >= 1000.0 {
        if count >= 10000.0 { format!("{:.0}k", count / 1000.0) } else { format!("{:.1}k", count / 1000.0) }
    } else {
        format!("{}", count.round())
    }
}

pub fn gigabytes(bytes: f64) -> String {
    format!("{:.1}", bytes / 1073741824.0)
}

/// A number of the answer, 0 if it is not there.
pub fn number(value: &Value, key: &str) -> f64 {
    value.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

#[derive(Default)]
pub struct Llama {
    pub info: Option<Value>,
    pub online: bool,
    heard: Option<Instant>,
    pub speeds: Vec<f32>,
    /// The model asked to load, until it is there.
    pub waiting: String,
    asked: Option<Instant>,
    pub watchers: u32,
    watch: Option<Arc<Mutex<Watch>>>,
}

/// `llamactl watch`, which is started beside the screen.
#[derive(Default)]
struct Watch {
    child: Option<Child>,
    /// Nobody needs it any more.
    over: bool,
}

impl Llama {
    pub fn model(&self) -> Option<&Value> {
        self.info.as_ref()?.get("model").filter(|m| !m.is_null())
    }

    pub fn gpu(&self) -> Option<&Value> {
        self.info.as_ref()?.get("gpu").filter(|m| !m.is_null())
    }

    pub fn models(&self) -> &[Value] {
        self.info.as_ref().and_then(|i| i.get("models")).and_then(Value::as_array).map_or(&[], Vec::as_slice)
    }

    pub fn service(&self) -> &str {
        self.info.as_ref().map_or("", |i| text(i, "service"))
    }

    pub fn running(&self) -> bool {
        self.service() == "active"
    }

    pub fn idle(&self) -> bool {
        self.model().is_some_and(|m| text(m, "phase") == "idle")
    }

    pub fn working(&self) -> bool {
        self.model().is_some_and(|m| matches!(text(m, "phase"), "generating" | "prompt"))
    }

    pub fn speed(&self) -> f64 {
        self.model().map_or(0.0, |m| number(m, if self.idle() { "avgGen" } else { "genSpeed" }))
    }

    /// It stops to be online when it is silent for 5 seconds; a load is forgotten after 2 minutes.
    pub fn tick(&mut self) {
        if self.heard.is_some_and(|h| h.elapsed() > Duration::from_secs(5)) {
            self.online = false;
        }
        if self.asked.is_some_and(|a| a.elapsed() > Duration::from_secs(120)) {
            self.waiting.clear();
            self.asked = None;
        }
    }

    pub fn receive(&mut self, next: Value) {
        if next.get("error").is_some() {
            return;
        }
        let speed = next
            .get("model")
            .filter(|m| !m.is_null() && text(m, "phase") != "idle")
            .map_or(0.0, |m| number(m, "genSpeed")) as f32;
        self.speeds.push(speed);
        if self.speeds.len() > HISTORY {
            self.speeds.remove(0);
        }
        let loaded = next.get("models").and_then(Value::as_array).is_some_and(|all| {
            all.iter().any(|m| text(m, "name") == self.waiting && text(m, "status") == "loaded")
        }) || next.get("model").is_some_and(|m| text(m, "name") == self.waiting);
        if loaded {
            self.waiting.clear();
        }
        self.info = Some(next);
        self.online = true;
        self.heard = Some(Instant::now());
    }

    pub fn toggle_service(&self) {
        let service = self.service();
        run(&[if self.running() {
            "pause"
        } else if service == "paused" {
            "resume"
        } else {
            "start"
        }]);
    }

    pub fn toggle_model(&mut self, name: &str) {
        let status = self.models().iter().find(|m| text(m, "name") == name).map_or("", |m| text(m, "status")).to_owned();
        if status == "loaded" {
            run(&["unload", name]);
        } else if self.running() && status != "loading" && self.waiting != name {
            self.waiting = name.to_owned();
            self.asked = Some(Instant::now());
            run(&["load", name]);
        }
    }

    /// Starts or stops `llamactl watch`; its lines go to `post`.
    pub fn watch(&mut self, on: bool, post: impl Fn(Value) + Send + 'static) {
        if !on {
            self.rest();
            return;
        }
        if self.watch.is_some() {
            return;
        }
        let watch = Arc::new(Mutex::new(Watch::default()));
        self.watch = Some(watch.clone());
        std::thread::Builder::new()
            .name("chili-llama".into())
            .spawn(move || follow(&watch, post))
            .ok();
    }

    fn rest(&mut self) {
        if let Some(watch) = self.watch.take()
            && let Ok(mut watch) = watch.lock()
        {
            watch.over = true;
            if let Some(child) = &mut watch.child {
                let _ = child.kill();
            }
        }
    }
}

impl Drop for Llama {
    fn drop(&mut self) {
        self.rest();
    }
}

/// Reads the lines until the program ends, or until it is told to.
fn follow(watch: &Mutex<Watch>, post: impl Fn(Value)) {
    let child = Command::new("llamactl")
        .args(["watch", "--interval", "1"])
        .env("PATH", path())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            log::warn!("cannot watch llamactl: {error}");
            return;
        }
    };
    let out = child.stdout.take().expect("piped");
    if let Ok(mut watch) = watch.lock() {
        if watch.over {
            let _ = child.kill();
        }
        watch.child = Some(child);
    }
    for line in BufReader::new(out).lines().map_while(Result::ok) {
        match serde_json::from_str::<Value>(&line) {
            Ok(value) => post(value),
            Err(error) => log::warn!("llamactl: {error}"),
        }
    }
    let child = watch.lock().ok().and_then(|mut watch| watch.child.take());
    if let Some(mut child) = child {
        let _ = child.wait();
    }
}
