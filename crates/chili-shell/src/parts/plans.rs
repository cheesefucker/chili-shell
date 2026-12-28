//! A day: a ring of its hours, where a plan is made by drawing it, and what else is on it. It is the
//! right side of the calendar, and the widget "Today".

use std::time::{Duration, Instant};

use chili_gfx::Pass;
use chili_ipc::{Request, Visibility};
use jiff::{Timestamp, civil::Date};

use super::{
    Part,
    agenda::{self, Listing, midnight, today, tomorrow},
    memo::Hits,
    rule, words, words_width,
};
use crate::{
    shell::Shell,
    system::{
        agenda::Event,
        phrase,
        plans::{Kind, Plan, Planned, Repeat},
        time,
    },
    ui::{
        button::Button,
        editor::shortcut,
        field::{Edit, Field},
        input::{FINGER, Input, Key, Keysym, LEFT, inside, offset},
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
pub const SIZE: [f32; 2] = [368.0, 556.0];
const DAY: i32 = 24 * 60;
/// The hand draws in quarters of an hour.
const SNAP: i32 = 15;
/// The ring: its middle, and how far its edge is from there.
const MIDDLE: [f32; 2] = [SIZE[0] / 2.0, HEAD + 126.0];
const FAR: f32 = 118.0;
/// So much of it are the hours.
const WIDE: f32 = 36.0;
/// What is under the ring begins here.
const UNDER: f32 = MIDDLE[1] + FAR + 8.0;
const KEY: f32 = 40.0;
/// How long the key that throws away has to be held.
const HOLD: f32 = 0.7;
const ARCS: usize = 14;
const KINDS: [(Kind, &str, &str); 4] =
    [(Kind::Event, "alarm", "Event"), (Kind::Todo, "check_box", "To do"), (Kind::Birthday, "cake", "Birthday"), (Kind::Shifts, "work", "Work")];
/// Reminders to choose from, with an hour and without one.
const BELLS: [&[&[i32]]; 2] = [
    &[&[], &[0], &[15], &[30], &[60], &[120], &[DAY], &[DAY, 120], &[7 * DAY, DAY]],
    &[&[], &[0], &[DAY], &[DAY, 0], &[3 * DAY], &[7 * DAY], &[7 * DAY, 0], &[14 * DAY, DAY]],
];
const AGAIN: [(Repeat, &str); 5] = [(Repeat::Never, "once"), (Repeat::Daily, "day"), (Repeat::Weekly, "week"), (Repeat::Monthly, "month"), (Repeat::Yearly, "year")];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    /// Begins one, or makes the one that is written into this.
    Kind(usize),
    /// The middle of the ring.
    Middle,
    Line,
    Save,
    Leave,
    Remove,
    /// Not on this day, though it comes again.
    Cut,
    /// The next day that is chosen is its last one.
    End,
    Shift,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Turned {
    Again,
    Bells,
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
    hits: Hits<Hit>,
    list: Listing,
    arcs: Vec<Arc>,
    draft: Option<Draft>,
    drag: Option<Drag>,
    /// The ends of the drawn one run after the hand.
    ends: [Spring; 2],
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
    /// There is a month beside it, to choose the last day there.
    pub month: bool,
    ending: bool,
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

fn told_bells(bells: &[i32]) -> String {
    match bells {
        [] => "silent".into(),
        [0] => "at start".into(),
        bells => bells.iter().map(|b| if *b == 0 { "start".into() } else { phrase::before(*b) }).collect::<Vec<_>>().join(" "),
    }
}

fn long_told(minutes: i32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, rest) => format!("{rest}m"),
        (hours, 0) => format!("{hours}h"),
        (hours, rest) => format!("{hours}h{rest:02}"),
    }
}

impl Draft {
    /// The choices of the reminders; an own one is among them.
    fn bells(&self) -> Vec<Vec<i32>> {
        let mut all: Vec<Vec<i32>> = BELLS[usize::from(self.plan.minute.is_none())].iter().map(|b| b.to_vec()).collect();
        if !all.contains(&self.plan.remind) {
            all.push(self.plan.remind.clone());
        }
        all
    }

    /// The knobs of this kind.
    fn turned(&self) -> Vec<Turned> {
        match self.plan.kind {
            Kind::Event => vec![Turned::Again, Turned::Bells],
            Kind::Birthday => vec![Turned::Year, Turned::Bells],
            Kind::Shifts => vec![Turned::On, Turned::Off, Turned::Bells],
            Kind::Todo if self.plan.day.is_some() => vec![Turned::Bells],
            Kind::Todo => Vec::new(),
        }
    }

    /// Where a knob stands, and how many positions it has.
    fn stands(&self, knob: Turned) -> [i32; 2] {
        let plan = &self.plan;
        match knob {
            Turned::Again => [AGAIN.iter().position(|(r, _)| *r == plan.repeat).unwrap_or(0) as i32, AGAIN.len() as i32],
            Turned::Bells => {
                let bells = self.bells();
                [bells.iter().position(|b| *b == plan.remind).unwrap_or(0) as i32, bells.len() as i32]
            }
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
            Turned::Again => ("repeat", AGAIN.iter().find(|(r, _)| *r == plan.repeat).map_or(String::new(), |(_, t)| (*t).to_owned())),
            Turned::Bells => (if plan.remind.is_empty() { "notifications_off" } else { "notifications" }, told_bells(&plan.remind)),
            Turned::Year => ("cake", if plan.yearless { "no year".into() } else { plan.day.map_or(String::new(), |d| d.year().to_string()) }),
            Turned::On => ("work", format!("{} on", plan.on)),
            Turned::Off => ("bedtime", format!("{} off", plan.off)),
        }
    }

    fn turn(&mut self, knob: Turned, to: i32) {
        let bells = self.bells();
        let plan = &mut self.plan;
        match knob {
            Turned::Again => {
                plan.repeat = AGAIN[to.clamp(0, 4) as usize].0;
                if plan.repeat == Repeat::Never {
                    plan.last = None;
                } else {
                    plan.days = 1;
                }
            }
            Turned::Bells => plan.remind = bells.get(to as usize).cloned().unwrap_or_default(),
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
        self.plan.place = read.place;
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
            hits: Hits::default(),
            list: Listing::default(),
            arcs: Vec::new(),
            draft: None,
            drag: None,
            ends: [end; 2],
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
        self.day = from;
        if self.draft.as_ref().is_none_or(|d| d.plan.kind != Kind::Event) {
            self.begin(shell, Kind::Event);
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

    fn begin(&mut self, shell: &Shell, kind: Kind) {
        let mut draft = Draft { id: None, plan: Plan { day: Some(self.day), ..Plan::default() }, field: Field::default(), wanted: false };
        draft.plan.remind = draft.plan.usual();
        draft.make(kind, self.day);
        self.open(draft);
        Self::keyboard(shell, Visibility::Show);
    }

    fn open(&mut self, draft: Draft) {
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

    pub fn change(&mut self, shell: &Shell, id: &str) {
        let Some(plan) = shell.agenda.borrow().plans.get(id).cloned() else { return };
        let mut draft = Draft { id: Some(id.to_owned()), plan, field: Field::default(), wanted: false };
        draft.plain();
        self.open(draft);
    }

    /// Leaves the one that is written; returns whether there was one.
    pub fn close(&mut self, shell: &Shell) -> bool {
        self.drag = None;
        let was = self.draft.take().is_some();
        if was {
            self.appear();
            Self::keyboard(shell, Visibility::Hide);
        }
        was
    }

    fn save(&mut self, shell: &Shell) {
        let Some(draft) = &mut self.draft else { return };
        if draft.plan.title.trim().is_empty() {
            draft.wanted = true;
            return;
        }
        let (id, plan) = (draft.id.clone(), draft.plan.clone());
        if let Some(day) = self.days().map(|d| d[0]) {
            self.day = day;
        }
        shell.agenda.borrow_mut().plan(|plans| plans.put(id.as_deref(), plan));
        self.close(shell);
    }

    fn act(&mut self, shell: &Shell, hit: Hit) {
        match hit {
            Hit::Kind(at) => match &mut self.draft {
                Some(draft) => {
                    draft.make(KINDS[at].0, self.day);
                    draft.plain();
                    if let (Some(from), Some(to)) = (draft.plan.minute, draft.end()) {
                        self.ends[0].set(from as f32);
                        self.ends[1].set(to as f32);
                    }
                }
                None => self.begin(shell, KINDS[at].0),
            },
            Hit::Middle => {
                let day = self.day;
                let Some(draft) = &mut self.draft else { return };
                // With an hour, for the whole day, and some day.
                draft.when(|plan| match (plan.kind, plan.minute, plan.day) {
                    (Kind::Birthday, ..) => {}
                    (_, Some(_), _) => (plan.minute, plan.long) = (None, 0),
                    (Kind::Todo, None, Some(_)) => plan.day = None,
                    (kind, ..) => {
                        plan.day = plan.day.or(Some(day));
                        plan.days = 1;
                        plan.minute = Some(12 * 60);
                        plan.long = if kind == Kind::Todo { 0 } else { 60 };
                    }
                });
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
        if !Self::on_ring(p) {
            return false;
        }
        let at = minute(p);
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
            if let Some(id) = arc.plan.as_ref().map(|p| p.id.clone()) {
                self.change(shell, &id);
            } else if let Some(link) = arc.event.call.clone() {
                crate::system::apps::start(&["xdg-open".into(), link], None);
                shell.panels.borrow_mut().close();
            }
            return true;
        }
        self.begin(shell, Kind::Event);
        // It grows from where the hand came down.
        let from = snapped(at);
        self.ends[0].jump(from as f32);
        self.ends[1].jump(from as f32);
        self.drag = Some(Drag::Draw(from));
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
        self.draft.is_none() && self.list.scrolls()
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
        let Some(draft) = &mut self.draft else { return false };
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
        let before = draft.field.text.clone();
        if draft.field.key(key) == Edit::Accepted {
            self.save(shell);
        } else if draft.field.text != before {
            draft.read(self.day);
            self.follow();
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
        if self.draft.is_none()
            && let Some((plan, checked)) = self.list.input(shell, input)
        {
            if checked {
                shell.agenda.borrow_mut().plan(|plans| plans.done(&plan.id, !plan.done));
            } else {
                self.change(shell, &plan.id);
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
            Input::Release(LEFT) | Input::Leave if self.drag.take().is_some() => return,
            Input::Scroll { dy, fingers } if at.is_some_and(|p| away(p) < FAR + 10.0) => {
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
        self.arcs.truncate(ARCS - 1);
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
        let mut arcs: Vec<([f32; 4], [f32; 4])> = self
            .arcs
            .iter()
            .map(|a| {
                let over = a.event.end <= seconds || a.plan.as_ref().is_some_and(|p| p.done) || self.draft.is_some();
                ([a.from, a.to, a.lane, if over { 1.0 } else { 0.0 }], agenda::colour(theme, &a.event))
            })
            .collect();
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
        for (hour, at) in [("0", 0.0_f32), ("6", 0.25), ("12", 0.5), ("18", 0.75)] {
            let turn = at * std::f32::consts::TAU;
            let far = FAR - WIDE - 22.0;
            let [x, y] = [MIDDLE[0] - turn.sin() * far, MIDDLE[1] + turn.cos() * far];
            paint.centered(hour, Font::mono(SMALL), [x - 14.0, y - 10.0, 28.0, 20.0], theme.dull());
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
        } else if self.day == today() {
            (format!("{:02}:{:02}", clock.hour, clock.minute), "now".into(), theme.text)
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
        paint.centered(&big, Font::mono(32.0), [rect[0], rect[1] + 2.0, rect[2], 42.0], tone);
        let small = paint.elided(&small, Font::mono(SMALL), 2.0 * half + 14.0);
        paint.centered(&small, Font::mono(SMALL), [rect[0], rect[1] + 42.0, rect[2], 20.0], theme.dull());
    }

    /// What a key means, while the hand is over it.
    fn hint(&self) -> Option<&'static str> {
        Some(match self.hits.under()? {
            Hit::Kind(at) => KINDS[at].2,
            Hit::Middle => "Hour or day",
            Hit::Save => "Save",
            Hit::Leave => "Leave",
            Hit::Remove => "Hold to delete",
            Hit::Cut => "Not on this day",
            Hit::End => "Its last day",
            Hit::Shift | Hit::Line => return None,
        })
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        let events = self.gather(shell);
        let hint = self.hint();
        self.hits.rects.clear();
        let day = self.draft.as_ref().and_then(|d| if d.plan.kind == Kind::Birthday { None } else { d.plan.day }).unwrap_or(self.day);
        let name = &time::WEEKDAYS[day.weekday().to_monday_zero_offset() as usize][..3];
        let title = format!("{name} {} {}", day.day(), &time::MONTHS[day.month() as usize - 1][..3]);
        words(paint, &title, LETTERS, SIDE, 13.0, if self.draft.is_some() { theme.accent } else { theme.text });
        let last = self.draft.as_ref().and_then(|d| d.plan.last).map(|d| format!("until {:02}.{:02}", d.day(), d.month()));
        let told = match (hint, &last) {
            _ if self.ending => "Take the last day",
            (Some(hint), _) => hint,
            (None, Some(last)) => last,
            _ if day == today() => "Today",
            _ => "",
        };
        let left = w - SIDE - words_width(paint, told, LETTERS);
        words(paint, told, LETTERS, left, 13.0, theme.dull());
        rule(paint, theme, 0.0, HEAD, w, false);
        self.ring(shell, paint);
        self.middle(shell, paint);
        self.corners(shell, paint, w);
        let rise = ((1.0 - self.rise.value) * 26.0).round();
        paint.with_clip([0.0, UNDER - 4.0, w, h - UNDER + 2.0], |paint| {
            if self.draft.is_some() {
                self.bench(shell, paint, [w, h], rise);
            } else {
                self.rest_of(shell, paint, [w, h], rise, events);
            }
        });
    }

    /// What is on the day, and the keys that make something new.
    fn rest_of(&mut self, shell: &Shell, paint: &mut Paint, [w, h]: [f32; 2], rise: f32, events: Vec<Event>) {
        let theme = &shell.theme;
        self.turned.clear();
        self.knobs.iter_mut().for_each(Knob::hide);
        let mut top = UNDER + rise;
        if let Some((_, title, works)) = self.shift.clone() {
            let row = [SIDE - 8.0, top, w - 2.0 * SIDE + 16.0, 34.0];
            if self.hits.pointer.over(row) {
                agenda::lit(paint, theme, row);
            }
            paint.centered("work", Font::icons(20.0), [SIDE, top, 22.0, 34.0], if works { theme.accent } else { theme.low });
            let name = paint.elided(&title, Font::mono(LETTERS), w - 2.0 * SIDE - 100.0);
            let tall = paint.measure("A", Font::mono(LETTERS))[1];
            paint.label(&name, Font::mono(LETTERS), SIDE + 32.0, top + (34.0 - tall) / 2.0, if works { theme.text } else { theme.dull() });
            self.toggle.draw(paint, theme, [w - SIDE - toggle::SIZE[0], top + 7.0], works, self.hits.pointer.pressed(row), 1.0);
            self.hits.rects.push((Hit::Shift, row));
            top += 38.0;
        }
        let now = Timestamp::now().as_second();
        let mut list: Vec<Event> = events.into_iter().filter(|e| e.plan.as_ref().is_none_or(|p| p.kind != Kind::Shifts)).collect();
        list.sort_by_key(|e| (e.plan.as_ref().is_some_and(|p| p.done) || !e.whole && e.end < now && e.start < now, e.start));
        let mut days = vec![(String::new(), list)];
        if self.day == today() {
            days.push(("Some day".to_owned(), someday(shell)));
            days.retain(|(_, events)| !events.is_empty());
        }
        let area = [0.0, top + 4.0, w, h - KEY - 22.0 - top];
        self.list.list(shell, paint, area, &days);
        if days.iter().all(|(_, e)| e.is_empty()) {
            paint.centered("Draw on the ring, or take a key", Font::mono(SMALL), area, theme.dull());
        }
        let one = (w - 2.0 * SIDE + 8.0) / 4.0 - 8.0;
        for (i, (_, icon, _)) in KINDS.into_iter().enumerate() {
            self.hits.button(shell, paint, Button::icon(icon), Hit::Kind(i), [SIDE + i as f32 * (one + 8.0), h - KEY - 12.0 + rise, one, KEY], true);
        }
    }

    /// The name, the knobs and the keys of the one that is written.
    fn bench(&mut self, shell: &Shell, paint: &mut Paint, [w, h]: [f32; 2], rise: f32) {
        let theme = &shell.theme;
        let Some(draft) = &mut self.draft else { return };
        let wide = w - 2.0 * SIDE;
        let line = [SIDE, UNDER + rise, wide, 38.0];
        paint.outline(line, theme.field(), if draft.wanted { theme.error } else { theme.accent }, 1.0, RADIUS);
        draft.field.draw(paint, theme, [line[0] + 12.0, line[1], wide - 24.0, line[3]], 1.0, "What, or doctor 15:00 @place", true);
        self.hits.rects.push((Hit::Line, line));
        self.turned = draft.turned();
        let side = 96.0;
        let one = wide / self.turned.len().max(1) as f32;
        for (i, knob) in self.turned.iter().enumerate() {
            let left = SIDE + one * i as f32;
            let top = line[1] + 50.0;
            let (icon, told) = draft.told(*knob);
            let rect = [(left + (one - side) / 2.0).round(), top, side, side];
            self.knobs[i].draw(paint, theme, rect, draft.stands(*knob), agenda::of(theme, draft.plan.kind), shell.look.drift);
            let width = paint.measure(&told, Font::mono(SMALL))[0] + 24.0;
            let x = left + (one - width) / 2.0;
            paint.centered(icon, Font::icons(16.0), [x, top + side + 4.0, 18.0, 20.0], theme.dull());
            paint.label(&told, Font::mono(SMALL), x + 24.0, top + side + 5.0, theme.text);
        }
        for knob in self.knobs.iter_mut().skip(self.turned.len()) {
            knob.hide();
        }
        let y = h - KEY - 12.0 + rise;
        let (kind, old) = (draft.plan.kind, draft.id.is_some());
        for (i, (of, icon, _)) in KINDS.into_iter().enumerate() {
            let mut button = Button::icon(icon);
            button.active = of == kind;
            button.tone = Some(agenda::of(theme, of));
            self.hits.button(shell, paint, button, Hit::Kind(i), [SIDE + i as f32 * 42.0, y, KEY - 2.0, KEY], true);
        }
        let mut right = w - SIDE - 52.0;
        let mut save = Button::icon("check");
        save.active = true;
        self.hits.button(shell, paint, save, Hit::Save, [right, y, 52.0, KEY], true);
        right -= 42.0;
        self.hits.button(shell, paint, Button::icon("close"), Hit::Leave, [right, y, KEY - 2.0, KEY], true);
        if old {
            right -= 42.0;
            let rect = [right, y, KEY - 2.0, KEY];
            self.hits.button(shell, paint, Button::icon("delete"), Hit::Remove, rect, true);
            // It fills up while it is held.
            let full = (KEY * self.hold.min(1.0)).round();
            paint.with_clip([rect[0], rect[1] + KEY - full, rect[2], full], |paint| {
                paint.rect(rect, theme.error, RADIUS);
                paint.centered("delete", Font::icons(20.0), rect, theme.surface);
            });
        }
    }

    /// The keys beside the ring.
    fn corners(&mut self, shell: &Shell, paint: &mut Paint, w: f32) {
        let Some(draft) = &self.draft else { return };
        let (kind, comes, old) = (draft.plan.kind, draft.plan.repeat != Repeat::Never, draft.id.is_some());
        if self.month && (kind == Kind::Shifts || comes && kind == Kind::Event) {
            let mut button = Button::icon("flag");
            button.active = self.ending || draft.plan.last.is_some();
            self.hits.button(shell, paint, button, Hit::End, [SIDE, HEAD + 12.0, KEY - 2.0, KEY - 4.0], true);
        }
        if old && comes && kind == Kind::Event {
            self.hits.button(shell, paint, Button::icon("content_cut"), Hit::Cut, [w - SIDE - KEY + 2.0, HEAD + 12.0, KEY - 2.0, KEY - 4.0], true);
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

/// The input for a face that is drawn at this point.
pub fn moved(input: Input, x: f32) -> Input {
    offset(input, x, 0.0)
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
    fn every_knob_goes_where_it_is_turned() {
        let mut face = face();
        let draft = face.draft.as_mut().unwrap();
        for kind in [Kind::Event, Kind::Todo, Kind::Birthday, Kind::Shifts] {
            draft.make(kind, today());
            for knob in draft.turned() {
                let [_, count] = draft.stands(knob);
                for to in (0..count.min(60)).rev() {
                    draft.turn(knob, to);
                    assert_eq!(draft.stands(knob)[0], to, "{kind:?} {knob:?}");
                }
            }
        }
    }
}
