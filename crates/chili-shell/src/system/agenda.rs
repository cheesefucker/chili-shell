//! The calendars of the user: links to iCalendar files, or such files here. They are read again
//! from time to time, and what is near is told in time.

use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, RecvTimeoutError, Sender},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use jiff::{Timestamp, ToSpan, civil::Date};
use serde::{Deserialize, Serialize};

pub use super::ics::Event;
use super::{
    ics,
    plans::{Bell, Plans, day_of},
    time,
};
use crate::ui::theme::{read_state, state_dir, write_state};

/// The links are secrets, so they are not in the config, which some people publish.
const FILE: &str = "calendars.json";
/// Files are looked at so often, and links are read so often.
const LOOK: Duration = Duration::from_secs(60);
const READ: Duration = Duration::from_secs(15 * 60);
/// What was not read is tried again sooner.
const AGAIN: Duration = Duration::from_secs(2 * 60);
const DAY: i64 = 86400;
/// How far it is seen, back and ahead.
const SPAN: [i64; 2] = [400 * DAY, 400 * DAY];
/// No calendar is larger, in bytes.
const LARGEST: &str = "50000000";
/// One that began so long ago is still told, in seconds.
const LATE: i64 = 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    calendars: Vec<String>,
    /// Minutes before; nothing for never.
    remind: Option<i64>,
}

impl Default for Saved {
    fn default() -> Self {
        Self { calendars: Vec::new(), remind: Some(10) }
    }
}

/// What the reader has found.
pub struct Found {
    pub events: Vec<Event>,
    /// Of which calendar, and what is wrong.
    pub troubles: Vec<(String, String)>,
}

#[derive(Default)]
pub struct Agenda {
    saved: Saved,
    /// All of them: what was read, and the plans of the user.
    pub events: Vec<Event>,
    /// Only what was read.
    read: Vec<Event>,
    /// One that the calendar has to open, and its day.
    pub wanted: Option<(String, jiff::civil::Date)>,
    pub plans: Plans,
    /// The turn of the plans and the day that the events are of.
    merged: Option<(u64, Date)>,
    pub troubles: Vec<(String, String)>,
    /// The first answer has come.
    pub ready: bool,
    told: HashSet<(String, i64)>,
    reader: Option<Sender<Vec<String>>>,
}

/// A name of a calendar that does not tell its secret.
fn short(address: &str) -> String {
    match address.split_once("://") {
        Some((_, rest)) => rest.split('/').next().unwrap_or(rest).to_owned(),
        None => Path::new(address).file_name().map_or_else(|| address.to_owned(), |n| n.to_string_lossy().into_owned()),
    }
}

impl Agenda {
    pub fn load(tell: impl Fn(Found) + Send + 'static) -> Self {
        let saved: Saved = read_state(FILE).unwrap_or_default();
        let reader = spawn(tell);
        let _ = reader.send(saved.calendars.clone());
        let mut agenda = Self { saved, reader: Some(reader), plans: Plans::load(), ..Self::default() };
        agenda.follow();
        agenda
    }

    fn save(&self) {
        write_state(FILE, &self.saved);
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(state_dir().join(FILE), fs::Permissions::from_mode(0o600));
    }

    pub fn calendars(&self) -> &[String] {
        &self.saved.calendars
    }

    pub fn set_calendars(&mut self, calendars: Vec<String>) {
        self.saved.calendars = calendars;
        self.save();
        if let Some(reader) = &self.reader {
            let _ = reader.send(self.saved.calendars.clone());
        }
    }

    pub fn remind(&self) -> Option<i64> {
        self.saved.remind
    }

    pub fn set_remind(&mut self, minutes: Option<i64>) {
        self.saved.remind = minutes;
        self.save();
    }

    pub fn found(&mut self, found: Found) {
        self.read = found.events;
        self.merged = None;
        self.follow();
        self.troubles = found.troubles;
        self.ready = true;
    }

    /// Puts the plans among the events, if something has changed or it is another day.
    pub fn follow(&mut self) -> bool {
        let today = day_of(Timestamp::now().as_second());
        let now = Some((self.plans.turn, today));
        if self.merged == now {
            return false;
        }
        self.merged = now;
        self.events.clone_from(&self.read);
        let far = |days: i64| today.saturating_add(days.days());
        self.events.extend(self.plans.events(far(-SPAN[0] / DAY), far(SPAN[1] / DAY), today));
        self.events.sort_by(|a, b| (a.start, !a.whole, &a.title).cmp(&(b.start, !b.whole, &b.title)));
        true
    }

    /// Changes the plans, and is seen at once.
    pub fn plan(&mut self, change: impl FnOnce(&mut Plans)) {
        change(&mut self.plans);
        self.follow();
    }

    /// What touches a day, by its first second and that of the next one.
    pub fn between(&self, from: i64, to: i64) -> impl Iterator<Item = &Event> {
        self.events.iter().filter(move |e| e.start < to && (e.end > from || e.start >= from))
    }

    /// What is on now or still to come.
    pub fn ahead(&self, now: i64) -> impl Iterator<Item = &Event> {
        self.events.iter().filter(move |e| e.end > now || e.start >= now)
    }

    /// Those that wait to be told, with the moment for it.
    fn waiting(&self, now: i64) -> impl Iterator<Item = (i64, &Event)> {
        let before = self.saved.remind.map(|m| m * 60);
        before.into_iter().flat_map(move |before| {
            self.events
                .iter()
                .filter(move |e| e.plan.is_none() && !e.whole && e.start + LATE > now && !self.told.contains(&(e.title.clone(), e.start)))
                .map(move |e| (e.start - before, e))
        })
    }

    /// Looks again within a minute: the clock of the timer stands while the computer sleeps.
    pub fn deadline(&self) -> Option<Instant> {
        let now = Timestamp::now().as_second();
        let next = self.waiting(now).map(|(at, _)| at).chain(self.plans.next(now)).min()?;
        Some(Instant::now() + Duration::from_secs((next - now).clamp(0, 60) as u64))
    }

    /// The plans it is time to remind of.
    pub fn bells(&mut self, now: i64) -> Vec<Bell> {
        self.plans.due(now)
    }

    /// Those it is time to tell. Each is told once.
    pub fn due(&mut self, now: i64) -> Vec<Event> {
        let due: Vec<Event> = self.waiting(now).filter(|(at, _)| *at <= now).map(|(_, e)| e.clone()).collect();
        let mut once = Vec::new();
        for event in due {
            if self.told.insert((event.title.clone(), event.start)) {
                once.push(event);
            }
        }
        self.told.retain(|(_, start)| start + DAY > now);
        once
    }
}

/// `14:00 - 15:30`, or `All day`.
pub fn hours(event: &Event) -> String {
    if event.whole {
        return "All day".into();
    }
    let clock = |at: i64| {
        let at = time::at(at);
        format!("{}:{}", at.hours(), at.minutes())
    };
    if event.end > event.start { format!("{} - {}", clock(event.start), clock(event.end)) } else { clock(event.start) }
}

/// `Tomorrow, 15:00`, as a reminder says it.
pub fn when(event: &Event, now: i64) -> String {
    let (day, today) = (day_of(event.start), day_of(now));
    let away = day.duration_since(today).as_hours() / 24;
    let name = match away {
        0 => "Today".to_owned(),
        1 => "Tomorrow".to_owned(),
        2..=6 => time::WEEKDAYS[day.weekday().to_monday_zero_offset() as usize].to_owned(),
        _ => format!("{} {}", day.day(), time::MONTHS[day.month() as usize - 1]),
    };
    if event.whole { name } else { format!("{name}, {}", hours(event)) }
}

struct Source {
    address: String,
    /// The last text that was good.
    text: Option<String>,
    trouble: Option<String>,
    next: Instant,
}

fn is_link(address: &str) -> bool {
    address.contains("://")
}

/// The link goes to `curl` past its arguments, where every user of the computer could see it.
fn fetch(address: &str) -> Result<String> {
    let link = match address.split_once("://") {
        Some(("webcal" | "webcals" | "https", rest)) => format!("https://{rest}"),
        _ => bail!("only links with https are read"),
    };
    ensure!(!link.contains(['"', '\\', '\n', '\r']), "the link has signs that cannot be in one");
    let mut child = Command::new("curl")
        .args(["-sSfL", "--compressed", "--proto", "=https", "--connect-timeout", "15", "--max-time", "60", "--max-filesize", LARGEST, "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("curl is not installed")?;
    if let Some(mut input) = child.stdin.take() {
        writeln!(input, "url = \"{link}\"")?;
    }
    let done = child.wait_with_output()?;
    ensure!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr).trim());
    Ok(String::from_utf8_lossy(&done.stdout).into_owned())
}

/// A file, or all the calendars in a folder, as vdirsyncer keeps them.
fn local(address: &str) -> Result<String> {
    let path: PathBuf = chili_services::config::expand_home(address);
    if !path.is_dir() {
        return fs::read_to_string(&path).with_context(|| "it cannot be read".to_owned());
    }
    let mut files: Vec<PathBuf> = fs::read_dir(&path)?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "ics")).collect();
    files.sort();
    let texts: Vec<String> = files.iter().filter_map(|p| fs::read_to_string(p).ok()).collect();
    // An empty folder is an empty calendar.
    Ok(if texts.is_empty() { "BEGIN:VCALENDAR\nEND:VCALENDAR\n".into() } else { texts.join("\n") })
}

impl Source {
    fn new(address: String) -> Self {
        Self { address, text: None, trouble: None, next: Instant::now() }
    }

    /// Reads it again; returns whether something is new.
    fn refresh(&mut self) -> bool {
        let before = (self.text.take(), self.trouble.take());
        let link = is_link(&self.address);
        let read = if link { fetch(&self.address) } else { local(&self.address) };
        match read {
            Ok(text) => self.text = Some(text),
            Err(error) => {
                log::warn!("the calendar {}: {error:#}", short(&self.address));
                self.trouble = Some(format!("{error:#}"));
                // The last answer is better than none.
                self.text.clone_from(&before.0);
            }
        }
        let rest = match (link, self.trouble.is_some()) {
            (false, _) => LOOK,
            (true, true) => AGAIN,
            (true, false) => READ,
        };
        self.next = Instant::now() + rest;
        before != (self.text.clone(), self.trouble.clone())
    }
}

fn gather(sources: &[Source]) -> Found {
    let now = Timestamp::now().as_second();
    let span = [now - SPAN[0], now + SPAN[1]];
    let mut found = Found { events: Vec::new(), troubles: Vec::new() };
    for (of, source) in sources.iter().enumerate() {
        let mut trouble = source.trouble.clone();
        if let Some(text) = &source.text {
            match ics::read(text, of, span) {
                Ok(events) => found.events.extend(events),
                Err(error) => trouble = Some(error),
            }
        }
        found.troubles.extend(trouble.map(|t| (short(&source.address), t)));
    }
    found.events.sort_by(|a, b| (a.start, !a.whole, &a.title).cmp(&(b.start, !b.whole, &b.title)));
    // The same meeting may be in two calendars.
    found.events.dedup_by(|a, b| (a.start, a.end, &a.title) == (b.start, b.end, &b.title));
    found
}

/// Reads on a thread of its own; it hears which calendars there are.
fn spawn(tell: impl Fn(Found) + Send + 'static) -> Sender<Vec<String>> {
    let (ask, asked) = mpsc::channel::<Vec<String>>();
    let work = move || {
        let mut sources: Vec<Source> = Vec::new();
        // The span goes on with the days.
        let mut day = 0;
        loop {
            // Without calendars there is nothing to wake for.
            let mut new = false;
            let heard = if sources.is_empty() { asked.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { asked.recv_timeout(LOOK) };
            match heard {
                Ok(addresses) => {
                    let addresses = asked.try_iter().last().unwrap_or(addresses);
                    let mut old = std::mem::take(&mut sources);
                    new = true;
                    for address in addresses {
                        let known = old.iter().position(|s| s.address == address).map(|at| old.swap_remove(at));
                        sources.push(known.unwrap_or_else(|| Source::new(address)));
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            let now = Instant::now();
            for source in sources.iter_mut().filter(|s| s.next <= now) {
                new |= source.refresh();
            }
            let today = Timestamp::now().as_second().div_euclid(DAY);
            if new || today != day {
                day = today;
                tell(gather(&sources));
            }
        }
    };
    if let Err(error) = std::thread::Builder::new().name("chili-agenda".into()).spawn(work) {
        log::warn!("no thread for the calendars: {error}");
    }
    ask
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(title: &str, start: i64, whole: bool) -> Event {
        Event { title: title.into(), place: String::new(), call: None, start, end: start + 1800, whole, of: 0, plan: None }
    }

    #[test]
    fn each_is_told_once_and_in_time() {
        let mut agenda = Agenda { events: vec![event("day", 5000, true), event("a", 5000, false), event("a", 5000, false), event("b", 9000, false)], ..Agenda::default() };
        assert!(agenda.due(4399).is_empty());
        assert_eq!(agenda.due(4400).len(), 1);
        assert!(agenda.due(4401).is_empty());
        // The computer slept, and it began long ago.
        assert!(agenda.due(9061).is_empty());
        agenda.saved.remind = None;
        assert!(agenda.deadline().is_none());
    }

    #[test]
    fn a_day_has_what_touches_it() {
        let agenda = Agenda { events: vec![event("a", 0, false), event("b", 1800, false), event("c", 5000, false)], ..Agenda::default() };
        let names = |from, to| agenda.between(from, to).map(|e| e.title.as_str()).collect::<Vec<_>>();
        assert_eq!(names(1800, 5000), ["b"]);
        assert_eq!(names(0, 5001), ["a", "b", "c"]);
        assert_eq!(agenda.ahead(3000).count(), 2);
    }

    #[test]
    fn a_secret_link_is_not_shown() {
        assert_eq!(short("https://calendar.google.com/calendar/ical/me/private-123/basic.ics"), "calendar.google.com");
        assert_eq!(short("~/calendars/work.ics"), "work.ics");
        assert!(fetch("http://example.com/a.ics").is_err());
    }

    #[test]
    fn files_are_read() {
        let folder = std::env::temp_dir().join(format!("chili-agenda-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let day = time::now();
        let start = format!("{:04}{:02}{:02}T120000", day.year, day.month, day.day);
        for name in ["a", "b"] {
            let text = format!("BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:{name}\nSUMMARY:{name}\nDTSTART:{start}\nEND:VEVENT\nEND:VCALENDAR\n");
            fs::write(folder.join(format!("{name}.ics")), text).unwrap();
        }
        let mut sources = vec![Source::new(folder.display().to_string()), Source::new("/nowhere.ics".into())];
        assert!(sources.iter_mut().all(Source::refresh));
        assert!(!sources.iter_mut().any(Source::refresh));
        let found = gather(&sources);
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(found.events.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(found.troubles.len(), 1);
    }
}
