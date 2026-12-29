//! What the user plans: events, birthdays, shifts and things to do. They are the same on all the
//! devices, as the notes are, and each device tells of them itself.
//!
//! `android/src/chili/link/Plan.java` counts the days in the same way.

use std::collections::BTreeSet;

use chili_ipc::link::Note;
use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};

use super::ics::Event;
use crate::{
    parts::{
        memo::{me, new_number},
        shared,
    },
    ui::theme::{read_state, state_dir, write_state},
};

const FILE: &str = "plans.json";
/// After this time every device has heard that one was thrown away.
const FORGOTTEN: i64 = 400 * 24 * 60 * 60;
/// What has no hour is told of at this one.
const MORNING: i32 = 9 * 60;
const DAY: i32 = 24 * 60;
/// Nobody plans longer turns, in days.
const TURN: i32 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Event,
    Birthday,
    Shifts,
    Todo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Never,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

/// A day as `2027-01-14`.
mod dates {
    use jiff::civil::Date;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    #[allow(clippy::ref_option)]
    pub fn serialize<S: Serializer>(date: &Option<Date>, to: S) -> Result<S::Ok, S::Error> {
        match date {
            Some(date) => to.collect_str(date),
            None => to.serialize_none(),
        }
    }

    pub fn deserialize<'a, D: Deserializer<'a>>(from: D) -> Result<Option<Date>, D::Error> {
        Option::<String>::deserialize(from)?.map(|t| t.parse().map_err(D::Error::custom)).transpose()
    }

    pub mod many {
        use super::{Date, Deserialize, Deserializer, Error, Serializer};

        pub fn serialize<S: Serializer>(dates: &std::collections::BTreeSet<Date>, to: S) -> Result<S::Ok, S::Error> {
            to.collect_seq(dates.iter().map(ToString::to_string))
        }

        pub fn deserialize<'a, F: Deserializer<'a>>(from: F) -> Result<std::collections::BTreeSet<Date>, F::Error> {
            Vec::<String>::deserialize(from)?.into_iter().map(|t| t.parse().map_err(F::Error::custom)).collect()
        }
    }
}

/// One of them. The hours are by the clock of wherever the user is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    pub kind: Kind,
    pub title: String,
    pub place: String,
    /// Where the place is: degrees to the north and to the east, in parts of a hundred thousand.
    pub point: Option<[i32; 2]>,
    /// Of many lines.
    pub notes: String,
    /// A page: the tickets, or a call.
    pub link: String,
    /// The first day. Only a thing to do may be without one.
    #[serde(with = "dates")]
    pub day: Option<Date>,
    /// Minutes since midnight; nothing for the whole day.
    pub minute: Option<i32>,
    /// How long it is, in minutes.
    pub long: i32,
    /// So many whole days.
    pub days: i32,
    pub repeat: Repeat,
    /// The last day of what comes again.
    #[serde(with = "dates")]
    pub last: Option<Date>,
    /// Nobody knows the year of the birth.
    pub yearless: bool,
    /// Days of work and days of rest, by turns.
    pub on: i32,
    pub off: i32,
    /// Days it is not on, though it should be, and the other way.
    #[serde(with = "dates::many")]
    pub skip: BTreeSet<Date>,
    #[serde(with = "dates::many")]
    pub extra: BTreeSet<Date>,
    /// Minutes before; what has no hour counts from nine in the morning.
    pub remind: Vec<i32>,
    /// The day a thing was done.
    #[serde(with = "dates")]
    pub done: Option<Date>,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            kind: Kind::Event,
            title: String::new(),
            place: String::new(),
            point: None,
            notes: String::new(),
            link: String::new(),
            day: None,
            minute: None,
            long: 0,
            days: 1,
            repeat: Repeat::Never,
            last: None,
            yearless: false,
            on: 0,
            off: 0,
            skip: BTreeSet::new(),
            extra: BTreeSet::new(),
            remind: Vec::new(),
            done: None,
        }
    }
}

fn days_between(a: Date, b: Date) -> i32 {
    (b.duration_since(a).as_hours() / 24) as i32
}

/// The same day of a later month, or its last one.
fn later(day: Date, months: i32) -> Option<Date> {
    let first = day.first_of_month().checked_add(months.months()).ok()?;
    Date::new(first.year(), first.month(), day.day().min(first.days_in_month())).ok()
}

pub fn moment(day: Date, minute: i32) -> i64 {
    let day = day.saturating_add(i64::from(minute.div_euclid(DAY)).days());
    let minute = minute.rem_euclid(DAY);
    let at = day.at((minute / 60) as i8, (minute % 60) as i8, 0, 0);
    at.to_zoned_datetime(TimeZone::system()).map_or(0, |z| z.timestamp().as_second())
}

pub fn day_of(at: i64) -> Date {
    Timestamp::from_second(at).unwrap_or_default().to_zoned_datetime(TimeZone::system()).date()
}

impl Plan {
    /// What it reminds of by itself.
    pub fn usual(&self) -> Vec<i32> {
        match (self.kind, self.day, self.minute) {
            (Kind::Event, _, Some(_)) => vec![DAY, 120],
            (Kind::Event, _, None) => vec![DAY, 0],
            (Kind::Birthday, ..) => vec![7 * DAY, 0],
            (Kind::Todo, Some(_), _) => vec![0],
            (Kind::Shifts, ..) | (Kind::Todo, None, _) => Vec::new(),
        }
    }

    /// The days it begins on, from one to another, both of them too. A thing to do waits for its day
    /// and then goes with today until it is done.
    pub fn starts(&self, from: Date, to: Date, today: Date) -> Vec<Date> {
        let Some(first) = self.day else { return Vec::new() };
        let until = self.last.map_or(to, |last| last.min(to));
        let within = |day: &Date| (from..=until).contains(day) && !self.skip.contains(day);
        let begin = from.max(first);
        match self.kind {
            Kind::Todo => {
                let day = self.done.unwrap_or_else(|| first.max(today));
                Some(day).filter(|d| (from..=to).contains(d)).into_iter().collect()
            }
            Kind::Shifts => {
                let turn = (self.on + self.off).max(1);
                let works = |day: &Date| self.extra.contains(day) || within(day) && *day >= first && days_between(first, *day) % turn < self.on;
                from.series(1.day()).take_while(|d| *d <= to).filter(works).collect()
            }
            Kind::Birthday => {
                let years = from.year()..=to.year();
                let of = |year: i16| later(first, i32::from(year - first.year()) * 12);
                years.filter(|y| self.yearless || *y >= first.year()).filter_map(of).filter(within).collect()
            }
            Kind::Event => match self.repeat {
                Repeat::Never => Some(first).filter(within).into_iter().collect(),
                Repeat::Daily => begin.series(1.day()).take_while(|d| *d <= until).filter(within).collect(),
                Repeat::Weekly => {
                    let past = (7 - days_between(first, begin) % 7) % 7;
                    begin.saturating_add(past.days()).series(1.week()).take_while(|d| *d <= until).filter(within).collect()
                }
                Repeat::Monthly | Repeat::Yearly => {
                    let step = if self.repeat == Repeat::Monthly { 1 } else { 12 };
                    let months = (i32::from(begin.year()) - i32::from(first.year())) * 12 + i32::from(begin.month()) - i32::from(first.month());
                    let mut all = Vec::new();
                    for number in (months / step).max(0).. {
                        match later(first, number * step) {
                            Some(day) if day <= until => all.extend(Some(day).filter(within)),
                            _ => break,
                        }
                    }
                    all
                }
            },
        }
    }

    /// The first and the last second of the one that begins on this day.
    fn span(&self, day: Date) -> [i64; 2] {
        match self.minute {
            Some(minute) => {
                let start = moment(day, minute);
                [start, start + i64::from(self.long.max(0)) * 60]
            }
            None => [moment(day, 0), moment(day, self.days.max(1) * DAY)],
        }
    }

    /// One entry of a file for other calendars.
    fn entry<'a>(&self, lines: &mut Vec<String>, id: &str, day: Date, rule: &str, skip: impl Iterator<Item = &'a Date>) {
        let words = |text: &str| text.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace(['\r', '\n'], " ");
        // The hours have no zone: they are the same wherever the user is.
        let at = |day: Date| match self.minute {
            Some(minute) => format!(":{}T{:02}{:02}00", day.strftime("%Y%m%d"), minute / 60, minute % 60),
            None => format!(";VALUE=DATE:{}", day.strftime("%Y%m%d")),
        };
        lines.push("BEGIN:VEVENT".into());
        lines.push(format!("UID:{id}@chili-shell"));
        lines.push(format!("DTSTAMP:{}", Timestamp::now().strftime("%Y%m%dT%H%M%SZ")));
        lines.push(format!("DTSTART{}", at(day)));
        lines.push(if self.minute.is_some() { format!("DURATION:PT{}M", self.long.max(0)) } else { format!("DURATION:P{}D", self.days.max(1)) });
        lines.push(format!("SUMMARY:{}", words(&self.title)));
        if !self.place.is_empty() {
            lines.push(format!("LOCATION:{}", words(&self.place)));
        }
        if !self.notes.is_empty() {
            let notes: Vec<String> = self.notes.lines().map(words).collect();
            lines.push(format!("DESCRIPTION:{}", notes.join("\\n")));
        }
        if !self.link.is_empty() {
            lines.push(format!("URL:{}", self.link));
        }
        if let Some([north, east]) = self.point {
            lines.push(format!("GEO:{:.5};{:.5}", f64::from(north) / 1e5, f64::from(east) / 1e5));
        }
        if !rule.is_empty() {
            lines.push(format!("RRULE:{rule}"));
        }
        lines.extend(skip.map(|day| format!("EXDATE{}", at(*day))));
        lines.push("END:VEVENT".into());
    }

    /// The title as it is seen on this day.
    pub fn told(&self, day: Date) -> String {
        match (self.kind, self.day) {
            (Kind::Birthday, Some(born)) if !self.yearless && day.year() > born.year() => format!("{}, {}", self.title, day.year() - born.year()),
            _ => self.title.clone(),
        }
    }

    fn event(&self, id: &str, day: Date) -> Event {
        let [start, end] = self.span(day);
        Event {
            title: self.told(day),
            place: self.place.clone(),
            call: None,
            start,
            end,
            whole: self.minute.is_none(),
            of: 0,
            plan: Some(Planned { id: id.to_owned(), day, kind: self.kind, done: self.done.is_some() }),
        }
    }
}

/// Which plan an event is of, and on which day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub id: String,
    pub day: Date,
    pub kind: Kind,
    pub done: bool,
}

/// It is time to tell of this.
#[derive(Debug, Clone, PartialEq)]
pub struct Bell {
    /// The same on all the devices.
    pub key: String,
    pub at: i64,
    /// Later than this it says nothing new.
    pub until: i64,
    pub event: Event,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    #[serde(flatten)]
    note: Note,
    #[serde(skip)]
    plan: Plan,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Plans {
    list: Vec<Kept>,
    /// The bells that have rung, here or on another device.
    rung: BTreeSet<String>,
    /// Those of them that a hand has closed.
    closed: BTreeSet<String>,
    #[serde(skip)]
    me: String,
    /// What is new and can be told to the others.
    #[serde(skip)]
    told: BTreeSet<String>,
    /// Grows with every change.
    #[serde(skip)]
    pub turn: u64,
}

fn now() -> i64 {
    Timestamp::now().as_second()
}

/// The day at the end of a key of a bell.
fn day_in(key: &str) -> Option<Date> {
    key.split('@').nth(1)?.parse().ok()
}

impl Plans {
    pub fn load() -> Self {
        let mut plans: Self = read_state(FILE).unwrap_or_default();
        plans.me = me();
        for kept in &mut plans.list {
            kept.plan = serde_json::from_str(&kept.note.text).unwrap_or_default();
        }
        plans
    }

    fn save(&mut self) {
        self.turn += 1;
        let old = now() - FORGOTTEN;
        self.list.retain(|k| !k.note.gone || k.note.at > old);
        let past = day_of(now() - 14 * 86400);
        self.rung.retain(|key| day_in(key).is_some_and(|day| day > past));
        self.closed.retain(|key| day_in(key).is_some_and(|day| day > past));
        // The tests are not to touch the plans of whoever runs them.
        if !cfg!(test) {
            write_state(FILE, self);
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(state_dir().join(FILE), std::fs::Permissions::from_mode(0o600));
        }
    }

    pub fn get(&self, id: &str) -> Option<&Plan> {
        self.live().find(|(i, _)| *i == id).map(|(_, plan)| plan)
    }

    fn live(&self) -> impl Iterator<Item = (&str, &Plan)> {
        self.list.iter().filter(|k| !k.note.gone).map(|k| (k.note.id.as_str(), &k.plan))
    }

    /// All of them for another calendar, as iCalendar has it. What has no day stays here.
    pub fn ics(&self) -> String {
        let mut lines = vec!["BEGIN:VCALENDAR".to_owned(), "VERSION:2.0".into(), "PRODID:-//chili-shell//plans//EN".into()];
        for (id, plan) in self.live() {
            let Some(first) = plan.day.filter(|_| plan.done.is_none()) else { continue };
            let until = plan.last.map(|l| format!(";UNTIL={}{}", l.strftime("%Y%m%d"), if plan.minute.is_some() { "T235959" } else { "" })).unwrap_or_default();
            // The last day of a month is another one every time.
            let late = |days: i8| (28..=days).map(|d| d.to_string()).collect::<Vec<_>>().join(",");
            let end = (first.day() > 28).then(|| format!(";BYMONTHDAY={};BYSETPOS=-1", late(first.day()))).unwrap_or_default();
            let leap = first.month() == 2 && first.day() == 29;
            let yearly = format!("FREQ=YEARLY{}{until}", if leap { ";BYMONTH=2;BYMONTHDAY=28,29;BYSETPOS=-1" } else { "" });
            match plan.kind {
                Kind::Shifts => {
                    let turn = plan.on + plan.off;
                    for number in 0..plan.on {
                        let day = first.saturating_add(i64::from(number).days());
                        // Only the days of this row can be left out of it.
                        let skip = plan.skip.iter().filter(|d| **d >= day && days_between(day, **d) % turn == 0);
                        plan.entry(&mut lines, &format!("{id}-{number}"), day, &format!("FREQ=DAILY;INTERVAL={turn}{until}"), skip);
                    }
                    for day in &plan.extra {
                        plan.entry(&mut lines, &format!("{id}-{day}"), *day, "", [].iter());
                    }
                }
                Kind::Todo => plan.entry(&mut lines, id, first, "", [].iter()),
                Kind::Birthday => plan.entry(&mut lines, id, first, &yearly, plan.skip.iter()),
                Kind::Event => {
                    let rule = match plan.repeat {
                        Repeat::Never => String::new(),
                        Repeat::Daily => format!("FREQ=DAILY{until}"),
                        Repeat::Weekly => format!("FREQ=WEEKLY{until}"),
                        Repeat::Monthly => format!("FREQ=MONTHLY{end}{until}"),
                        Repeat::Yearly => yearly,
                    };
                    plan.entry(&mut lines, id, first, &rule, plan.skip.iter());
                }
            }
        }
        lines.push("END:VCALENDAR\r\n".into());
        lines.join("\r\n")
    }

    pub fn is_empty(&self) -> bool {
        self.live().next().is_none()
    }

    /// Writes one that was read from a picture, and tells its id. The same picture may be read twice.
    pub fn add(&mut self, plan: Plan) -> String {
        let same = |p: &Plan| p.kind == plan.kind && p.day == plan.day && p.minute == plan.minute && p.title.to_lowercase() == plan.title.to_lowercase();
        if let Some(id) = self.live().find(|(_, p)| same(p)).map(|(id, _)| id.to_owned()) {
            return id;
        }
        self.put(None, plan)
    }

    /// Writes a plan, a new one without an id, and tells its id.
    pub fn put(&mut self, id: Option<&str>, plan: Plan) -> String {
        // A new schedule takes the place of the old one from its first day.
        if let (None, Kind::Shifts, Some(day)) = (id, plan.kind, plan.day) {
            let same = |p: &Plan| p.kind == Kind::Shifts && p.title.to_lowercase() == plan.title.to_lowercase() && p.day.is_some_and(|d| d < day) && p.last.is_none_or(|l| l >= day);
            let old: Vec<(String, Plan)> = self.live().filter(|(_, p)| same(p)).map(|(id, p)| (id.to_owned(), p.clone())).collect();
            for (id, mut before) in old {
                before.last = Some(day.saturating_sub(1.day()));
                before.extra.retain(|d| *d < day);
                self.write(&id, before);
            }
        }
        let id = id.map_or_else(new_number, str::to_owned);
        self.write(&id, plan);
        self.save();
        id
    }

    pub fn change(&mut self, id: &str, change: impl FnOnce(&mut Plan)) {
        if let Some(mut plan) = self.get(id).cloned() {
            change(&mut plan);
            self.write(id, plan);
            self.save();
        }
    }

    pub fn remove(&mut self, id: &str) {
        if let Some(kept) = self.list.iter_mut().find(|k| k.note.id == id) {
            let at = now();
            kept.note = Note { gone: true, text: String::new(), at, edited: at, ..kept.note.clone() };
            kept.plan = Plan::default();
            *kept.note.clock.entry(self.me.clone()).or_default() += 1;
            self.told.insert(id.to_owned());
            self.save();
        }
    }

    fn write(&mut self, id: &str, plan: Plan) {
        let Ok(text) = serde_json::to_string(&plan) else { return };
        let at = now();
        let index = self.list.iter().position(|k| k.note.id == id).unwrap_or_else(|| {
            self.list.push(Kept { note: Note { id: id.to_owned(), at, ..Note::default() }, plan: Plan::default() });
            self.list.len() - 1
        });
        let kept = &mut self.list[index];
        kept.plan = plan;
        kept.note.text = text;
        kept.note.edited = at;
        kept.note.gone = false;
        *kept.note.clock.entry(self.me.clone()).or_default() += 1;
        self.told.insert(id.to_owned());
    }

    /// Off on a day of work, or the other way.
    pub fn shift(&mut self, id: &str, day: Date) {
        self.change(id, |plan| {
            if plan.starts(day, day, day).is_empty() {
                if !plan.skip.remove(&day) {
                    plan.extra.insert(day);
                }
            } else if !plan.extra.remove(&day) {
                plan.skip.insert(day);
            }
        });
    }

    pub fn done(&mut self, id: &str, done: bool) {
        self.change(id, |plan| plan.done = done.then(|| day_of(now())));
    }

    /// All that is on these days.
    pub fn events(&self, from: Date, to: Date, today: Date) -> Vec<Event> {
        let back = |plan: &Plan| from.saturating_sub(i64::from(plan.days.max(1) - 1 + i32::from(plan.minute.is_some_and(|m| m + plan.long > DAY))).days());
        self.live().flat_map(|(id, plan)| plan.starts(back(plan), to, today).into_iter().map(move |day| plan.event(id, day))).collect()
    }

    /// Things to do without a day; those that were done are seen on that day only.
    pub fn someday(&self, today: Date) -> Vec<(String, Plan)> {
        let fits = |p: &Plan| p.kind == Kind::Todo && p.day.is_none() && p.done.is_none_or(|d| d == today);
        self.live().filter(|(_, p)| fits(p)).map(|(id, p)| (id.to_owned(), p.clone())).collect()
    }

    /// The schedules that go on this day, with the title and whether it is a day of work.
    pub fn schedules(&self, day: Date) -> Vec<(String, String, bool)> {
        let goes = |p: &Plan| p.kind == Kind::Shifts && p.day.is_some_and(|d| d <= day) && p.last.is_none_or(|l| l >= day);
        self.live().filter(|(_, p)| goes(p)).map(|(id, p)| (id.to_owned(), p.title.clone(), !p.starts(day, day, day).is_empty())).collect()
    }

    /// Every bell that has not rung, of a week back and some weeks ahead.
    fn bells(&self, now: i64) -> Vec<Bell> {
        let today = day_of(now);
        let (from, to) = (today.saturating_sub(1.day()), today.saturating_add(40.days()));
        let mut all = Vec::new();
        for kept in self.list.iter().filter(|k| !k.note.gone && k.plan.done.is_none() && !k.plan.remind.is_empty()) {
            let (id, plan) = (&kept.note.id, &kept.plan);
            // One that is late has rung on its day already.
            let days = if plan.kind == Kind::Todo { plan.day.into_iter().collect() } else { plan.starts(from, to, today) };
            for day in days {
                let event = plan.event(id, day);
                let base = plan.minute.map_or_else(|| moment(day, MORNING), |_| event.start);
                let until = if plan.minute.is_some() { event.start + 300 } else { moment(day, DAY) };
                for before in &plan.remind {
                    let at = base - i64::from(*before) * 60;
                    let key = format!("{id}@{day}@{before}");
                    // What was already late when it was written is known to the one who wrote it.
                    if until > now && at > kept.note.edited && !self.rung.contains(&key) {
                        all.push(Bell { key, at, until, event: event.clone() });
                    }
                }
            }
        }
        all.sort_by_key(|b| b.at);
        all
    }

    pub fn next(&self, now: i64) -> Option<i64> {
        self.bells(now).first().map(|b| b.at)
    }

    /// Those that ring now. After a sleep only the last of one event does.
    pub fn due(&mut self, now: i64) -> Vec<Bell> {
        let due: Vec<Bell> = self.bells(now).into_iter().filter(|b| b.at <= now).collect();
        if due.is_empty() {
            return due;
        }
        self.rung.extend(due.iter().map(|b| b.key.clone()));
        self.save();
        let last = |i: usize| !due[i + 1..].iter().any(|b| b.event.plan == due[i].event.plan);
        due.iter().enumerate().filter(|(i, _)| last(*i)).map(|(_, b)| b.clone()).collect()
    }

    /// The reminders that were closed by hand on some device.
    pub fn closed(&self) -> Vec<String> {
        self.closed.iter().cloned().collect()
    }

    /// These were closed by hand, here or there, so they do not ring any more.
    pub fn seen(&mut self, keys: &[String]) {
        let before = self.closed.len();
        for key in keys.iter().filter(|k| k.len() < 128 && day_in(k).is_some()) {
            self.rung.insert(key.clone());
            self.closed.insert(key.clone());
        }
        if self.closed.len() != before {
            self.save();
        }
    }

    /// All that the other devices may know.
    pub fn all(&self) -> Vec<Note> {
        self.list.iter().map(|k| k.note.clone()).filter(shared::fits).collect()
    }

    /// What is to be told now; it is told once.
    pub fn news(&mut self) -> Vec<Note> {
        let told = std::mem::take(&mut self.told);
        self.list.iter().filter(|k| told.contains(&k.note.id)).map(|k| k.note.clone()).collect()
    }

    /// The plans of another device. When there are none, it wants to hear all of these.
    pub fn receive(&mut self, notes: Vec<Note>) {
        if notes.is_empty() {
            self.told.extend(self.list.iter().map(|k| k.note.id.clone()));
            return;
        }
        let mut changed = false;
        for theirs in notes.into_iter().filter(shared::fits) {
            let Some(plan) = (if theirs.gone { Some(Plan::default()) } else { read(&theirs.text) }) else {
                continue;
            };
            let index = self.list.iter().position(|k| k.note.id == theirs.id);
            // Two of the same event would only confuse, so the one that was written last stays.
            let (kept, _) = shared::meet(index.map(|i| &self.list[i].note), &theirs);
            if kept != theirs {
                self.told.insert(kept.id.clone());
            }
            match index {
                Some(i) if self.list[i].note == kept => {}
                Some(i) => {
                    if self.list[i].note.text != kept.text {
                        self.list[i].plan = plan;
                    }
                    self.list[i].note = kept;
                    changed = true;
                }
                None => {
                    self.list.push(Kept { note: kept, plan });
                    changed = true;
                }
            }
        }
        if changed {
            self.save();
        }
    }
}

/// Whether it is the address of a page, and nothing else that a program would open.
pub fn is_page(text: &str) -> bool {
    let rest = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://"));
    rest.is_some_and(|rest| !rest.is_empty()) && !text.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// So many reminders a plan can have.
pub const MOST: usize = 20;

/// It may come from another device, so no number is taken on trust.
fn read(text: &str) -> Option<Plan> {
    let mut plan: Plan = serde_json::from_str(text).ok()?;
    plan.minute = plan.minute.filter(|m| (0..DAY).contains(m));
    plan.long = plan.long.clamp(0, 7 * DAY);
    plan.days = plan.days.clamp(1, 366);
    (plan.on, plan.off) = (plan.on.clamp(0, TURN), plan.off.clamp(0, TURN));
    plan.remind.retain(|m| (0..=60 * DAY).contains(m));
    plan.remind.truncate(MOST);
    plan.point = plan.point.filter(|[north, east]| north.abs() <= 85 * 100_000 && east.abs() <= 180 * 100_000);
    (plan.day.is_some() || plan.kind == Kind::Todo).then_some(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> Date {
        text.parse().unwrap()
    }

    fn starts(plan: &Plan, from: &str, to: &str) -> Vec<String> {
        plan.starts(date(from), date(to), date("2027-01-01")).iter().map(ToString::to_string).collect()
    }

    fn plans() -> Plans {
        Plans { me: "a".into(), ..Plans::default() }
    }

    /// The phone has the same test, with the same days.
    #[test]
    fn the_days_are_counted() {
        let shifts = Plan { kind: Kind::Shifts, day: Some(date("2027-01-05")), on: 2, off: 2, ..Plan::default() };
        assert_eq!(starts(&shifts, "2027-01-01", "2027-01-14"), ["2027-01-05", "2027-01-06", "2027-01-09", "2027-01-10", "2027-01-13", "2027-01-14"]);
        let shifts = Plan { skip: [date("2027-01-06")].into(), extra: [date("2027-01-07")].into(), last: Some(date("2027-01-09")), ..shifts };
        assert_eq!(starts(&shifts, "2027-01-01", "2027-01-14"), ["2027-01-05", "2027-01-07", "2027-01-09"]);
        let born = Plan { kind: Kind::Birthday, title: "M".into(), day: Some(date("1996-02-29")), ..Plan::default() };
        assert_eq!(starts(&born, "2027-01-01", "2028-12-31"), ["2027-02-28", "2028-02-29"]);
        assert_eq!(born.told(date("2027-02-28")), "M, 31");
        let monthly = Plan { day: Some(date("2026-10-31")), repeat: Repeat::Monthly, ..Plan::default() };
        assert_eq!(starts(&monthly, "2026-10-01", "2027-03-01"), ["2026-10-31", "2026-11-30", "2026-12-31", "2027-01-31", "2027-02-28"]);
        let weekly = Plan { day: Some(date("2026-12-30")), repeat: Repeat::Weekly, ..Plan::default() };
        assert_eq!(starts(&weekly, "2027-01-01", "2027-01-20"), ["2027-01-06", "2027-01-13", "2027-01-20"]);
        let yearly = Plan { day: Some(date("2020-06-15")), repeat: Repeat::Yearly, ..Plan::default() };
        assert_eq!(starts(&yearly, "2027-06-16", "2028-06-15"), ["2028-06-15"]);
        let todo = Plan { kind: Kind::Todo, day: Some(date("2026-12-20")), ..Plan::default() };
        assert_eq!(starts(&todo, "2026-12-01", "2027-01-31"), ["2027-01-01"]);
    }

    #[test]
    fn a_shift_is_moved_and_moved_back() {
        let mut plans = plans();
        plans.put(None, Plan { kind: Kind::Shifts, title: "Work".into(), day: Some(date("2027-01-05")), on: 2, off: 2, ..Plan::default() });
        let id = plans.live().next().unwrap().0.to_owned();
        for day in ["2027-01-05", "2027-01-07"] {
            plans.shift(&id, date(day));
        }
        let plan = plans.get(&id).unwrap().clone();
        assert_eq!(starts(&plan, "2027-01-01", "2027-01-09"), ["2027-01-06", "2027-01-07", "2027-01-09"]);
        for day in ["2027-01-05", "2027-01-07"] {
            plans.shift(&id, date(day));
        }
        let plan = plans.get(&id).unwrap();
        assert!(plan.skip.is_empty() && plan.extra.is_empty());
    }

    #[test]
    fn a_new_schedule_ends_the_old_one() {
        let mut plans = plans();
        let old = Plan { kind: Kind::Shifts, title: "Work".into(), day: Some(date("2027-01-05")), on: 2, off: 2, ..Plan::default() };
        plans.put(None, old.clone());
        plans.put(None, Plan { title: "work".into(), day: Some(date("2027-02-01")), on: 5, ..old });
        assert_eq!(plans.live().next().unwrap().1.last, Some(date("2027-01-31")));
        assert_eq!(plans.schedules(date("2027-02-03")).len(), 1);
        assert_eq!(plans.news().len(), 2);
    }

    #[test]
    fn a_bell_rings_once_and_on_time() {
        let mut plans = plans();
        let day = date("2027-01-14");
        plans.put(None, Plan { title: "Doctor".into(), day: Some(day), minute: Some(900), remind: vec![DAY, 120], ..Plan::default() });
        plans.list[0].note.edited = moment(day, -3 * DAY);
        let start = moment(day, 900);
        assert_eq!(plans.next(moment(day, -2 * DAY)), Some(start - 86400));
        assert!(plans.due(start - 86401).is_empty());
        assert_eq!(plans.due(start - 86400).len(), 1);
        assert!(plans.due(start - 86000).is_empty());
        plans.seen(&[format!("{}@2027-01-14@120", plans.list[0].note.id)]);
        assert!(plans.due(start - 7200).is_empty());
        // Both are late, and only one is told.
        plans.rung.clear();
        assert_eq!(plans.due(start - 60).len(), 1);
        assert!(plans.due(start - 30).is_empty());
    }

    #[test]
    fn what_was_written_late_does_not_ring() {
        let mut plans = plans();
        let day = date("2027-01-14");
        plans.put(None, Plan { title: "Doctor".into(), day: Some(day), minute: Some(900), remind: vec![DAY, 120], ..Plan::default() });
        plans.list[0].note.edited = moment(day, 600);
        assert!(plans.due(moment(day, 601)).is_empty());
        assert_eq!(plans.next(moment(day, 601)), Some(moment(day, 780)));
    }

    #[test]
    fn another_calendar_reads_the_same_days() {
        let mut plans = plans();
        let day = |text| Some(date(text));
        plans.put(None, Plan { kind: Kind::Shifts, title: "Work, hard".into(), day: day("2027-01-05"), on: 2, off: 2, minute: Some(540), long: 720, last: day("2027-02-20"), skip: [date("2027-01-06")].into(), extra: [date("2027-01-07")].into(), ..Plan::default() });
        plans.put(None, Plan { title: "Rent".into(), day: day("2026-10-31"), repeat: Repeat::Monthly, ..Plan::default() });
        plans.put(None, Plan { kind: Kind::Birthday, title: "M".into(), day: day("1996-02-29"), yearless: true, ..Plan::default() });
        plans.put(None, Plan { title: "Doctor".into(), place: "Here; there".into(), day: day("2027-01-14"), minute: Some(900), ..Plan::default() });
        let (from, to) = (date("2027-01-01"), date("2028-12-31"));
        // What ends at the first moment is not of these days.
        let seconds = [moment(from, 0) + 1, moment(to, DAY)];
        let read = crate::system::ics::read(&plans.ics(), 0, seconds).unwrap();
        let plain = |events: Vec<Event>| {
            let mut all: Vec<_> = events.into_iter().map(|e| (e.start, e.end, e.title, e.place, e.whole)).collect();
            all.sort();
            all
        };
        assert_eq!(plain(read), plain(plans.events(from, to, date("2027-01-01"))));
    }

    #[test]
    fn a_picture_that_is_read_twice_makes_one_plan() {
        let mut plans = plans();
        let plan = Plan { title: "Concert".into(), day: Some(date("2027-01-16")), minute: Some(1170), notes: "a\nb".into(), ..Plan::default() };
        let id = plans.add(plan.clone());
        assert_eq!(plans.add(Plan { title: "CONCERT".into(), ..plan.clone() }), id);
        assert_ne!(plans.add(Plan { minute: Some(60), ..plan }), id);
        assert_eq!(plans.live().count(), 2);
        assert!(plans.ics().contains("DESCRIPTION:a\\nb\r\n"));
    }

    #[test]
    fn a_plan_of_an_older_version_is_read_and_a_wrong_point_is_not() {
        let old = read(r#"{"kind":"event","title":"Old","place":"Here","day":"2027-01-14","minute":900}"#).unwrap();
        assert_eq!((old.place.as_str(), old.notes.as_str(), old.point), ("Here", "", None));
        let wrong = read(r#"{"title":"A","day":"2027-01-14","point":[99999999,0]}"#).unwrap();
        assert_eq!(wrong.point, None);
        assert!(is_page("https://a.b/c") && !is_page("file:///etc") && !is_page("https://") && !is_page("https://a b"));
    }

    #[test]
    fn two_devices_come_to_the_same() {
        let (mut a, mut b) = (plans(), Plans { me: "b".into(), ..Plans::default() });
        a.put(None, Plan { title: "One".into(), day: Some(date("2027-01-14")), ..Plan::default() });
        b.receive(a.news());
        let id = a.live().next().unwrap().0.to_owned();
        a.change(&id, |p| p.title = "Here".into());
        b.change(&id, |p| p.title = "There".into());
        let (from_a, from_b) = (a.news(), b.news());
        a.receive(from_b);
        b.receive(from_a);
        assert_eq!(a.all(), b.all());
        assert_eq!(a.get(&id), b.get(&id));
        assert_eq!(a.live().count(), 1);
        b.remove(&id);
        a.receive(b.news());
        assert!(a.is_empty());
    }
}
