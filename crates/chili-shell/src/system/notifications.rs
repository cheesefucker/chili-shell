//! The notification server of the desktop: `org.freedesktop.Notifications` on the session bus.

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::SystemTime,
};

use tokio::sync::mpsc;
use zbus::{
    Connection,
    fdo::RequestNameFlags,
    OwnedVariant as OwnedValue, Variant as Value,
};

use super::icons::Picture;

const PATH: &str = "/org/freedesktop/Notifications";
const NAME: &str = "org.freedesktop.Notifications";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Urgency {
    Low,
    Normal,
    Critical,
}

/// One notification as an application sent it.
#[derive(Clone)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub icon: String,
    pub summary: String,
    /// The body without its markup.
    pub body: String,
    /// Keys and labels.
    pub actions: Vec<(String, String)>,
    pub urgency: Urgency,
    /// Seconds; 0 stays, below 0 is the default.
    pub timeout: i32,
    pub desktop: String,
    pub pid: Option<i64>,
    pub transient: bool,
    pub resident: bool,
    /// A picture sent with it.
    pub image: Option<Arc<Picture>>,
    /// A file of a picture.
    pub image_path: String,
    pub arrived: SystemTime,
    /// It replaced an older one with the same number.
    pub replaced: bool,
    /// It takes a written answer, with this hint in the empty field.
    pub reply: Option<String>,
}

/// The key of the action that takes a written answer.
pub const REPLY: &str = "inline-reply";

impl Note {
    /// The actions that are buttons.
    pub fn buttons(&self) -> impl Iterator<Item = &(String, String)> {
        self.actions
            .iter()
            .filter(|(key, label)| key != "default" && key != REPLY && !label.is_empty())
    }
}

/// What the shell tells the applications.
#[derive(Debug, Clone)]
pub enum Reply {
    /// Reasons: 1 expired, 2 dismissed, 3 closed by a call.
    Closed(u32, u32),
    Action(u32, String),
    /// A written answer.
    Replied(u32, String),
}

/// What the server tells the shell.
pub enum Told {
    Note(Box<Note>),
    Close(u32),
}

struct Server {
    next: Arc<AtomicU32>,
    tell: Arc<dyn Fn(Told) + Send + Sync>,
}

/// Plain text out of the little HTML a body may have.
pub fn plain(body: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in body.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

fn image_data(value: &OwnedValue) -> Option<Picture> {
    let value = value.try_clone().ok()?;
    let (width, height, stride, alpha, _bits, channels, data): (i32, i32, i32, bool, i32, i32, Vec<u8>) =
        value.try_into().ok()?;
    if width <= 0 || height <= 0 || channels < 3 {
        return None;
    }
    let (w, h, stride, channels) = (width as usize, height as usize, stride as usize, channels as usize);
    let mut pixels = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let at = y * stride + x * channels;
            let px = data.get(at..at + channels)?;
            let a = if alpha && channels > 3 { px[3] as u32 } else { 255 };
            let premul = |c: u8| ((c as u32 * a + 127) / 255) as u8;
            pixels.extend_from_slice(&[premul(px[2]), premul(px[1]), premul(px[0]), a as u8]);
        }
    }
    Some(Picture {
        width: width as u32,
        height: height as u32,
        pixels,
    })
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Server {
    fn get_capabilities(&self) -> Vec<&'static str> {
        vec!["actions", "body", "body-markup", "body-hyperlinks", "icon-static", "persistence", "inline-reply"]
    }

    #[zbus(out_args("name", "vendor", "version", "spec_version"))]
    fn get_server_information(&self) -> (&'static str, &'static str, &'static str, &'static str) {
        ("chili-shell", "chili", env!("CARGO_PKG_VERSION"), "1.2")
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        let id = if replaces_id != 0 {
            replaces_id
        } else {
            self.next.fetch_add(1, Ordering::Relaxed)
        };
        let hint_str = |key: &str| {
            hints
                .get(key)
                .and_then(|v| String::try_from(v.try_clone().ok()?).ok())
                .unwrap_or_default()
        };
        let hint_bool = |key: &str| {
            hints
                .get(key)
                .and_then(|v| bool::try_from(v.try_clone().ok()?).ok())
                .unwrap_or(false)
        };
        let urgency = match hints.get("urgency").and_then(|v| u8::try_from(v.try_clone().ok()?).ok()) {
            Some(0) => Urgency::Low,
            Some(2) => Urgency::Critical,
            _ => Urgency::Normal,
        };
        let image = ["image-data", "image_data", "icon_data"]
            .iter()
            .find_map(|key| hints.get(*key).and_then(image_data))
            .map(Arc::new);
        let pid = hints.get("sender-pid").and_then(|v| {
            let v = v.try_clone().ok()?;
            i64::try_from(v.try_clone().ok()?)
                .ok()
                .or_else(|| u32::try_from(v.try_clone().ok()?).ok().map(i64::from))
                .or_else(|| i32::try_from(v).ok().map(i64::from))
        });
        let mut image_path = hint_str("image-path");
        if image_path.is_empty() {
            image_path = hint_str("image_path");
        }
        let reply = actions.chunks_exact(2).any(|pair| pair[0] == REPLY).then(|| {
            let hint = hint_str("x-kde-reply-placeholder-text");
            if hint.is_empty() { "Reply".to_owned() } else { hint }
        });
        let note = Note {
            reply,
            id,
            app: app_name,
            icon: app_icon,
            summary,
            body: plain(&body),
            actions: actions
                .chunks_exact(2)
                .map(|pair| (pair[0].clone(), pair[1].clone()))
                .collect(),
            urgency,
            timeout: expire_timeout,
            desktop: hint_str("desktop-entry"),
            pid,
            transient: hint_bool("transient"),
            resident: hint_bool("resident"),
            image,
            image_path: image_path.trim_start_matches("file://").to_owned(),
            arrived: SystemTime::now(),
            replaced: replaces_id != 0,
        };
        (self.tell)(Told::Note(Box::new(note)));
        id
    }

    fn close_notification(&self, id: u32) {
        (self.tell)(Told::Close(id));
    }
}

/// Serves the notifications; replies go back to the applications through the sender it returns.
pub fn spawn(
    runtime: &tokio::runtime::Handle,
    tell: impl Fn(Told) + Send + Sync + 'static,
) -> mpsc::UnboundedSender<Reply> {
    let (send, replies) = mpsc::unbounded_channel::<Reply>();
    let tell: Arc<dyn Fn(Told) + Send + Sync> = Arc::new(tell);
    let replies = Arc::new(tokio::sync::Mutex::new(replies));
    chili_services::keep::task(runtime, "notifications", move || {
        let tell = tell.clone();
        let replies = replies.clone();
        async move {
            let mut replies = replies.lock_owned().await;
            let name = std::env::var("CHILI_NOTIFICATIONS_NAME").unwrap_or_else(|_| NAME.into());
            let result: zbus::Result<Connection> = async {
                let conn = zbus::connection::Builder::session()
                    .serve_at(
                        PATH,
                        Server {
                            next: Arc::new(AtomicU32::new(1)),
                            tell,
                        },
                    )
                    .build()
                    .await?;
                // Another server keeps the name: this one never takes it away.
                let reply = conn
                    .request_name_with_flags(name.as_str(), RequestNameFlags::DO_NOT_QUEUE)
                    .await?;
                log::info!("notifications as {name}: {reply:?}");
                Ok(conn)
            }
            .await;
            let conn = match result {
                Ok(conn) => conn,
                Err(error) => {
                    log::warn!("no notifications: {error}");
                    return;
                }
            };
            while let Some(reply) = replies.recv().await {
                let sent = match &reply {
                    Reply::Closed(id, reason) => {
                        conn.emit_signal(None::<&str>, PATH, NAME, "NotificationClosed", &(*id, *reason))
                            .await
                    }
                    Reply::Action(id, key) => {
                        conn.emit_signal(None::<&str>, PATH, NAME, "ActionInvoked", &(*id, key.as_str()))
                            .await
                    }
                    Reply::Replied(id, text) => {
                        conn.emit_signal(None::<&str>, PATH, NAME, "NotificationReplied", &(*id, text.as_str()))
                            .await
                    }
                };
                if let Err(error) = sent {
                    // What was written stays out of the log.
                    let what = match &reply {
                        Reply::Closed(..) => "a close",
                        Reply::Action(..) => "an action",
                        Reply::Replied(..) => "a reply",
                    };
                    log::warn!("cannot tell {what}: {error}");
                }
            }
            let _ = Value::from(0u8);
        }
    });
    send
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_markup() {
        assert_eq!(plain("<b>Hi</b> &amp; <a href=\"x\">bye</a>"), "Hi & bye");
    }
}

/// The notifications the shell keeps, the newest first, and those that pop up.
pub struct Notes {
    pub list: Vec<Note>,
    pub popups: Vec<u32>,
    pub silent: bool,
    reply: mpsc::UnboundedSender<Reply>,
}

impl Notes {
    pub fn new(reply: mpsc::UnboundedSender<Reply>) -> Self {
        Self {
            list: Vec::new(),
            popups: Vec::new(),
            silent: false,
            reply,
        }
    }

    pub fn get(&self, id: u32) -> Option<&Note> {
        self.list.iter().find(|n| n.id == id)
    }

    pub fn told(&mut self, told: Told) {
        match told {
            Told::Note(note) => {
                let note = *note;
                let id = note.id;
                let urgent = note.urgency == Urgency::Critical;
                let replaced = note.replaced && self.list.iter().any(|n| n.id == id);
                self.list.retain(|n| n.id != id);
                self.list.insert(0, note);
                if !replaced && (urgent || !self.silent) {
                    self.popups.retain(|&p| p != id);
                    self.popups.insert(0, id);
                    self.popups.truncate(4);
                }
            }
            Told::Close(id) => self.remove(id, 3),
        }
    }

    fn remove(&mut self, id: u32, reason: u32) {
        let had = self.list.iter().any(|n| n.id == id);
        self.list.retain(|n| n.id != id);
        self.popups.retain(|&p| p != id);
        if had {
            let _ = self.reply.send(Reply::Closed(id, reason));
        }
    }

    /// The hand took it away.
    pub fn dismiss(&mut self, id: u32) {
        self.remove(id, 2);
    }

    pub fn dismiss_all(&mut self) {
        for id in self.list.iter().map(|n| n.id).collect::<Vec<_>>() {
            self.dismiss(id);
        }
    }

    /// Its time on the screen is over; a passing one is gone then.
    pub fn hide(&mut self, id: u32) {
        self.popups.retain(|&p| p != id);
        if self.get(id).is_some_and(|n| n.transient) {
            self.remove(id, 1);
        }
    }

    pub fn invoke(&mut self, id: u32, key: &str) {
        let _ = self.reply.send(Reply::Action(id, key.to_owned()));
        if !self.get(id).is_some_and(|n| n.resident) {
            self.dismiss(id);
        }
    }

    /// Sends a written answer, and it goes.
    pub fn reply(&mut self, id: u32, text: &str) {
        let _ = self.reply.send(Reply::Replied(id, text.to_owned()));
        if !self.get(id).is_some_and(|n| n.resident) {
            self.dismiss(id);
        }
    }

    /// A click on it: its default action, and the window of its application comes forward.
    pub fn activate(&mut self, id: u32) {
        let Some(note) = self.get(id).cloned() else {
            return;
        };
        let default = note.actions.iter().any(|(key, _)| key == "default");
        if default {
            let _ = self.reply.send(Reply::Action(id, "default".into()));
        }
        if !default || !note.resident {
            self.dismiss(id);
        }
        if let Some(pid) = note.pid {
            super::hyprland::run(super::hyprland::Do::Focus(format!("pid:{pid}")));
        } else {
            let class = if note.desktop.is_empty() { &note.app } else { &note.desktop };
            if !class.is_empty() {
                super::hyprland::run(super::hyprland::Do::Focus(format!("class:(?i){}", class.trim_end_matches(".desktop"))));
            }
        }
    }

    /// Seconds it stays on the screen; 0 for until it is closed.
    pub fn lifetime(note: &Note, default: u32) -> f32 {
        if note.urgency == Urgency::Critical {
            return 0.0;
        }
        match note.timeout {
            t if t > 0 => t as f32 / 1000.0,
            0 => 0.0,
            _ => default as f32,
        }
    }
}
