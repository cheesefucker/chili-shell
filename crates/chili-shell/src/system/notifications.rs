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

use chili_ipc::link::{Deed, Mark, Notice};

use super::{icons::Picture, mates::{Afar, picture}};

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
    /// It came to another computer, and is only seen here too.
    pub mate: Option<Mate>,
    /// It reminds of a plan. Every device does that itself, and knows it by this key.
    pub bell: String,
}

/// The computer that a notification came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mate {
    pub id: String,
    pub name: String,
    /// Which one it is there.
    pub mark: Mark,
}

/// The first number for those of the shell itself: programs never get so far, and those of other
/// computers begin later.
const OWN: u32 = 1 << 30;
/// An action of the shell itself that opens a link, with the link after it.
pub const OPEN: &str = "open:";
/// And one that tells that a plan was done, with its id after it.
pub const DONE: &str = "done:";

/// The key of the action that takes a written answer.
pub const REPLY: &str = "inline-reply";

impl Note {
    /// One of the shell itself, that stays for so many seconds.
    pub fn own(app: &str, icon: &str, summary: String, body: String, actions: Vec<(String, String)>, stays: i32) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(OWN);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            app: app.into(),
            icon: icon.into(),
            summary,
            body,
            actions,
            urgency: Urgency::Normal,
            timeout: stays * 1000,
            desktop: String::new(),
            pid: None,
            transient: false,
            resident: false,
            image: None,
            image_path: String::new(),
            arrived: SystemTime::now(),
            replaced: false,
            reply: None,
            mate: None, bell: String::new(),
        }
    }

    /// It is of the shell itself, and no program waits for an answer.
    fn is_own(&self) -> bool {
        self.mate.is_none() && self.id >= OWN
    }

    /// How the other computers know it.
    pub fn mark(&self) -> Mark {
        let came = self.arrived.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        Mark { id: self.id, came }
    }

    /// Programs that run on both computers tell the same on both.
    fn twin(&self, other: &Self) -> bool {
        let apart = self.arrived.duration_since(other.arrived).unwrap_or_else(|e| e.duration());
        apart < TWINS && (&self.app, &self.summary, &self.body) == (&other.app, &other.summary, &other.body)
    }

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
            mate: None, bell: String::new(),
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

/// The window of an application, by the name of its entry. Hyprland compares the whole class, and
/// some have more around the name, as org.telegram.desktop, where the end is not that of a file.
fn window_of(entry: &str) -> String {
    let name = entry.strip_suffix(".desktop").unwrap_or(entry);
    let name: String = name.chars().map(|c| if c.is_alphanumeric() || "-_ ".contains(c) { c } else { '.' }).collect();
    format!("class:(?i)(.*[.])?{name}([.]desktop)?")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_class_of_a_window_is_looked_for_whole() {
        assert_eq!(window_of("org.telegram.desktop"), "class:(?i)(.*[.])?org.telegram([.]desktop)?");
        assert_eq!(window_of("a\"b(c"), "class:(?i)(.*[.])?a.b.c([.]desktop)?");
    }

    #[test]
    fn strips_markup() {
        assert_eq!(plain("<b>Hi</b> &amp; <a href=\"x\">bye</a>"), "Hi & bye");
    }

    struct Seen {
        notes: Notes,
        replies: mpsc::UnboundedReceiver<Reply>,
        afar: std::sync::mpsc::Receiver<Afar>,
    }

    fn seen() -> Seen {
        let (reply, replies) = mpsc::unbounded_channel();
        let (tell, afar) = std::sync::mpsc::channel();
        Seen { notes: Notes::new(reply, tell), replies, afar }
    }

    fn own(id: u32, title: &str) -> Told {
        let actions = vec![("yes".to_owned(), "Yes".to_owned())];
        Told::Note(Box::new(Note {
            id, app: "mail".into(), icon: String::new(), summary: title.into(), body: String::new(), actions, urgency: Urgency::Normal, timeout: -1,
            desktop: String::new(), pid: None, transient: false, resident: false, image: None, image_path: String::new(), arrived: SystemTime::now(),
            replaced: false, reply: None, mate: None, bell: String::new(),
        }))
    }

    fn there(id: u32, came: u64, title: &str) -> Notice {
        Notice { mark: Mark { id, came }, app: "mail".into(), title: title.into(), ..Notice::default() }
    }

    #[test]
    fn one_of_another_computer_is_closed_there_and_nobody_here_hears_of_it() {
        let mut seen = seen();
        seen.notes.mate("m".into(), "x380".into(), there(1, 7, "Hello"));
        let id = seen.notes.list[0].id;
        assert!(id > MATES && seen.notes.popups == [id]);
        seen.notes.dismiss(id);
        assert!(seen.notes.list.is_empty());
        assert!(matches!(seen.afar.try_recv(), Ok(Afar::Deed(to, Mark { id: 1, came: 7 }, Deed::Close)) if to == "m"));
        assert!(seen.replies.try_recv().is_err());
    }

    #[test]
    fn what_is_gone_there_is_gone_here_and_the_own_ones_stay() {
        let mut seen = seen();
        seen.notes.told(own(1, "Own"));
        seen.notes.mate("m".into(), "x380".into(), there(1, 7, "One"));
        seen.notes.mate("m".into(), "x380".into(), there(2, 8, "Two"));
        seen.notes.mate("k".into(), "other".into(), there(2, 8, "Three"));
        seen.notes.living("m", &[Mark { id: 2, came: 8 }]);
        let titles: Vec<&str> = seen.notes.list.iter().map(|n| n.summary.as_str()).collect();
        assert_eq!(titles, ["Three", "Two", "Own"]);
        assert!(matches!(seen.afar.try_recv(), Ok(Afar::Note(_))));
        assert!(seen.afar.try_recv().is_err());
    }

    #[test]
    fn only_what_it_offers_is_done_from_there() {
        let mut seen = seen();
        seen.notes.told(own(1, "Own"));
        let mark = seen.notes.list[0].mark();
        seen.notes.done(Mark { came: mark.came + 1, ..mark }, Deed::Close);
        seen.notes.done(mark, Deed::Act { key: "no".into() });
        seen.notes.done(mark, Deed::Reply { text: "no".into() });
        assert!(seen.replies.try_recv().is_err() && seen.notes.list.len() == 1);
        seen.notes.done(mark, Deed::Act { key: "yes".into() });
        assert!(matches!(seen.replies.try_recv(), Ok(Reply::Action(1, key)) if key == "yes"));
        assert!(seen.notes.list.is_empty());
    }

    #[test]
    fn the_same_on_both_is_seen_once() {
        let mut seen = seen();
        seen.notes.told(own(1, "Same"));
        seen.notes.mate("m".into(), "x380".into(), there(1, 7, "Same"));
        assert_eq!(seen.notes.list.len(), 1);
        seen.notes.mate("m".into(), "x380".into(), there(2, 8, "Later"));
        seen.notes.told(own(2, "Later"));
        assert!(seen.notes.list.iter().all(|n| n.mate.is_none()) && seen.notes.list.len() == 2);
    }
}

/// The notifications the shell keeps, the newest first, and those that pop up.
pub struct Notes {
    pub list: Vec<Note>,
    pub popups: Vec<u32>,
    pub silent: bool,
    reply: mpsc::UnboundedSender<Reply>,
    /// To the other computers.
    afar: std::sync::mpsc::Sender<Afar>,
    /// The number of the next one from there. Those of this computer never get so far.
    next: u32,
    /// The reminders that were closed by hand, and the plans that were done with them.
    pub closed: Vec<String>,
    pub done: Vec<String>,
}

/// The same words on two computers within this time are one notification.
const TWINS: std::time::Duration = std::time::Duration::from_secs(30);
/// The first number for those of other computers.
const MATES: u32 = 1 << 31;
/// The longest words that are taken from another computer, and the most buttons.
const WORDS: usize = 4000;
const BUTTONS: usize = 8;

impl Notes {
    pub fn new(reply: mpsc::UnboundedSender<Reply>, afar: std::sync::mpsc::Sender<Afar>) -> Self {
        Self {
            list: Vec::new(),
            popups: Vec::new(),
            silent: false,
            reply,
            afar,
            next: MATES,
            closed: Vec::new(),
            done: Vec::new(),
        }
    }

    pub fn get(&self, id: u32) -> Option<&Note> {
        self.list.iter().find(|n| n.id == id)
    }

    pub fn told(&mut self, told: Told) {
        match told {
            Told::Note(note) => {
                // The other computer was faster with the same.
                let twins: Vec<u32> = self.list.iter().filter(|n| n.mate.is_some() && n.twin(&note)).map(|n| n.id).collect();
                for id in twins {
                    self.remove(id, 3);
                }
                // What the shell says is about its own computer.
                if note.app != "chili-shell" && note.bell.is_empty() {
                    let _ = self.afar.send(Afar::Note(note.clone()));
                }
                self.put(*note);
            }
            Told::Close(id) => {
                if self.get(id).is_some_and(|n| n.mate.is_none()) {
                    self.remove(id, 3);
                }
            }
        }
    }

    fn put(&mut self, note: Note) {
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

    /// Another computer has one.
    pub fn mate(&mut self, machine: String, name: String, notice: Notice) {
        let old = self.list.iter().find(|n| n.mate.as_ref().is_some_and(|m| m.id == machine && m.mark.id == notice.mark.id)).map(|n| n.id);
        let id = old.unwrap_or_else(|| {
            self.next = self.next.checked_add(1).unwrap_or(MATES);
            self.next
        });
        let short = |text: String| if text.chars().count() > WORDS { text.chars().take(WORDS).collect() } else { text };
        let note = Note {
            id,
            app: short(notice.app),
            // A name or a path would be of something there.
            icon: String::new(),
            summary: short(notice.title),
            body: short(notice.body),
            actions: notice.actions.into_iter().take(BUTTONS).collect(),
            urgency: if notice.urgent { Urgency::Critical } else { Urgency::Normal },
            timeout: notice.timeout,
            desktop: String::new(),
            pid: None,
            transient: notice.transient,
            resident: notice.resident,
            image: notice.picture.as_deref().and_then(picture).map(Arc::new),
            image_path: String::new(),
            arrived: SystemTime::now(),
            replaced: notice.again,
            reply: notice.reply,
            mate: Some(Mate { id: machine, name, mark: notice.mark }),
            bell: String::new(),
        };
        if !self.list.iter().any(|n| n.mate.is_none() && n.twin(&note)) {
            self.put(note);
        }
    }

    /// Only these are left on that computer.
    pub fn living(&mut self, machine: &str, living: &[Mark]) {
        self.forget(|mate| mate.id == machine && !living.contains(&mate.mark));
    }

    /// Those of some computers are not seen here any more. They stay there.
    pub fn forget(&mut self, which: impl Fn(&Mate) -> bool) {
        for id in self.list.iter().filter(|n| n.mate.as_ref().is_some_and(&which)).map(|n| n.id).collect::<Vec<_>>() {
            self.remove(id, 3);
        }
    }

    /// Something was done on another computer with one of this.
    pub fn done(&mut self, mark: Mark, done: Deed) {
        // The number may be of a newer one by now.
        let Some(note) = self.list.iter().find(|n| n.mate.is_none() && n.mark() == mark) else {
            return;
        };
        let known = |key: &str| note.actions.iter().any(|(k, _)| k == key);
        match done {
            Deed::Close => self.dismiss(mark.id),
            Deed::Open => self.activate(mark.id),
            Deed::Act { key } if known(&key) => self.invoke(mark.id, &key),
            Deed::Reply { text } if note.reply.is_some() => self.reply(mark.id, &text),
            Deed::Act { .. } | Deed::Reply { .. } => {}
        }
    }

    /// Tells a computer, or all, which ones are still here.
    pub fn tell_living(&self, to: Option<String>) {
        let _ = self.afar.send(Afar::Living(to, self.list.iter().filter(|n| n.mate.is_none()).map(Note::mark).collect()));
    }

    /// Does it where the notification came to, if that is another computer.
    fn away(&mut self, id: u32, done: Deed) -> bool {
        let Some(note) = self.get(id) else {
            return false;
        };
        let Some(mate) = note.mate.clone() else {
            return false;
        };
        let stays = note.resident && !matches!(done, Deed::Close);
        let _ = self.afar.send(Afar::Deed(mate.id, mate.mark, done));
        if !stays {
            self.remove(id, 3);
        }
        true
    }

    fn remove(&mut self, id: u32, reason: u32) {
        let own = self.get(id).is_some_and(|n| n.mate.is_none());
        self.list.retain(|n| n.id != id);
        self.popups.retain(|&p| p != id);
        if own {
            let _ = self.reply.send(Reply::Closed(id, reason));
            self.tell_living(None);
        }
    }

    /// These reminders were closed on another device.
    pub fn seen(&mut self, keys: &[String]) {
        for id in self.list.iter().filter(|n| keys.contains(&n.bell)).map(|n| n.id).collect::<Vec<_>>() {
            self.remove(id, 3);
        }
    }

    /// The hand took it away.
    pub fn dismiss(&mut self, id: u32) {
        if !self.away(id, Deed::Close) {
            self.closed.extend(self.get(id).map(|n| n.bell.clone()).filter(|b| !b.is_empty()));
            self.remove(id, 2);
        }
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
        if self.away(id, Deed::Act { key: key.to_owned() }) {
            return;
        }
        if self.get(id).is_some_and(Note::is_own) {
            if let Some(link) = key.strip_prefix(OPEN) {
                super::apps::start(&["xdg-open".into(), link.into()], None);
            }
            if let Some(plan) = key.strip_prefix(DONE) {
                self.done.push(plan.to_owned());
            }
            self.dismiss(id);
            return;
        }
        let _ = self.reply.send(Reply::Action(id, key.to_owned()));
        if !self.get(id).is_some_and(|n| n.resident) {
            self.dismiss(id);
        }
    }

    /// Sends a written answer, and it goes.
    pub fn reply(&mut self, id: u32, text: &str) {
        if self.away(id, Deed::Reply { text: text.to_owned() }) {
            return;
        }
        let _ = self.reply.send(Reply::Replied(id, text.to_owned()));
        if !self.get(id).is_some_and(|n| n.resident) {
            self.dismiss(id);
        }
    }

    /// A click on it: its default action, and the window of its application comes forward.
    pub fn activate(&mut self, id: u32) {
        if self.away(id, Deed::Open) {
            return;
        }
        let Some(note) = self.get(id).cloned() else {
            return;
        };
        if note.is_own() {
            self.dismiss(id);
            return;
        }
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
                super::hyprland::run(super::hyprland::Do::Focus(window_of(class)));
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
