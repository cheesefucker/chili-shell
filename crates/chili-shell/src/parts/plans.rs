//! A day: a ring of its hours with what is on now or comes next, and a few lines of the rest. A plan
//! is drawn on the ring, or made in steps, each with one question. It is the lower part of the
//! calendar, and the widget "Today".

use std::time::{Duration, Instant};

use chili_gfx::Pass;
use chili_ipc::{Request, Source, Visibility};
use jiff::{Timestamp, civil::Date};

use super::{
    Part,
    agenda::{self, Listing, midnight, today, tomorrow},
    memo::Hits,
    rule, words,
};
use crate::{
    panels::Sheet,
    shell::Shell,
    system::{
        agenda::Event,
        phrase,
        plans::{Kind, MOST, Plan, Planned, Repeat},
        time, vision,
    },
    ui::{
        button::Button,
        editor::shortcut,
        field::{Edit, Field},
        input::{FINGER, Input, Key, Keysym, LEFT, inside},
        knob::Knob,
        marks::Marks,
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS},
        toggle::{self, Toggle},
    },
};

const HEAD: f32 = 46.0;
const SIDE: f32 = 18.0;
const SMALL: f32 = 13.0;
pub const SIZE: [f32; 2] = [368.0, 512.0];
const DAY: i32 = 24 * 60;
/// The hand draws in quarters of an hour.
const SNAP: i32 = 15;
/// The ring: its middle, and how far its edge is from there.
const MIDDLE: [f32; 2] = [SIZE[0] / 2.0, HEAD + 126.0];
const FAR: f32 = 104.0;
/// So much of it are the hours.
const WIDE: f32 = 36.0;
/// What is under the ring begins here.
const UNDER: f32 = MIDDLE[1] + FAR + 24.0;
const KEY: f32 = 40.0;
/// The keys below begin here.
const BAR: f32 = SIZE[1] - KEY - 16.0;
/// So many lines are seen at once; more are a click away.
const FEW: usize = 3;
/// How long the key that throws away has to be held.
const HOLD: f32 = 0.7;
const ARCS: usize = 14;
const KINDS: [(Kind, &str, &str); 4] =
    [(Kind::Event, "alarm", "Event"), (Kind::Todo, "check_box", "To do"), (Kind::Birthday, "cake", "Birthday"), (Kind::Shifts, "work", "Work")];
/// Where a picture with plans can be.
const PHOTOS: [(&str, &str); 3] = [("content_paste", "From the clipboard"), ("screenshot_region", "A part of the screen"), ("folder_open", "A file")];
/// What a written number can be.
const UNITS: [(i32, &str); 3] = [(1, "+ min"), (60, "+ hours"), (DAY, "+ days")];
const AGAIN: [(Repeat, &str); 5] = [(Repeat::Never, "Once"), (Repeat::Daily, "Day"), (Repeat::Weekly, "Week"), (Repeat::Monthly, "Month"), (Repeat::Yearly, "Year")];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    /// Makes the one that is written into this.
    Kind(usize),
    /// Begins one.
    New,
    /// Shows all of the day, or only the ring again.
    All,
    /// Asks for a picture to read plans from, or not any more, and where it is.
    Photo,
    From(usize),
    Go(Page),
    /// With an hour, for the whole day, or for some day.
    When(When),
    /// The middle of the ring.
    Middle,
    Line,
    Save,
    Leave,
    Remove,
    /// Not on this day, though it comes again.
    Cut,
    /// How often it comes, and a reminder.
    Again(usize),
    Bell(i32),
    /// The number that is written, and what it is.
    Own,
    Unit(i32),
    /// The next day that is chosen is its last one.
    End,
    Shift,
}

/// One question after the other. The last two are side ways of the name.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Page {
    What,
    When,
    Name,
    More,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum When {
    Hour,
    Whole,
    Some,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Turned {
    Year,
    On,
    Off,
}

/// What the hand does on the ring.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    /// A new one, from this minute.
    Draw(i32),
    From,
    To,
    /// All of it, taken so many minutes after its beginning.
    Whole(i32),
}

/// One that is made or changed.
struct Draft {
    id: Option<String>,
    plan: Plan,
    field: Field,
    /// The name was missing.
    wanted: bool,
}

struct Arc {
    from: f32,
    to: f32,
    lane: f32,
    plan: Option<Planned>,
    event: Event,
}

pub struct Face {
    pub day: Date,
    /// The day that was seen before the plan was begun; who leaves it comes back there.
    came: Date,
    hits: Hits<Hit>,
    list: Listing,
    arcs: Vec<Arc>,
    draft: Option<Draft>,
    page: Page,
    /// All of the day is listed instead of the ring.
    all: bool,
    /// It is asked where the picture is.
    photo: bool,
    /// What is on now or next, and whether it is on.
    focus: Option<(Event, bool)>,
    drag: Option<Drag>,
    /// The hand draws one that was not there.
    fresh: bool,
    /// The ends of the drawn one run after the hand.
    ends: [Spring; 2],
    /// The number of a reminder that is written, and whether it was no good.
    own: Field,
    wrong: bool,
    knobs: [Knob; 3],
    turned: Vec<Turned>,
    toggle: Toggle,
    /// The schedule of the day, and whether it is worked.
    shift: Option<(String, String, bool)>,
    /// How long the key that throws away is held.
    hold: f32,
    /// What is under the ring comes up.
    rise: Spring,
    pastes: bool,
    rest: f32,
    /// There is a month over it, with a head of its own, and the last day is chosen there.
    pub month: bool,
    pub ending: bool,
}

/// The minute of the day where the hand is.
fn minute(p: [f32; 2]) -> f32 {
    let [x, y] = [p[0] - MIDDLE[0], p[1] - MIDDLE[1]];
    ((-x).atan2(y) / std::f32::consts::TAU).rem_euclid(1.0) * DAY as f32
}

fn snapped(minute: f32) -> i32 {
    ((minute / SNAP as f32).round() as i32 * SNAP).rem_euclid(DAY)
}

fn away(p: [f32; 2]) -> f32 {
    (p[0] - MIDDLE[0]).hypot(p[1] - MIDDLE[1])
}

/// From one minute on to another, over midnight if it has to.
fn onward(from: i32, to: i32) -> i32 {
    (to - from).rem_euclid(DAY)
}

/// A reminder in words.
fn bell_told(before: i32, timed: bool) -> String {
    let count = |n: i32, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    match before {
        0 if timed => "At start".into(),
        0 => "On the day".into(),
        m if m % (7 * DAY) == 0 => count(m / (7 * DAY), "week"),
        m if m % DAY == 0 => count(m / DAY, "day"),
        m if m % 60 == 0 => format!("{} h", m / 60),
        m => format!("{m} min"),
    }
}

/// How long it still is, in as few letters as say it.
fn left_told(seconds: i64) -> String {
    let minutes = ((seconds + 59) / 60) as i32;
    if minutes >= 6 * 60 { format!("{}h", (minutes + 30) / 60) } else { long_told(minutes) }
}

/// What the day is about now: what is on, or else what comes next. Work is only the ground of the
/// day, so it is told of when there is nothing else.
fn focus(events: &[Event], now: i64) -> Option<(Event, bool)> {
    let work = |e: &Event| e.plan.as_ref().is_some_and(|p| p.kind == Kind::Shifts);
    let timed = || events.iter().filter(|e| !e.whole && !e.plan.as_ref().is_some_and(|p| p.done));
    let on = |works: bool| timed().filter(move |e| work(e) == works && e.start <= now && e.end > now).min_by_key(|e| e.end);
    let next = || timed().filter(|e| e.start > now).min_by_key(|e| e.start);
    on(false).map(|e| (e, true)).or_else(|| next().map(|e| (e, false))).or_else(|| on(true).map(|e| (e, true))).map(|(e, on)| (e.clone(), on))
}

fn long_told(minutes: i32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, rest) => format!("{rest}m"),
        (hours, 0) => format!("{hours}h"),
        (hours, rest) => format!("{hours}h{rest:02}"),
    }
}

impl Draft {
    /// Reminds then too, or not any more. Returns whether it could be done.
    fn bell(&mut self, before: i32) -> bool {
        let bells = &mut self.plan.remind;
        if let Some(at) = bells.iter().position(|b| *b == before) {
            bells.remove(at);
            return true;
        }
        let fits = (0..=60 * DAY).contains(&before) && bells.len() < MOST;
        if fits {
            bells.push(before);
            bells.sort_unstable_by(|a, b| b.cmp(a));
        }
        fits
    }

    fn again(&mut self, repeat: Repeat) {
        let plan = &mut self.plan;
        plan.repeat = repeat;
        if repeat == Repeat::Never {
            plan.last = None;
        } else {
            plan.days = 1;
        }
    }

    /// The knobs of a page.
    fn turned(&self, page: Page) -> Vec<Turned> {
        match (page, self.plan.kind) {
            (Page::When, Kind::Birthday) => vec![Turned::Year],
            (Page::When, Kind::Shifts) => vec![Turned::On, Turned::Off],
            _ => Vec::new(),
        }
    }

    /// When it is, in a line.
    fn when_told(&self) -> String {
        let plan = &self.plan;
        let Some(day) = plan.day else { return "Some day".into() };
        let short = |d: Date| format!("{} {}", d.day(), &time::MONTHS[d.month() as usize - 1][..3]);
        let week = &time::WEEKDAYS[day.weekday().to_monday_zero_offset() as usize][..3];
        match (plan.kind, plan.minute) {
            (Kind::Birthday, _) if plan.yearless => short(day),
            (Kind::Birthday, _) => format!("{} {}", short(day), day.year()),
            (Kind::Shifts, _) => format!("{}/{} from {}", plan.on, plan.off, short(day)),
            (_, Some(from)) if plan.long > 0 => format!("{week} {}, {} - {}", short(day), phrase::hour(from), phrase::hour(from + plan.long)),
            (_, Some(from)) => format!("{week} {}, {}", short(day), phrase::hour(from)),
            _ if plan.days > 1 => format!("{} - {}", short(day), short(day.saturating_add(jiff::ToSpan::days(i64::from(plan.days - 1))))),
            _ => format!("{week} {}, all day", short(day)),
        }
    }

    /// How often it comes and when it tells of itself, in a line.
    fn more_told(&self) -> String {
        let before: Vec<String> = self.plan.remind.iter().filter(|b| **b != 0).map(|b| phrase::before(*b)).collect();
        let bells = match (before.is_empty(), self.plan.remind.contains(&0)) {
            (true, false) => "no reminder".to_owned(),
            (true, true) => "at the start".into(),
            (false, false) => format!("{} before", before.join(", ")),
            (false, true) => format!("{} before, at start", before.join(", ")),
        };
        match self.plan.repeat {
            Repeat::Never => bells,
            repeat => format!("every {}, {bells}", AGAIN.iter().find(|(r, _)| *r == repeat).map_or("", |(_, told)| told).to_lowercase()),
        }
    }

    /// With an hour, for the whole day, or for some day.
    fn set(&mut self, when: When, day: Date) {
        self.when(|plan| {
            if when == When::Some {
                (plan.day, plan.minute, plan.long) = (None, None, 0);
                return;
            }
            plan.day = plan.day.or(Some(day));
            if when == When::Whole {
                (plan.minute, plan.long) = (None, 0);
            } else if plan.minute.is_none() {
                plan.days = 1;
                plan.minute = Some(12 * 60);
                plan.long = if plan.kind == Kind::Todo { 0 } else { 60 };
            }
        });
    }

    fn stood(&self) -> When {
        match (self.plan.day, self.plan.minute) {
            (None, _) => When::Some,
            (_, None) => When::Whole,
            _ => When::Hour,
        }
    }

    /// Where a knob stands, and how many positions it has.
    fn stands(&self, knob: Turned) -> [i32; 2] {
        let plan = &self.plan;
        match knob {
            Turned::Year => {
                let born = plan.day.map_or(0, |d| i32::from(today().year() - d.year()));
                [if plan.yearless { 0 } else { (born + 1).clamp(0, 120) }, 121]
            }
            Turned::On => [plan.on - 1, 14],
            Turned::Off => [plan.off, 15],
        }
    }

    fn told(&self, knob: Turned) -> (&'static str, String) {
        let plan = &self.plan;
        match knob {
            Turned::Year => ("cake", if plan.yearless { "no year".into() } else { plan.day.map_or(String::new(), |d| d.year().to_string()) }),
            Turned::On => ("work", format!("{} on", plan.on)),
            Turned::Off => ("bedtime", format!("{} off", plan.off)),
        }
    }

    fn turn(&mut self, knob: Turned, to: i32) {
        let plan = &mut self.plan;
        match knob {
            Turned::Year => {
                plan.yearless = to == 0;
                let year = today().year() - (to - 1).max(0) as i16;
                plan.day = plan.day.map(|d| Date::new(year, d.month(), d.day()).unwrap_or_else(|_| d.with().year(year).day(28).build().unwrap_or(d)));
            }
            Turned::On => plan.on = to + 1,
            Turned::Off => plan.off = to,
        }
    }

    /// Changes when it is; reminders that nobody chose go with it.
    fn when(&mut self, change: impl FnOnce(&mut Plan)) {
        let usual = self.plan.usual() == self.plan.remind;
        change(&mut self.plan);
        if usual {
            self.plan.remind = self.plan.usual();
        }
    }

    fn make(&mut self, kind: Kind, day: Date) {
        self.when(|plan| {
            plan.kind = kind;
            plan.day = plan.day.or(Some(day));
            if kind != Kind::Event {
                (plan.repeat, plan.days) = (Repeat::Never, 1);
            }
            if matches!(kind, Kind::Birthday | Kind::Todo) {
                (plan.last, plan.long) = (None, 0);
            }
            if kind == Kind::Birthday {
                plan.minute = None;
                plan.yearless = plan.day.is_some_and(|d| d.year() == day.year());
            }
            if kind == Kind::Shifts {
                (plan.on, plan.off) = (plan.on.max(1), plan.off);
                if plan.on == 1 && plan.off == 0 {
                    (plan.on, plan.off) = (2, 2);
                }
                if plan.minute.is_none() || plan.long < 60 {
                    (plan.minute, plan.long) = (Some(9 * 60), 12 * 60);
                }
            } else {
                (plan.on, plan.off) = (0, 0);
            }
        });
    }

    /// The hours that were written turn the ring; the name is what is left.
    fn read(&mut self, day: Date) {
        let text = self.field.text.clone();
        let read = phrase::read(&text, today(), Some(day));
        let kind = read.kind;
        if matches!(kind, Kind::Birthday | Kind::Shifts) && kind != self.plan.kind {
            self.make(kind, day);
        }
        self.when(|plan| {
            if let Some(minute) = read.minute.filter(|_| plan.kind != Kind::Birthday) {
                plan.minute = Some(minute);
                plan.days = 1;
                if read.long > 0 && plan.kind != Kind::Todo {
                    plan.long = read.long;
                }
            }
            if read.day.is_some_and(|d| d != day) {
                plan.day = read.day;
                if plan.kind == Kind::Birthday {
                    plan.yearless = read.yearless;
                }
                if plan.minute.is_none() {
                    plan.days = read.days;
                }
            }
            if read.repeat != Repeat::Never && plan.kind == Kind::Event {
                plan.repeat = read.repeat;
            }
            if read.last.is_some() && plan.kind != Kind::Todo {
                plan.last = read.last;
            }
            if kind == Kind::Shifts {
                (plan.on, plan.off) = (read.on, read.off);
            }
        });
        if text.contains('!') {
            self.plan.remind = read.remind;
        }
        self.plan.title = read.title;
        if self.plan.place != read.place {
            self.plan.point = None;
            self.plan.place = read.place;
        }
        self.wanted = false;
    }

    /// What the hand has set does not stay written too, or the next letter would set it back.
    fn plain(&mut self) {
        let place = if self.plan.place.is_empty() { String::new() } else { format!(" @{}", self.plan.place) };
        let text = format!("{}{place}", self.plan.title);
        if self.field.text.trim_end() != text {
            self.field.set(&text);
        }
    }

    fn end(&self) -> Option<i32> {
        self.plan.minute.map(|m| m + self.plan.long)
    }
}

impl Face {
    pub fn new() -> Self {
        let end = Spring::new(0.0, 620.0, 34.0).precision(0.05);
        Self {
            day: today(),
            came: today(),
            hits: Hits::default(),
            list: Listing::default(),
            arcs: Vec::new(),
            draft: None,
            page: Page::Name,
            all: false,
            photo: false,
            focus: None,
            drag: None,
            fresh: false,
            ends: [end; 2],
            own: Field::default(),
            wrong: false,
            knobs: Default::default(),
            turned: Vec::new(),
            toggle: Toggle::new(),
            shift: None,
            hold: 0.0,
            rise: Spring::new(1.0, 260.0, 21.0),
            pastes: false,
            rest: 0.0,
            month: false,
            ending: false,
        }
    }

    fn keyboard(shell: &Shell, keyboard: Visibility) {
        if shell.tablet() {
            shell.ask(Request::Keyboard { keyboard });
        }
    }

    pub fn writes(&self) -> bool {
        self.draft.is_some()
    }

    /// One that is written goes to the day that was chosen, and else that day is seen.
    pub fn go(&mut self, day: Date) {
        if let Some(draft) = &mut self.draft {
            if std::mem::take(&mut self.ending) {
                draft.plan.last = draft.plan.day.map(|first| day.max(first));
                return;
            }
            draft.when(|plan| {
                if plan.kind == Kind::Birthday && !plan.yearless {
                    let year = plan.day.map_or(day.year(), |d| d.year());
                    plan.day = Date::new(year, day.month(), day.day()).ok().or(plan.day);
                } else {
                    plan.day = Some(day);
                }
            });
            draft.plain();
        }
        if day != self.day {
            self.day = day;
            self.list.top();
            self.toggle = Toggle::new();
        }
    }

    /// Whole days, from one to another.
    pub fn span(&mut self, shell: &Shell, from: Date, to: Date) {
        let [from, to] = [from.min(to), from.max(to)];
        let seen = if self.draft.is_some() { self.came } else { self.day };
        self.day = from;
        if self.draft.as_ref().is_none_or(|d| d.plan.kind != Kind::Event) {
            self.begin(Kind::Event);
            self.came = seen;
            self.turn(shell, Page::Name);
        }
        if let Some(draft) = &mut self.draft {
            draft.when(|plan| {
                (plan.day, plan.minute, plan.long) = (Some(from), None, 0);
                (plan.days, plan.repeat) = ((to.duration_since(from).as_hours() / 24) as i32 + 1, Repeat::Never);
            });
            draft.plain();
        }
    }

    /// The days of the one that is written.
    pub fn days(&self) -> Option<[Date; 2]> {
        let plan = &self.draft.as_ref()?.plan;
        let first = plan.day?;
        let first = if plan.kind == Kind::Birthday { Date::new(self.day.year(), first.month(), first.day()).unwrap_or(first) } else { first };
        Some([first, first.saturating_add(jiff::ToSpan::days(i64::from(plan.days.max(1) - 1)))])
    }

    fn begin(&mut self, kind: Kind) {
        let mut draft = Draft { id: None, plan: Plan { day: Some(self.day), ..Plan::default() }, field: Field::default(), wanted: false };
        draft.plan.remind = draft.plan.usual();
        draft.make(kind, self.day);
        self.open(draft, Page::When);
    }

    fn turn(&mut self, shell: &Shell, page: Page) {
        self.own.clear();
        self.wrong = false;
        if page != self.page {
            self.page = page;
            self.appear();
            Self::keyboard(shell, if page == Page::Name { Visibility::Show } else { Visibility::Hide });
        }
    }

    /// The day of a birthday is taken from the month, so it has to be seen.
    pub fn asks_day(&self) -> bool {
        self.ending || self.page == Page::When && self.draft.as_ref().is_some_and(|d| d.id.is_none() && d.plan.kind == Kind::Birthday)
    }

    fn open(&mut self, draft: Draft, page: Page) {
        if self.draft.is_none() {
            self.came = self.day;
        }
        self.page = page;
        (self.all, self.photo) = (false, false);
        if let (Some(from), Some(to)) = (draft.plan.minute, draft.end()) {
            self.ends[0].jump(from as f32);
            self.ends[1].jump(to as f32);
        }
        self.draft = Some(draft);
        self.appear();
    }

    fn appear(&mut self) {
        self.ending = false;
        self.hold = 0.0;
        self.rise.jump(0.0);
        self.rise.set(1.0);
        self.knobs.iter_mut().for_each(Knob::hide);
    }

    /// How often and the reminders need all of the room, so the ring is not there.
    fn bare(&self) -> bool {
        self.page == Page::More && self.draft.is_some()
    }

    /// The written number becomes a reminder.
    fn ring_before(&mut self, unit: i32) {
        let Some(draft) = &mut self.draft else { return };
        let before = self.own.text.parse::<i32>().ok().and_then(|n| n.checked_mul(unit));
        self.wrong = !before.is_some_and(|before| draft.plan.remind.contains(&before) || draft.bell(before));
        if !self.wrong {
            self.own.clear();
        }
    }

    /// Shows all that is known of a plan.
    fn show(&self, shell: &Shell, id: &str, day: Date) {
        shell.panels.borrow_mut().show_sheet(Sheet::Plan(id.to_owned(), day));
    }

    pub fn change(&mut self, shell: &Shell, id: &str) {
        let Some(plan) = shell.agenda.borrow().plans.get(id).cloned() else { return };
        let mut draft = Draft { id: Some(id.to_owned()), plan, field: Field::default(), wanted: false };
        draft.plain();
        self.open(draft, Page::Name);
    }

    /// Leaves the one that is written; returns whether there was one.
    pub fn close(&mut self, shell: &Shell) -> bool {
        self.drag = None;
        self.fresh = false;
        let was = self.draft.take().is_some();
        if was {
            self.day = self.came;
            self.appear();
            Self::keyboard(shell, Visibility::Hide);
        }
        was
    }

    fn save(&mut self, shell: &Shell) {
        let Some(draft) = &mut self.draft else { return };
        if draft.plan.title.trim().is_empty() {
            draft.wanted = true;
            self.turn(shell, Page::Name);
            return;
        }
        let (id, plan) = (draft.id.clone(), draft.plan.clone());
        // A new one is seen on its day; one that was changed was opened from the day that is seen.
        if id.is_none()
            && let Some(day) = self.days().map(|d| d[0])
        {
            self.came = day;
        }
        shell.agenda.borrow_mut().plan(|plans| {
            plans.put(id.as_deref(), plan);
        });
        self.close(shell);
    }

    fn act(&mut self, shell: &Shell, hit: Hit) {
        match hit {
            Hit::New => {
                self.begin(Kind::Event);
                self.page = Page::What;
            }
            Hit::All => {
                self.all = !self.all;
                self.list.top();
                self.appear();
            }
            Hit::Photo => {
                self.photo = !self.photo;
                self.appear();
            }
            Hit::From(at) => {
                self.photo = false;
                self.appear();
                vision::take(shell, [Source::Clipboard, Source::Region, Source::Choose][at].clone());
            }
            Hit::Go(page) => self.turn(shell, page),
            Hit::Kind(at) => {
                let Some(draft) = &mut self.draft else { return };
                draft.make(KINDS[at].0, self.day);
                draft.plain();
                self.follow();
                self.turn(shell, Page::When);
            }
            Hit::When(when) => {
                let Some(draft) = &mut self.draft else { return };
                draft.set(when, self.day);
                draft.plain();
                self.follow();
            }
            Hit::Middle => {
                let day = self.day;
                let Some(draft) = &mut self.draft else {
                    if let Some(plan) = self.focus.as_ref().and_then(|(e, _)| e.plan.as_ref()) {
                        self.show(shell, &plan.id, plan.day);
                    }
                    return;
                };
                let next = match (draft.plan.kind, draft.stood()) {
                    (Kind::Birthday | Kind::Shifts, _) => return,
                    (_, When::Hour) => When::Whole,
                    (Kind::Todo, When::Whole) => When::Some,
                    _ => When::Hour,
                };
                draft.set(next, day);
                draft.plain();
                self.follow();
            }
            Hit::Line => Self::keyboard(shell, Visibility::Show),
            Hit::Save => self.save(shell),
            Hit::Leave => {
                self.close(shell);
            }
            Hit::End => {
                if let Some(draft) = &mut self.draft {
                    self.ending = !self.ending && draft.plan.last.is_none();
                    draft.plan.last = None;
                    draft.plain();
                }
            }
            Hit::Again(at) => {
                if let Some(draft) = &mut self.draft {
                    draft.again(AGAIN[at].0);
                    draft.plain();
                }
            }
            Hit::Bell(before) => {
                if let Some(draft) = &mut self.draft {
                    draft.bell(before);
                    draft.plain();
                }
            }
            Hit::Own => Self::keyboard(shell, Visibility::Show),
            Hit::Unit(unit) => self.ring_before(unit),
            // It has to be held.
            Hit::Remove => {}
            Hit::Cut => {
                let day = self.day;
                if let Some(id) = self.draft.as_ref().and_then(|d| d.id.clone()) {
                    shell.agenda.borrow_mut().plan(|plans| {
                        plans.change(&id, |plan| {
                            plan.skip.insert(day);
                        });
                    });
                }
                self.close(shell);
            }
            Hit::Shift => {
                if let Some((id, ..)) = &self.shift {
                    shell.agenda.borrow_mut().plan(|plans| plans.shift(id, self.day));
                }
            }
        }
    }

    /// The ring goes to where the one that is written is.
    fn follow(&mut self) {
        if let Some((from, to)) = self.draft.as_ref().and_then(|d| Some((d.plan.minute?, d.end()?))) {
            // By the shorter way.
            let near = |value: f32, to: f32| to + ((value - to) / DAY as f32).round() * DAY as f32;
            let to = near(self.ends[0].value, from as f32) + (to - from) as f32;
            self.ends[0].set(near(self.ends[0].value, from as f32));
            self.ends[1].set(to);
        }
    }

    // The ring.

    fn on_ring(p: [f32; 2]) -> bool {
        (FAR - WIDE - 6.0..FAR + 10.0).contains(&away(p))
    }

    /// The arc under a point.
    fn arc(&self, p: [f32; 2]) -> Option<&Arc> {
        let at = minute(p) / DAY as f32;
        self.arcs.iter().rev().find(|a| a.lane < 2.5 && Self::on_ring(p) && (at - a.from).rem_euclid(1.0) <= a.to - a.from)
    }

    fn take(&mut self, shell: &Shell, p: [f32; 2]) -> bool {
        if self.all || self.bare() || !Self::on_ring(p) {
            return false;
        }
        let at = minute(p);
        if self.page == Page::What {
            self.page = Page::When;
            self.appear();
        }
        if let Some(draft) = self.draft.as_ref().filter(|d| d.plan.kind != Kind::Birthday) {
            let Some((from, long)) = draft.plan.minute.map(|m| (m, draft.plan.long)) else {
                self.drag = Some(Drag::Draw(snapped(at)));
                self.drawn(at);
                return true;
            };
            // The way along the ring, in pixels.
            let far = |to: i32| {
                let off = (at - to as f32).rem_euclid(DAY as f32);
                off.min(DAY as f32 - off) / DAY as f32 * std::f32::consts::TAU * FAR
            };
            let past = onward(from, at as i32);
            self.drag = Some(match () {
                () if draft.plan.kind == Kind::Todo => Drag::Whole(0),
                () if far(from + long) < 13.0 => Drag::To,
                () if far(from) < 13.0 => Drag::From,
                () if past <= long => Drag::Whole(past),
                () => Drag::Whole(0),
            });
            self.drawn(at);
            return true;
        }
        if self.draft.is_some() {
            return false;
        }
        if let Some(arc) = self.arc(p) {
            if let Some(plan) = &arc.plan {
                self.show(shell, &plan.id, plan.day);
            } else if let Some(link) = arc.event.call.clone() {
                crate::system::apps::start(&["xdg-open".into(), link], None);
                shell.panels.borrow_mut().close();
            }
            return true;
        }
        self.begin(Kind::Event);
        // It grows from where the hand came down.
        let from = snapped(at);
        self.ends[0].jump(from as f32);
        self.ends[1].jump(from as f32);
        self.drag = Some(Drag::Draw(from));
        self.fresh = true;
        self.drawn(at);
        true
    }

    /// The hand is at this minute.
    fn drawn(&mut self, at: f32) {
        let (Some(drag), Some(draft)) = (self.drag, &mut self.draft) else { return };
        let to = snapped(at);
        let todo = draft.plan.kind == Kind::Todo;
        draft.when(|plan| {
            plan.days = 1;
            let from = plan.minute.unwrap_or(to);
            match drag {
                Drag::Draw(begin) => {
                    plan.minute = Some(if todo { to } else { begin });
                    // A touch is an hour. The hand may go either way.
                    let long = onward(begin, to);
                    if long > DAY - 3 * 60 {
                        (plan.minute, plan.long) = (Some(to), DAY - long);
                    } else {
                        plan.long = if long == 0 { 60 } else { long };
                    }
                    if todo {
                        plan.long = 0;
                    }
                }
                Drag::From => {
                    let end = from + plan.long;
                    let long = onward(to, end.rem_euclid(DAY));
                    if long >= SNAP {
                        (plan.minute, plan.long) = (Some(to), long);
                    }
                }
                Drag::To => {
                    let long = onward(from, to);
                    plan.long = if plan.long > 0 && long == 0 { SNAP } else { long };
                }
                Drag::Whole(past) => plan.minute = Some(snapped(at - past as f32)),
            }
        });
        draft.plain();
        self.follow();
    }

    // How it is told of.

    pub fn busy(&self) -> bool {
        self.drag.is_some() || self.knobs.iter().any(Knob::held)
    }

    pub fn typing(&self) -> bool {
        self.draft.is_some()
    }

    pub fn scrolls(&self) -> bool {
        self.draft.is_none() && self.all && self.list.scrolls()
    }

    pub fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        let mut moves = self.rise.step(dt) | self.ends[0].step(dt) | self.ends[1].step(dt);
        for knob in &mut self.knobs {
            moves |= knob.step(dt);
        }
        if let Some((.., works)) = &self.shift {
            moves |= self.toggle.step(*works, dt);
        }
        if self.pastes
            && let Some(text) = shell.panels.borrow_mut().pasted.take()
        {
            self.pastes = false;
            if let Some(draft) = &mut self.draft {
                let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                draft.field.text.insert_str(draft.field.caret, &text);
                draft.field.caret += text.len();
                draft.read(self.day);
                self.follow();
            }
            moves = true;
        }
        let holds = self.hits.pressed(Hit::Remove);
        let before = self.hold;
        self.hold = if holds { self.hold + dt.min(0.1) / HOLD } else { (self.hold - dt * 5.0).max(0.0) };
        if holds && self.hold >= 1.0 {
            if let Some(id) = self.draft.as_ref().and_then(|d| d.id.clone()) {
                shell.agenda.borrow_mut().plan(|plans| plans.remove(&id));
            }
            self.hits.let_go();
            self.close(shell);
        }
        // The one that is written is alive on the ring.
        moves || holds || self.hold != before || self.draft.is_some()
    }

    pub fn deadline(&self) -> Option<Instant> {
        let past = Timestamp::now().as_millisecond().rem_euclid(60_000) as u64;
        let minute = Instant::now() + Duration::from_millis(60_010 - past);
        let blink = self.draft.as_ref().and_then(|d| d.field.deadline(true));
        Some(blink.map_or(minute, |blink| blink.min(minute)))
    }

    pub fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        let Some(draft) = &mut self.draft else {
            // Nothing is written, so it can only be a picture.
            let pastes = shortcut(key, 'v');
            if pastes {
                vision::take(shell, Source::Clipboard);
            }
            return pastes;
        };
        if key.sym == Keysym::Escape {
            return self.close(shell);
        }
        if matches!(key.sym, Keysym::Tab | Keysym::ISO_Left_Tab) {
            return false;
        }
        if shortcut(key, 'v') {
            self.pastes = true;
            shell.panels.borrow_mut().awaits = true;
            super::memo::fetch(shell);
            return true;
        }
        let digit = key.text.as_deref().is_some_and(|text| text.len() == 1 && text.as_bytes()[0].is_ascii_digit());
        if self.page == Page::More && (digit || !self.own.text.is_empty()) {
            // `18m`, `2h` and `1d` are understood too.
            let unit = match key.text.as_deref() {
                Some("m" | "м") => Some(1),
                Some("h" | "ч") => Some(60),
                Some("d" | "д") => Some(DAY),
                _ => None,
            };
            if let Some(unit) = unit {
                self.ring_before(unit);
            } else if self.own.key(key) == Edit::Accepted {
                self.ring_before(1);
            } else {
                self.wrong = false;
                let digits: String = self.own.text.chars().filter(char::is_ascii_digit).take(4).collect();
                if digits != self.own.text {
                    self.own.set(&digits);
                }
            }
            return true;
        }
        let before = draft.field.text.clone();
        if draft.field.key(key) == Edit::Accepted {
            match self.page {
                Page::What => self.turn(shell, Page::When),
                Page::When if draft.id.is_none() => self.turn(shell, Page::Name),
                _ => self.save(shell),
            }
        } else if draft.field.text != before {
            draft.read(self.day);
            self.follow();
            // Whoever writes is at the name.
            self.turn(shell, Page::Name);
        }
        true
    }

    pub fn input(&mut self, shell: &Shell, input: Input) {
        for (i, knob) in self.turned.iter().enumerate() {
            let Some(draft) = &mut self.draft else { break };
            let now = draft.stands(*knob)[0];
            if let Some(to) = self.knobs[i].input(input, now) {
                draft.turn(*knob, to);
                draft.plain();
            }
        }
        let hit = self.hits.feed(input);
        // The choices of a picture stand where the list was.
        if self.draft.is_none()
            && (self.all || !self.photo)
            && let Some((plan, checked)) = self.list.input(shell, input)
        {
            if checked {
                shell.agenda.borrow_mut().plan(|plans| plans.done(&plan.id, !plan.done));
            } else {
                self.show(shell, &plan.id, plan.day);
            }
            return;
        }
        let at = self.hits.pointer.at;
        match input {
            Input::Press(LEFT) => {
                if let Some(p) = at {
                    self.take(shell, p);
                }
            }
            Input::Move(p) if self.drag.is_some() => self.drawn(minute(p)),
            Input::Release(LEFT) | Input::Leave if self.drag.is_some() => {
                // Drawn on a free ring, it only wants a name.
                if std::mem::take(&mut self.fresh) {
                    self.turn(shell, Page::Name);
                }
                self.drag = None;
                return;
            }
            Input::Scroll { dy, fingers } if !self.all && !self.bare() && at.is_some_and(|p| away(p) < FAR + 10.0) => {
                self.rest -= dy * if fingers { FINGER / 24.0 } else { 1.0 };
                let steps = self.rest.trunc() as i32;
                self.rest -= steps as f32;
                if let Some(draft) = self.draft.as_mut().filter(|d| d.plan.minute.is_some()) {
                    draft.plan.minute = draft.plan.minute.map(|m| (m + steps * SNAP).rem_euclid(DAY));
                    draft.plain();
                    self.follow();
                }
            }
            _ => {}
        }
        if let Some(hit) = hit {
            self.act(shell, hit);
        }
    }

    /// All that is on the ring: two at the same time share its width.
    fn gather(&mut self, shell: &Shell) -> Vec<Event> {
        let [from, to] = [midnight(self.day), midnight(tomorrow(self.day))];
        let events: Vec<Event> = shell.agenda.borrow().between(from, to).cloned().collect();
        self.shift = shell.agenda.borrow().plans.schedules(self.day).into_iter().next();
        let whole = (to - from) as f32;
        self.arcs.clear();
        let own = self.draft.as_ref().and_then(|d| d.id.clone());
        for event in events.iter().filter(|e| !e.whole) {
            if own.is_some() && event.plan.as_ref().map(|p| &p.id) == own.as_ref() {
                continue;
            }
            let begin = ((event.start - from) as f32 / whole).max(0.0);
            let end = ((event.end - from) as f32 / whole).min(1.0).max(begin + 0.007);
            let shift = event.plan.as_ref().is_some_and(|p| p.kind == Kind::Shifts);
            let mut lane = if shift { 3.0 } else { 0.0 };
            if !shift && let Some(other) = self.arcs.iter_mut().rev().find(|a| a.lane < 2.5 && a.from < end && a.to > begin) {
                if other.lane == 0.0 {
                    other.lane = 1.0;
                }
                lane = 3.0 - other.lane;
            }
            self.arcs.push(Arc { from: begin, to: end, lane, plan: event.plan.clone(), event: event.clone() });
        }
        self.arcs.truncate(ARCS - 2);
        self.focus = if self.day == today() { focus(&events, Timestamp::now().as_second()) } else { None };
        events
    }

    fn ring(&self, shell: &Shell, paint: &mut Paint) {
        let theme = &shell.theme;
        let clock = time::now();
        let is_today = self.day == today();
        let now = if is_today { (clock.hour * 60 + clock.minute) as f32 / DAY as f32 } else { -1.0 };
        let at = self.hits.pointer.at.filter(|p| self.drag.is_none() && Self::on_ring(*p));
        let near = at.map_or(-1.0, |p| snapped(minute(p)) as f32 / DAY as f32);
        let seconds = Timestamp::now().as_second();
        let mut arcs: Vec<([f32; 4], [f32; 4])> = Vec::new();
        // The time until the next one melts away.
        if let Some((event, false)) = self.focus.as_ref().filter(|_| self.draft.is_none()) {
            let whole = (midnight(tomorrow(self.day)) - midnight(self.day)) as f32;
            arcs.push(([now, (event.start - midnight(self.day)) as f32 / whole, 0.0, 3.0], agenda::colour(theme, event)));
        }
        // Only what the day is about now is bright.
        arcs.extend(self.arcs.iter().map(|a| {
            let over = a.event.end <= seconds || a.plan.as_ref().is_some_and(|p| p.done);
            let main = self.focus.as_ref().is_none_or(|(e, _)| e.start == a.event.start && e.title == a.event.title);
            let state = if over || self.draft.is_some() { 4.0 } else if main { 0.0 } else { 1.0 };
            ([a.from, a.to, a.lane, state], agenda::colour(theme, &a.event))
        }));
        if let Some(draft) = self.draft.as_ref().filter(|d| d.plan.minute.is_some()) {
            let from = self.ends[0].value / DAY as f32;
            let long = ((self.ends[1].value - self.ends[0].value) / DAY as f32).max(0.012);
            let from = from.rem_euclid(1.0);
            let tone = agenda::of(theme, draft.plan.kind);
            arcs.push(([from, from + long.min(1.0), 0.0, 2.0], tone));
        }
        arcs.resize(ARCS, ([0.0; 4], [0.0; 4]));
        let grab = if self.drag.is_some() { 1.0 } else { 0.0 };
        let far = FAR + 8.0;
        Marks::new(theme, "dial").draw(paint, [MIDDLE[0] - far, MIDDLE[1] - far, 2.0 * far, 2.0 * far], |u| {
            u.float(shell.look.drift).float(now).float(near).float(grab);
            for (arc, _) in &arcs {
                u.vec4(*arc);
            }
            for (_, tone) in &arcs {
                u.vec4(*tone);
            }
        });
        // The hours are told when there is something to draw.
        let few = self.draft.is_none() && at.is_none();
        for (hour, at) in [("0", 0.0_f32), ("6", 0.25), ("12", 0.5), ("18", 0.75)].into_iter().filter(|(_, at)| !few || self.focus.is_none() && (*at == 0.0 || *at == 0.5)) {
            let turn = at * std::f32::consts::TAU;
            let far = FAR - WIDE - 18.0;
            let [x, y] = [MIDDLE[0] - turn.sin() * far, MIDDLE[1] + turn.cos() * far];
            paint.centered(hour, Font::mono(SMALL), [x - 14.0, y - 10.0, 28.0, 20.0], if few { theme.edge() } else { theme.dull() });
        }
    }

    /// The words in the middle: the hours of what is under the hand, or the day.
    fn middle(&mut self, shell: &Shell, paint: &mut Paint) {
        let theme = &shell.theme;
        let clock = time::now();
        let over = self.hits.pointer.at.and_then(|p| self.arc(p)).filter(|_| self.draft.is_none());
        let (big, small, tone) = if let Some(draft) = &self.draft {
            let plan = &draft.plan;
            match plan.minute {
                Some(from) if plan.long > 0 => (phrase::hour(from), format!("to {}, {}", phrase::hour(from + plan.long), long_told(plan.long)), theme.accent),
                Some(from) => (phrase::hour(from), "one moment".into(), theme.accent),
                None if plan.day.is_none() => ("some".into(), "day".into(), theme.text),
                None if plan.kind == Kind::Birthday => (plan.day.map_or(String::new(), |d| d.day().to_string()), plan.day.map_or(String::new(), |d| time::MONTHS[d.month() as usize - 1].to_lowercase()), agenda::of(theme, plan.kind)),
                None if plan.days > 1 => (format!("{}", plan.days), "days".into(), theme.accent),
                None => ("all".into(), "day".into(), theme.accent),
            }
        } else if let Some(arc) = over {
            let title = arc.event.title.replace('\n', " ");
            ({ let t = time::at(arc.event.start); format!("{:02}:{:02}", t.hour, t.minute) }, title, agenda::colour(theme, &arc.event))
        } else if let Some(p) = self.hits.pointer.at.filter(|p| Self::on_ring(*p)) {
            (phrase::hour(snapped(minute(p))), "draw here".into(), theme.dull())
        } else if let Some((event, on)) = self.focus.clone() {
            return self.next(shell, paint, &event, on);
        } else if self.day == today() {
            (format!("{:02}:{:02}", clock.hour, clock.minute), "free".into(), theme.text)
        } else {
            (self.day.day().to_string(), time::WEEKDAYS[self.day.weekday().to_monday_zero_offset() as usize].to_lowercase(), theme.text)
        };
        let half = FAR - WIDE - 28.0;
        let rect = [MIDDLE[0] - half, MIDDLE[1] - 34.0, 2.0 * half, 68.0];
        if self.draft.is_some() {
            if inside(rect, self.hits.pointer.at.unwrap_or([-1.0; 2])) {
                agenda::lit(paint, theme, rect);
            }
            self.hits.rects.push((Hit::Middle, rect));
        }
        paint.centered(&big, Font::mono(23.0), [rect[0], rect[1] + 2.0, rect[2], 42.0], tone);
        let small = paint.elided(&small, Font::mono(SMALL), 2.0 * half + 14.0);
        paint.centered(&small, Font::mono(SMALL), [rect[0], rect[1] + 42.0, rect[2], 20.0], theme.dull());
    }

    /// How long it still is until the next one, or until the end of this one. Its name is the first
    /// line under the ring, where there is room for it.
    fn next(&mut self, shell: &Shell, paint: &mut Paint, event: &Event, on: bool) {
        let theme = &shell.theme;
        let now = Timestamp::now().as_second();
        let clock = |at: i64| {
            let t = time::at(at);
            format!("{:02}:{:02}", t.hour, t.minute)
        };
        let left = left_told(if on { event.end } else { event.start } - now);
        let (big, small) = if on { (left, format!("left, to {}", clock(event.end))) } else { (format!("in {left}"), format!("at {}", clock(event.start))) };
        let half = FAR - WIDE - 8.0;
        let rect = [MIDDLE[0] - half, MIDDLE[1] - 32.0, 2.0 * half, 64.0];
        if event.plan.is_some() {
            self.hits.rects.push((Hit::Middle, rect));
            if self.hits.under() == Some(Hit::Middle) {
                agenda::lit(paint, theme, rect);
            }
        }
        paint.centered(&big, Font::mono(25.0), [rect[0], rect[1] + 2.0, rect[2], 38.0], agenda::colour(theme, event));
        paint.centered(&small, Font::mono(SMALL), [rect[0], rect[1] + 40.0, rect[2], 20.0], theme.dull());
    }

    /// What a key without words means, while the hand is over it, or what the hand has to do now.
    pub fn told(&self) -> Option<&'static str> {
        if self.ending {
            return Some("Take the last day");
        }
        Some(match self.hits.under()? {
            Hit::New => "Add a plan",
            Hit::Photo => "From a picture",
            Hit::Save => "Save",
            Hit::Leave => "Leave",
            Hit::Remove => "Hold to delete",
            Hit::Cut => "Not on this day",
            Hit::End => "Its last day",
            _ => return None,
        })
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        let events = self.gather(shell);
        let told = self.told();
        self.hits.rects.clear();
        if !self.month {
            let name = time::WEEKDAYS[self.day.weekday().to_monday_zero_offset() as usize];
            let title = format!("{name}, {} {}", self.day.day(), &time::MONTHS[self.day.month() as usize - 1][..3]);
            words(paint, told.unwrap_or(&title), LETTERS, SIDE, 13.0, if told.is_some() { theme.accent } else { theme.text });
            rule(paint, theme, 0.0, HEAD, w, false);
        }
        let rise = ((1.0 - self.rise.value) * 26.0).round();
        if self.all && self.draft.is_none() {
            self.knobs.iter_mut().for_each(Knob::hide);
            paint.with_clip([0.0, HEAD + 2.0, w, h - HEAD - 4.0], |paint| self.whole_day(shell, paint, w, rise, events));
            return;
        }
        let bare = self.bare();
        if !bare {
            self.ring(shell, paint);
            self.middle(shell, paint);
        }
        self.corners(shell, paint, w);
        let top = if bare { HEAD + 2.0 } else { UNDER - 4.0 };
        paint.with_clip([0.0, top, w, h - top - 2.0], |paint| {
            if self.draft.is_some() {
                self.bench(shell, paint, w, rise);
            } else if self.photo {
                self.photos(shell, paint, w, rise);
            } else {
                self.rest_of(shell, paint, w, rise, events);
            }
        });
    }

    /// What is still to come or to be done, first what the ring tells of, and all else.
    fn sorted(&self, shell: &Shell, events: Vec<Event>) -> [Vec<Event>; 2] {
        let now = Timestamp::now().as_second();
        let main = self.focus.as_ref().map(|(e, _)| (e.start, e.title.clone()));
        let main = |e: &Event| main.as_ref().is_some_and(|(start, title)| *start == e.start && *title == e.title);
        let mut list: Vec<Event> = events.into_iter().filter(|e| main(e) || e.plan.as_ref().is_none_or(|p| p.kind != Kind::Shifts)).collect();
        list.sort_by_key(|e| (!main(e), !e.whole, e.start));
        if self.day == today() {
            list.extend(someday(shell));
        }
        let (open, over) = list.into_iter().partition(|e| {
            let done = e.plan.as_ref().is_some_and(|p| p.done);
            let todo = e.plan.as_ref().is_some_and(|p| p.kind == Kind::Todo);
            !(done || !todo && !e.whole && e.end < now)
        });
        [open, over]
    }

    /// A few lines under the ring, and the key that makes something new.
    fn rest_of(&mut self, shell: &Shell, paint: &mut Paint, w: f32, rise: f32, events: Vec<Event>) {
        self.turned.clear();
        self.knobs.iter_mut().for_each(Knob::hide);
        let [mut open, over] = self.sorted(shell, events);
        let more = open.len().saturating_sub(FEW) + over.len();
        open.truncate(FEW);
        let area = [0.0, UNDER + rise, w, BAR - UNDER - 6.0];
        if let Some((event, _)) = &self.focus {
            let tone = crate::ui::theme::alpha(agenda::colour(&shell.theme, event), 0.16);
            paint.rect([SIDE, area[1] - 2.0, w - 2.0 * SIDE, agenda::ROW - 2.0], tone, RADIUS);
        }
        self.list.first = self.focus.is_some();
        self.list.column = true;
        // The day itself is short, so what comes after it is seen too, as far as there is room.
        let next = agenda::after(shell, self.day, area[3] - open.len() as f32 * agenda::ROW);
        let mut days = vec![(String::new(), open)];
        days.extend(next);
        self.list.list(shell, paint, area, &days);
        if more > 0 || self.shift.is_some() {
            let text = if more > 0 { format!("{more} more") } else { "More".into() };
            self.quiet(shell, paint, &text, [SIDE, BAR + rise, 140.0, KEY]);
        }
        self.add(shell, paint, w, rise);
    }

    /// Everything that is on the day, under each other.
    fn whole_day(&mut self, shell: &Shell, paint: &mut Paint, w: f32, rise: f32, events: Vec<Event>) {
        let theme = &shell.theme;
        self.turned.clear();
        let mut top = HEAD + 10.0 + rise;
        if let Some((_, title, works)) = self.shift.clone() {
            let row = [SIDE, top, w - 2.0 * SIDE, 40.0];
            if self.hits.pointer.over(row) {
                agenda::lit(paint, theme, row);
            }
            paint.centered("work", Font::icons(20.0), [SIDE, top, agenda::CELL, 40.0], if works { theme.accent } else { theme.low });
            let told = format!("{title}, {}", if works { "a day of work" } else { "a day off" });
            let name = paint.elided(&told, Font::mono(LETTERS), w - 2.0 * SIDE - 120.0);
            let tall = paint.measure("A", Font::mono(LETTERS))[1];
            paint.label(&name, Font::mono(LETTERS), SIDE + agenda::CELL + 8.0, top + (40.0 - tall) / 2.0, if works { theme.text } else { theme.dull() });
            self.toggle.draw(paint, theme, [w - SIDE - 8.0 - toggle::SIZE[0], top + 10.0], works, self.hits.pointer.pressed(row), 1.0);
            self.hits.rects.push((Hit::Shift, row));
            top += 48.0;
        }
        let now = Timestamp::now().as_second();
        let mut list: Vec<Event> = events.into_iter().filter(|e| e.plan.as_ref().is_none_or(|p| p.kind != Kind::Shifts)).collect();
        list.sort_by_key(|e| (e.plan.as_ref().is_some_and(|p| p.done) || !e.whole && e.end < now && e.start < now, !e.whole, e.start));
        let mut days = vec![(String::new(), list)];
        if self.day == today() {
            days.push(("Some day".to_owned(), someday(shell)));
            days.retain(|(_, events)| !events.is_empty());
        }
        self.list.first = false;
        self.list.list(shell, paint, [0.0, top, w, BAR - 8.0 - top], &days);
        self.quiet(shell, paint, "Back", [SIDE, BAR + rise, 140.0, KEY]);
        self.add(shell, paint, w, rise);
    }

    /// The key that does not ask for the eye.
    fn quiet(&mut self, shell: &Shell, paint: &mut Paint, text: &str, rect: [f32; 4]) {
        let theme = &shell.theme;
        self.hits.rects.push((Hit::All, rect));
        let over = self.hits.under() == Some(Hit::All);
        if over {
            agenda::lit(paint, theme, rect);
        }
        let icon = if self.all { "arrow_back" } else { "expand_more" };
        paint.centered(icon, Font::icons(20.0), [rect[0], rect[1], agenda::CELL, rect[3]], theme.dull());
        let tall = paint.measure("A", Font::mono(LETTERS))[1];
        paint.label(text, Font::mono(LETTERS), rect[0] + agenda::CELL + 8.0, rect[1] + (rect[3] - tall) / 2.0, if over { theme.text } else { theme.dull() });
    }

    fn add(&mut self, shell: &Shell, paint: &mut Paint, w: f32, rise: f32) {
        let mut add = Button::icon("add");
        add.active = true;
        add.tone = Some(shell.theme.accent);
        self.hits.button(shell, paint, add, Hit::New, [w - SIDE - 84.0, BAR + rise, 84.0, KEY], true);
        let busy = shell.vision.borrow().busy();
        self.hits.button(shell, paint, Button::icon(if busy { "hourglass_top" } else { "image" }), Hit::Photo, [w - SIDE - 84.0 - 54.0, BAR + rise, 46.0, KEY], !busy);
    }

    /// Where the picture is that plans are read from.
    fn photos(&mut self, shell: &Shell, paint: &mut Paint, w: f32, rise: f32) {
        let theme = &shell.theme;
        self.turned.clear();
        self.knobs.iter_mut().for_each(Knob::hide);
        let tall = paint.measure("A", Font::mono(LETTERS))[1];
        for (i, (icon, name)) in PHOTOS.into_iter().enumerate() {
            let rect = [SIDE, UNDER + rise + 2.0 + i as f32 * 48.0, w - 2.0 * SIDE, 42.0];
            self.hits.button(shell, paint, Button::words(""), Hit::From(i), rect, true);
            let pressed = self.hits.pressed(Hit::From(i));
            paint.centered(icon, Font::icons(20.0), [rect[0] + 8.0, rect[1], 32.0, rect[3]], if pressed { theme.surface } else { theme.accent });
            paint.label(name, Font::mono(LETTERS), rect[0] + 50.0, rect[1] + (rect[3] - tall) / 2.0, if pressed { theme.surface } else { theme.text });
        }
        self.hits.button(shell, paint, Button::icon("close"), Hit::Photo, [SIDE, BAR + rise, 46.0, KEY], true);
        let hint = Font::mono(SMALL);
        paint.label("A poster, a ticket, a chat", hint, SIDE + 60.0, BAR + rise + 12.0, theme.dull());
    }

    /// The question that is asked now, and the keys to go on and back.
    fn bench(&mut self, shell: &Shell, paint: &mut Paint, w: f32, rise: f32) {
        let Some(draft) = &self.draft else { return };
        self.turned = draft.turned(self.page);
        for knob in self.knobs.iter_mut().skip(self.turned.len()) {
            knob.hide();
        }
        let top = UNDER + rise;
        match self.page {
            Page::What => self.what(shell, paint, w, top),
            Page::When => self.when(shell, paint, w, top),
            Page::Name => self.name(shell, paint, w, top),
            Page::More => self.more(shell, paint, w, rise),
        }
        self.bar(shell, paint, w, rise);
    }

    fn what(&mut self, shell: &Shell, paint: &mut Paint, w: f32, top: f32) {
        let theme = &shell.theme;
        let kind = self.draft.as_ref().map(|d| (d.plan.kind, d.id.is_some()));
        let one = [(w - 2.0 * SIDE - 10.0) / 2.0, 66.0];
        for (i, (of, icon, name)) in KINDS.into_iter().enumerate() {
            let rect = [SIDE + (i % 2) as f32 * (one[0] + 10.0), top + 2.0 + (i / 2) as f32 * (one[1] + 10.0), one[0], one[1]];
            self.hits.button(shell, paint, Button::words(""), Hit::Kind(i), rect, true);
            let pressed = self.hits.pressed(Hit::Kind(i));
            let tone = |tone| if pressed { theme.surface } else { tone };
            paint.centered(icon, Font::icons(26.0), [rect[0] + 12.0, rect[1], 32.0, rect[3]], tone(agenda::of(theme, of)));
            let tall = paint.measure("A", Font::mono(LETTERS))[1];
            // What an old one is already stands out.
            let own = kind == Some((of, true));
            paint.label(name, Font::mono(LETTERS), rect[0] + 56.0, rect[1] + (rect[3] - tall) / 2.0, tone(if own { theme.accent } else { theme.text }));
        }
    }

    fn when(&mut self, shell: &Shell, paint: &mut Paint, w: f32, top: f32) {
        let theme = &shell.theme;
        let Some(draft) = &self.draft else { return };
        let (kind, stood) = (draft.plan.kind, draft.stood());
        let choices: &[(When, &str)] = match kind {
            Kind::Event => &[(When::Hour, "Hours"), (When::Whole, "All day")],
            Kind::Todo => &[(When::Hour, "Hour"), (When::Whole, "All day"), (When::Some, "Some day")],
            _ => return self.turn_knobs(shell, paint, w, top + 6.0),
        };
        let one = (w - 2.0 * SIDE + 8.0) / choices.len() as f32 - 8.0;
        for (i, (when, name)) in choices.iter().enumerate() {
            let mut button = Button::words(name);
            button.active = stood == *when;
            button.tone = Some(theme.accent);
            self.hits.button(shell, paint, button, Hit::When(*when), [SIDE + i as f32 * (one + 8.0), top + 2.0, one, 46.0], true);
        }
        let hint = match stood {
            When::Some => "It waits until there is time",
            _ if kind == Kind::Todo => "Touch the hour on the ring",
            _ => "Draw the hours on the ring",
        };
        paint.centered(hint, Font::mono(SMALL), [SIDE, top + 62.0, w - 2.0 * SIDE, 24.0], theme.dull());
        if self.month && stood != When::Some {
            paint.centered("and take a day above", Font::mono(SMALL), [SIDE, top + 84.0, w - 2.0 * SIDE, 24.0], theme.dull());
        }
    }

    /// The name, and in words what was chosen; each line leads back to where it is changed.
    fn name(&mut self, shell: &Shell, paint: &mut Paint, w: f32, top: f32) {
        let theme = &shell.theme;
        let wide = w - 2.0 * SIDE;
        let Some(draft) = &mut self.draft else { return };
        let kind = KINDS.iter().position(|(k, ..)| *k == draft.plan.kind).unwrap_or(0);
        let line = [SIDE + 50.0, top + 2.0, wide - 50.0, 42.0];
        paint.outline(line, theme.field(), if draft.wanted { theme.error } else { theme.accent }, 1.0, RADIUS);
        draft.field.draw(paint, theme, [line[0] + 12.0, line[1], line[2] - 24.0, line[3]], 1.0, "What is it?", true);
        let rows = [(Page::When, "schedule", draft.when_told()), (Page::More, "notifications", draft.more_told())];
        let more = draft.plan.day.is_some();
        self.hits.rects.push((Hit::Line, line));
        self.hits.button(shell, paint, Button::words(""), Hit::Go(Page::What), [SIDE, line[1], 42.0, line[3]], true);
        paint.centered(KINDS[kind].1, Font::icons(22.0), [SIDE, line[1], 42.0, line[3]], agenda::of(theme, KINDS[kind].0));
        for (i, (page, icon, text)) in rows.into_iter().enumerate().take(if more { 2 } else { 1 }) {
            let row = [SIDE, top + 54.0 + i as f32 * 46.0, wide, 42.0];
            self.hits.rects.push((Hit::Go(page), row));
            if self.hits.under() == Some(Hit::Go(page)) {
                agenda::lit(paint, theme, row);
            }
            paint.centered(icon, Font::icons(20.0), [row[0], row[1], 42.0, row[3]], theme.dull());
            let text = paint.elided(&text, Font::mono(LETTERS), wide - 86.0);
            let tall = paint.measure("A", Font::mono(LETTERS))[1];
            paint.label(&text, Font::mono(LETTERS), row[0] + 50.0, row[1] + (row[3] - tall) / 2.0, theme.text);
            paint.centered("chevron_right", Font::icons(20.0), [row[0] + wide - 30.0, row[1], 26.0, row[3]], theme.edge());
        }
    }

    /// How often it comes, and any number of reminders.
    fn more(&mut self, shell: &Shell, paint: &mut Paint, w: f32, rise: f32) {
        let theme = &shell.theme;
        let Some(draft) = &self.draft else { return };
        let (kind, repeat, timed) = (draft.plan.kind, draft.plan.repeat, draft.plan.minute.is_some());
        let bells = draft.plan.remind.clone();
        let wide = w - 2.0 * SIDE;
        let tone = agenda::of(theme, kind);
        let small = Font::mono(SMALL);
        let mut top = HEAD + 12.0 + rise;
        // The keys of the last day and of the scissors stand above.
        if kind == Kind::Shifts && self.month || kind == Kind::Event && repeat != Repeat::Never {
            top += 48.0;
        }
        if kind == Kind::Event {
            paint.label("Comes again", small, SIDE, top, theme.dull());
            top += 22.0;
            let one = (wide + 6.0) / AGAIN.len() as f32 - 6.0;
            for (i, (each, name)) in AGAIN.iter().enumerate() {
                let mut button = Button::words(name);
                (button.active, button.tone) = (*each == repeat, Some(tone));
                self.hits.button(shell, paint, button, Hit::Again(i), [SIDE + i as f32 * (one + 6.0), top, one, 36.0], true);
            }
            top += 50.0;
        }
        paint.label("Reminders", small, SIDE, top, theme.dull());
        top += 22.0;
        let one = (wide + 6.0) / 4.0 - 6.0;
        let line = [SIDE, top, one, 36.0];
        paint.outline(line, theme.field(), if self.wrong { theme.error } else { theme.accent }, 1.0, RADIUS);
        self.own.draw(paint, theme, [line[0] + 8.0, line[1], line[2] - 16.0, line[3]], 1.0, "", true);
        self.hits.rects.push((Hit::Own, line));
        for (i, (unit, name)) in UNITS.iter().enumerate() {
            let rect = [SIDE + (i + 1) as f32 * (one + 6.0), top, one, 36.0];
            self.hits.button(shell, paint, Button::words(name), Hit::Unit(*unit), rect, true);
        }
        top += 48.0;
        if bells.is_empty() {
            paint.label("None yet", small, SIDE, top + 8.0, theme.dull());
        }
        // Five lines have room, and more of them stand side by side.
        let columns = bells.len().div_ceil(5).max(1);
        let one = (wide + 6.0) / columns as f32 - 6.0;
        let tall = paint.measure("A", Font::mono(LETTERS))[1];
        for (i, before) in bells.iter().enumerate() {
            let row = [SIDE + (i % columns) as f32 * (one + 6.0), top + (i / columns) as f32 * 36.0, one, 34.0];
            self.hits.rects.push((Hit::Bell(*before), row));
            let over = self.hits.under() == Some(Hit::Bell(*before));
            if over {
                agenda::lit(paint, theme, row);
            }
            let mut name = bell_told(*before, timed);
            if columns == 1 && *before > 0 {
                name.push_str(" before");
            }
            let mut left = row[0] + 4.0;
            if columns < 3 {
                paint.centered("notifications", Font::icons(18.0), [left, row[1], 24.0, row[3]], tone);
                left += 32.0;
            }
            paint.label(&name, if columns < 4 { Font::mono(LETTERS) } else { small }, left, row[1] + (row[3] - tall) / 2.0, theme.text);
            paint.centered("close", Font::icons(if columns < 3 { 18.0 } else { 13.0 }), [row[0] + one - if columns < 3 { 28.0 } else { 14.0 }, row[1], if columns < 3 { 24.0 } else { 14.0 }, row[3]], if over { theme.error } else { theme.dull() });
        }
    }

    fn turn_knobs(&mut self, shell: &Shell, paint: &mut Paint, w: f32, top: f32) {
        let theme = &shell.theme;
        let Some(draft) = &self.draft else { return };
        let side = 104.0;
        let one = (w - 2.0 * SIDE) / self.turned.len().max(1) as f32;
        for (i, knob) in self.turned.iter().enumerate() {
            let left = SIDE + one * i as f32;
            let (icon, told) = draft.told(*knob);
            let rect = [(left + (one - side) / 2.0).round(), top, side, side];
            self.knobs[i].draw(paint, theme, rect, draft.stands(*knob), agenda::of(theme, draft.plan.kind), shell.look.drift);
            let width = paint.measure(&told, Font::mono(LETTERS))[0] + 26.0;
            let x = left + (one - width) / 2.0;
            let tall = paint.measure("A", Font::mono(LETTERS))[1];
            paint.centered(icon, Font::icons(18.0), [x, top + side + 4.0, 20.0, 24.0], theme.dull());
            paint.label(&told, Font::mono(LETTERS), x + 26.0, top + side + 4.0 + (24.0 - tall) / 2.0, theme.text);
        }
    }

    fn bar(&mut self, shell: &Shell, paint: &mut Paint, w: f32, rise: f32) {
        let theme = &shell.theme;
        let Some(old) = self.draft.as_ref().map(|d| d.id.is_some()) else { return };
        let y = BAR + rise;
        self.hits.button(shell, paint, Button::icon("close"), Hit::Leave, [SIDE, y, 46.0, KEY], true);
        let back = match self.page {
            Page::What if !old => None,
            Page::What | Page::More => Some(Page::Name),
            Page::When if old => Some(Page::Name),
            Page::When => Some(Page::What),
            Page::Name if old => None,
            Page::Name => Some(Page::When),
        };
        let second = [SIDE + 54.0, y, 46.0, KEY];
        if let Some(page) = back {
            self.hits.button(shell, paint, Button::icon("arrow_back"), Hit::Go(page), second, true);
        } else if old {
            self.hits.button(shell, paint, Button::icon("delete"), Hit::Remove, second, true);
            // It fills up while it is held.
            let full = (KEY * self.hold.min(1.0)).round();
            paint.with_clip([second[0], second[1] + KEY - full, second[2], full], |paint| {
                paint.rect(second, theme.error, RADIUS);
                paint.centered("delete", Font::icons(20.0), second, theme.surface);
            });
        }
        // How many questions are left.
        if !old {
            let at = match self.page {
                Page::What => 0,
                Page::When => 1,
                _ => 2,
            };
            for i in 0..3 {
                let size = if i == at { 8.0 } else { 6.0 };
                let x = w / 2.0 + 8.0 + (i as f32 - 1.0) * 18.0;
                paint.rect([x - size / 2.0, y + (KEY - size) / 2.0, size, size], if i <= at { theme.accent } else { theme.low }, size / 2.0);
            }
        }
        let (icon, hit) = match self.page {
            Page::What if !old => return,
            Page::When if !old => ("arrow_forward", Hit::Go(Page::Name)),
            _ => ("check", Hit::Save),
        };
        let mut go = Button::icon(icon);
        go.active = true;
        go.tone = Some(theme.accent);
        self.hits.button(shell, paint, go, hit, [w - SIDE - 84.0, y, 84.0, KEY], true);
    }

    /// The keys beside the ring: the last day, and not on this day.
    fn corners(&mut self, shell: &Shell, paint: &mut Paint, w: f32) {
        let Some(draft) = self.draft.as_ref().filter(|_| self.page == Page::More || self.ending) else { return };
        let (kind, comes, old) = (draft.plan.kind, draft.plan.repeat != Repeat::Never, draft.id.is_some());
        if self.month && (kind == Kind::Shifts || comes && kind == Kind::Event) {
            let mut button = Button::icon("flag");
            button.active = self.ending || draft.plan.last.is_some();
            let last = draft.plan.last.map(|d| format!("{:02}.{:02}", d.day(), d.month()));
            let rect = [SIDE, HEAD + 12.0, KEY + 2.0, KEY];
            self.hits.button(shell, paint, button, Hit::End, rect, true);
            if let Some(last) = last {
                paint.label(&last, Font::mono(SMALL), rect[0], rect[1] + KEY + 4.0, shell.theme.dull());
            }
        }
        if old && comes && kind == Kind::Event {
            self.hits.button(shell, paint, Button::icon("content_cut"), Hit::Cut, [w - SIDE - KEY - 2.0, HEAD + 12.0, KEY + 2.0, KEY], true);
        }
    }
}

/// Things to do without a day.
fn someday(shell: &Shell) -> Vec<Event> {
    let mut some = shell.agenda.borrow().plans.someday(today());
    some.sort_by_key(|(_, plan)| plan.done.is_some());
    some.into_iter()
        .map(|(id, plan)| Event {
            title: plan.title,
            place: plan.place,
            call: None,
            start: 0,
            end: 0,
            whole: true,
            of: 0,
            plan: Some(Planned { id, day: today(), kind: Kind::Todo, done: plan.done.is_some() }),
        })
        .collect()
}

/// The widget of this day.
pub struct Today {
    face: Face,
    seen: Date,
}

impl Today {
    pub fn new() -> Self {
        Self { face: Face::new(), seen: today() }
    }
}

impl Part for Today {
    fn calm(&self) -> bool {
        true
    }

    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        // After midnight it is another one.
        if self.seen != today() && !self.face.writes() {
            self.seen = today();
            self.face.go(self.seen);
        }
        let moves = self.face.update(shell, dt);
        if !self.face.writes() {
            self.face.go(self.seen);
        }
        moves
    }

    fn deadline(&self) -> Option<Instant> {
        self.face.deadline()
    }

    fn busy(&self) -> bool {
        self.face.busy()
    }

    fn scrolls(&self) -> bool {
        self.face.scrolls()
    }

    fn typing(&self) -> bool {
        self.face.typing()
    }

    fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        self.face.key(shell, key)
    }

    fn escape(&mut self, shell: &Shell) -> bool {
        self.face.close(shell)
    }

    fn close(&mut self, _shell: &Shell) {
        self.face = Face::new();
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.face.input(shell, input);
        true
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        self.face.draw(shell, paint, size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face() -> Face {
        let mut face = Face::new();
        face.draft = Some(Draft { id: None, plan: Plan { day: Some(today()), ..Plan::default() }, field: Field::default(), wanted: false });
        face
    }

    fn at(face: &Face) -> (Option<i32>, i32) {
        let plan = &face.draft.as_ref().unwrap().plan;
        (plan.minute, plan.long)
    }

    #[test]
    fn noon_is_above_and_the_evening_on_the_right() {
        assert_eq!(snapped(minute([MIDDLE[0], MIDDLE[1] - 90.0])), 12 * 60);
        assert_eq!(snapped(minute([MIDDLE[0] + 90.0, MIDDLE[1]])), 18 * 60);
        assert_eq!(snapped(minute([MIDDLE[0], MIDDLE[1] + 90.0])), 0);
    }

    #[test]
    fn a_hand_draws_and_pulls_the_ends() {
        let mut face = face();
        face.drag = Some(Drag::Draw(600));
        face.drawn(600.0);
        assert_eq!(at(&face), (Some(600), 60));
        face.drawn(697.0);
        assert_eq!(at(&face), (Some(600), 90));
        // Backwards too.
        face.drawn(540.0);
        assert_eq!(at(&face), (Some(540), 60));
        face.drag = Some(Drag::To);
        face.drawn(20.0);
        assert_eq!(at(&face), (Some(540), 15 + 15 * 60));
        face.drag = Some(Drag::From);
        face.drawn(23.0 * 60.0);
        assert_eq!(at(&face), (Some(23 * 60), 75));
        face.drag = Some(Drag::Whole(30));
        face.drawn(630.0);
        assert_eq!(at(&face), (Some(600), 75));
    }

    #[test]
    fn written_hours_turn_the_ring_and_a_hand_takes_them_back() {
        let mut face = face();
        let day = face.day;
        let draft = face.draft.as_mut().unwrap();
        draft.field.set("doctor 15:00 @ Main street");
        draft.read(day);
        assert_eq!((draft.plan.title.as_str(), draft.plan.minute, draft.plan.place.as_str()), ("doctor", Some(900), "Main street"));
        draft.plan.minute = Some(960);
        draft.plain();
        assert_eq!(draft.field.text, "doctor @Main street");
        draft.read(day);
        assert_eq!(draft.plan.minute, Some(960));
    }

    #[test]
    fn any_reminders_can_be_set() {
        let mut face = face();
        face.page = Page::More;
        let draft = face.draft.as_mut().unwrap();
        draft.make(Kind::Event, today());
        draft.plan.minute = Some(900);
        draft.plan.remind.clear();
        for (number, unit) in [("7", 1), ("1", DAY), ("18", 1), ("2", 60)] {
            face.own.set(number);
            face.ring_before(unit);
            assert!(!face.wrong && face.own.text.is_empty());
        }
        let draft = face.draft.as_mut().unwrap();
        assert_eq!(draft.plan.remind, [DAY, 120, 18, 7]);
        assert!(draft.bell(18));
        assert_eq!(draft.plan.remind, [DAY, 120, 7]);
        for before in 100..200 {
            draft.bell(before);
        }
        assert_eq!(draft.plan.remind.len(), MOST);
        draft.plan.remind = vec![DAY];
        face.own.set("61");
        face.ring_before(DAY);
        assert!(face.wrong && face.own.text == "61");
        face.own.set("0");
        face.ring_before(1);
        assert_eq!(face.draft.as_ref().unwrap().plan.remind, [DAY, 0]);
        assert_eq!([0, 7, 120, DAY, 14 * DAY].map(|b| bell_told(b, true)), ["At start", "7 min", "2 h", "1 day", "2 weeks"]);
    }

    #[test]
    fn every_knob_goes_where_it_is_turned() {
        let mut face = face();
        let draft = face.draft.as_mut().unwrap();
        for kind in [Kind::Event, Kind::Todo, Kind::Birthday, Kind::Shifts] {
            draft.make(kind, today());
            for knob in draft.turned(Page::When) {
                let [_, count] = draft.stands(knob);
                for to in (0..count.min(60)).rev() {
                    draft.turn(knob, to);
                    assert_eq!(draft.stands(knob)[0], to, "{kind:?} {knob:?}");
                }
            }
        }
    }

    #[test]
    fn the_day_is_about_what_is_on_or_next() {
        let event = |title: &str, start: i64, end: i64, kind: Kind| Event {
            title: title.into(),
            place: String::new(),
            call: None,
            start,
            end,
            whole: false,
            of: 0,
            plan: Some(Planned { id: title.into(), day: today(), kind, done: false }),
        };
        let day = [event("work", 100, 900, Kind::Shifts), event("doctor", 300, 400, Kind::Event), event("gym", 600, 700, Kind::Event)];
        let told = |now| focus(&day, now).map(|(e, on)| (e.title, on));
        assert_eq!(told(0), Some(("work".into(), false)));
        assert_eq!(told(200), Some(("doctor".into(), false)));
        assert_eq!(told(350), Some(("doctor".into(), true)));
        assert_eq!(told(500), Some(("gym".into(), false)));
        assert_eq!(told(800), Some(("work".into(), true)));
        assert_eq!(told(900), None);
    }

    #[test]
    fn an_hour_is_taken_away_and_given_back() {
        let mut face = face();
        let draft = face.draft.as_mut().unwrap();
        draft.make(Kind::Todo, today());
        for when in [When::Hour, When::Whole, When::Some, When::Hour] {
            draft.set(when, today());
            assert_eq!(draft.stood(), when);
        }
        assert_eq!((draft.plan.minute, draft.plan.long), (Some(720), 0));
    }
}
