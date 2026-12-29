//! A week, and under it the ring of the day that is chosen. The week unfolds into its month, which
//! is turned by a roller; a pull over the days makes a plan of all of them.

use chili_gfx::Pass;
use jiff::{ToSpan, civil::Date};

use super::{
    Part,
    agenda::{self, today},
    plans::{self, Face},
    rule, words,
};
use crate::{
    shell::Shell,
    system::{plans::Kind, time},
    ui::{
        button::Button,
        input::{FINGER, Input, Key, LEFT, Pointer, Stroke, inside, offset},
        knob::Roller,
        leaf::Leaf,
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{Color, LETTERS, RADIUS},
    },
};

const WIDE: f32 = plans::SIZE[0];
const HEAD: f32 = 46.0;
/// The first line of days, and what is under the week.
const TOP: f32 = 74.0;
const WEEK: f32 = TOP + 58.0;
/// What is under the month.
const MONTH: f32 = TOP + 6.0 * STEP[1] + 52.0;
pub const SIZE: [f32; 2] = [WIDE, WEEK - HEAD + plans::SIZE[1]];
const STEP: [f32; 2] = [48.0, 56.0];
const CELL: [f32; 2] = [44.0, 52.0];
/// So far two fingers go for a page, and so long a wheel waits between two.
const SWIPE: f32 = 180.0;
const SPIN: std::time::Duration = std::time::Duration::from_millis(140);
const ROLLER: [f32; 4] = [18.0, TOP + 6.0 * STEP[1] + 8.0, WIDE - 36.0, 32.0];

/// Days since 1970-01-01 of a date of the Gregorian calendar.
pub fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Monday is 0.
fn weekday(year: i32, month: u32, day: u32) -> u32 {
    ((days_from_civil(year, month, day) + 3).rem_euclid(7)) as u32
}

/// Months since the year 0, January being 0.
fn index(year: i32, month: u32) -> i32 {
    year * 12 + month as i32 - 1
}

/// The place of a day among the six weeks of a month.
fn cell(i: usize) -> [f32; 4] {
    [18.0 + (i % 7) as f32 * STEP[0], TOP + (i / 7) as f32 * STEP[1], CELL[0], CELL[1]]
}

/// The month of a day, and its place there.
fn place(day: Date) -> (i32, usize) {
    let (year, month) = (i32::from(day.year()), day.month() as u32);
    (index(year, month), (weekday(year, month, 1) + day.day() as u32 - 1) as usize)
}

pub struct Calendar {
    pointer: Pointer,
    at: i32,
    /// The pages are counted from this month: a spring cannot rest among numbers as large as `at`.
    base: i32,
    leaf: Leaf,
    roller: Roller,
    /// Seconds since a month came in, for the days to pop up one by one.
    wave: f32,
    /// Back to this day.
    home: [f32; 4],
    /// Folded it is a week, and unfolded a month.
    open: bool,
    fold: Spring,
    /// The frame of the chosen day jumps from one to another.
    frame: [Spring; 2],
    face: Face,
    /// The month was unfolded to choose a day for the one that is written.
    asks: bool,
    /// The day that the hand went down on, and the one it is over now.
    pull: Option<[Date; 2]>,
    /// The first day of the one that is written, as it was seen.
    written: Option<Date>,
    rest: f32,
    /// When the wheel turned a page; one that spins on does not run through the year.
    spun: Option<std::time::Instant>,
}

/// The key that unfolds the month.
const FOLD: [f32; 4] = [WIDE - 18.0 - 38.0, 7.0, 38.0, 32.0];

/// What a month shows of a day: whether something is there, and whether it is worked.
#[derive(Clone, Default)]
struct Marked {
    tone: Option<Color>,
    work: bool,
}

impl Calendar {
    pub fn new() -> Self {
        let (at, i) = place(today());
        let [x, y, ..] = cell(i);
        let mut face = Face::new();
        face.month = true;
        let frame = |to| Spring::new(to, 480.0, 28.0).precision(0.05);
        Self {
            pointer: Pointer::default(),
            at,
            base: at,
            leaf: Leaf::new(0, 260.0),
            roller: Roller::default(),
            wave: 0.0,
            home: [0.0; 4],
            open: false,
            fold: Spring::new(0.0, 230.0, 26.0).precision(0.001),
            frame: [frame(x), frame(y)],
            face,
            asks: false,
            pull: None,
            written: None,
            rest: 0.0,
            spun: None,
        }
    }

    fn turn(&mut self, to: i32) {
        // The years of a date have an end.
        let to = to.clamp(index(1900, 1), index(2200, 12));
        if to != self.at {
            self.at = to;
            self.wave = 0.0;
        }
    }

    fn unfold(&mut self, open: bool) {
        self.open = open;
        self.fold.set(if open { 1.0 } else { 0.0 });
        if !open {
            self.show(self.face.days().map_or(self.face.day, |days| days[0]));
        }
    }

    /// The week of the chosen day comes up to the first line.
    fn up(&self, at: i32) -> f32 {
        let (own, i) = place(self.face.day);
        let line = if own == at { (self.frame[1].value - TOP) / STEP[1] } else { (i / 7) as f32 };
        (line * STEP[1] * (1.0 - self.fold.value)).round()
    }

    /// The lower edge of the days.
    fn edge(&self) -> f32 {
        (WEEK + (MONTH - WEEK) * self.fold.value).round()
    }

    fn choose(&mut self, day: Date) {
        self.face.go(day);
        self.show(self.face.days().map_or(day, |days| days[0]));
    }

    fn show(&mut self, day: Date) {
        let (at, i) = place(day);
        // The month that is seen already does not pop up again.
        if at != self.at {
            self.turn(at);
        }
        let [x, y, ..] = cell(i);
        self.frame[0].set(x);
        self.frame[1].set(y);
    }

    /// The day under the pointer; those around the month are of the ones beside it.
    fn under(&self) -> Option<Date> {
        let at = self.pointer.at.filter(|_| !self.leaf.busy())?;
        let last = if self.open { TOP + 6.0 * STEP[1] } else { TOP + STEP[1] };
        let up = self.up(self.at);
        let i = (0..42).filter(|_| (TOP..last).contains(&at[1])).find(|i| {
            let [x, y, ..] = cell(*i);
            inside([x, y - up, STEP[0], STEP[1]], at)
        })?;
        self.date(self.at, i)
    }

    fn date(&self, at: i32, i: usize) -> Option<Date> {
        let first = Date::new(at.div_euclid(12) as i16, at.rem_euclid(12) as i8 + 1, 1).ok()?;
        let before = i64::from(weekday(at.div_euclid(12), at.rem_euclid(12) as u32 + 1, 1));
        first.checked_add((i as i64 - before).days()).ok()
    }

    /// The colours of what is on each day of the six weeks. The days of work are apart: they are many.
    fn marked(shell: &Shell, from: Date) -> Vec<Marked> {
        let agenda = shell.agenda.borrow();
        let mut seen = vec![Marked::default(); 42];
        if agenda.events.is_empty() {
            return seen;
        }
        let starts: Vec<i64> = (0..=42_i64).map(|day| agenda::midnight(from.saturating_add(day.days()))).collect();
        for event in agenda.between(starts[0], starts[42]) {
            let tone = agenda::colour(&shell.theme, event);
            for (day, pair) in starts.windows(2).enumerate() {
                let on = event.start < pair[1] && (event.end > pair[0] || event.start >= pair[0]);
                match event.plan.as_ref().map(|p| p.kind) {
                    Some(Kind::Shifts) => seen[day].work |= event.start >= pair[0] && event.start < pair[1],
                    // A birthday is the one that must not be missed.
                    Some(Kind::Birthday) if on => seen[day].tone = Some(tone),
                    _ if on && !event.plan.as_ref().is_some_and(|p| p.done) => seen[day].tone = seen[day].tone.or(Some(shell.theme.accent)),
                    _ => {}
                }
            }
        }
        seen
    }

    fn pop(&self, cell: usize) -> f32 {
        let t = (self.wave * 1000.0 - 1.0 - cell as f32 * 7.0) / 1000.0;
        if t <= 0.0 {
            0.0
        } else if self.wave >= 1.1 {
            1.0
        } else {
            1.0 - (1.0 + 16.0 * t) * (-16.0 * t).exp()
        }
    }

    fn days(&self, paint: &mut Paint, shell: &Shell, at: i32, shift: f32) {
        let theme = &shell.theme;
        let Some(first) = self.date(at, 0) else { return };
        let marked = Self::marked(shell, first);
        let now = today();
        let under = self.under().filter(|_| at == self.at);
        let up = self.up(at);
        let span = self.pull.filter(|p| p[0] != p[1]).map(|p| [p[0].min(p[1]), p[0].max(p[1])]).or_else(|| self.face.days());
        for (i, marks) in marked.iter().enumerate() {
            let pop = self.pop(i);
            let Some(day) = self.date(at, i).filter(|_| pop > 0.3) else { continue };
            let own = place(day).0 == at;
            let [x, y, w, h] = cell(i);
            let (x, y) = (x + shift, y - up + ((1.0 - pop) * 10.0).round());
            if y + h < TOP || y > self.edge() {
                continue;
            }
            let rect = [x, y, w, h];
            let (from, to) = (i % 7 > 0, i % 7 < 6);
            // The days of work that follow each other are one band, and so is a plan of many days.
            let band = |paint: &mut Paint, [before, after]: [bool; 2], tone| {
                let (l, r) = (if before { STEP[0] - w } else { 0.0 }, if before || after { 0.0 } else { RADIUS });
                paint.rect([x - l, y + 2.0, w + l, h - 4.0], tone, r);
            };
            if marks.work {
                let [before, after] = [from && marked[i - 1].work, to && marked[i + 1].work];
                band(paint, [before, after], crate::ui::theme::alpha(theme.low, if own && day >= now { 0.75 } else { 0.3 }));
            }
            if let Some([a, b]) = span.filter(|s| (s[0]..=s[1]).contains(&day)) {
                band(paint, [day > a && from, day < b && to], crate::ui::theme::alpha(theme.accent, 0.32));
            }
            if under == Some(day) {
                agenda::lit(paint, theme, rect);
            }
            if day == now {
                let half = [(20.0 * pop).round(), (14.0 * pop).round()];
                paint.rect([x + (w / 2.0).round() - half[0], y + 20.0 - half[1], 2.0 * half[0], 2.0 * half[1]], theme.accent, 7.0);
            }
            let tone = match () {
                () if day == now => theme.surface,
                () if day < now || !own && self.open => theme.edge(),
                () => theme.text,
            };
            paint.centered(&day.day().to_string(), Font::mono(18.0), [x, y + 5.0, w, 30.0], tone);
            if let Some(tone) = marks.tone {
                let faint = day < now || !own && self.open;
                paint.rect([x + (w / 2.0).round() - 3.0, y + 38.0, 6.0, 6.0], if faint { theme.low } else { tone }, 3.0);
            }
        }
        if place(self.face.day).0 == at {
            let [x, y] = [self.frame[0].value + shift, self.frame[1].value - up];
            paint.outline([x.round(), y.round(), CELL[0], CELL[1]], [0.0; 4], theme.text, 2.0, RADIUS);
        }
    }

    fn draw_month(&mut self, shell: &Shell, paint: &mut Paint) {
        let theme = &shell.theme;
        let (year, month) = (self.at.div_euclid(12), self.at.rem_euclid(12) as usize);
        let title = format!("{} {}", time::MONTHS[month], year);
        let told = self.face.told();
        words(paint, told.unwrap_or(&title), LETTERS, 18.0, 13.0, if told.is_some() { theme.accent } else { theme.text });
        let mut key = |rect: [f32; 4], icon: &str| {
            let mut button = Button::icon(icon);
            button.hovered = self.pointer.over(rect);
            button.pressed = self.pointer.pressed(rect);
            button.draw(paint, theme, rect);
        };
        key(FOLD, if self.open { "expand_less" } else { "expand_more" });
        let here = self.face.day == today() && self.at == place(today()).0;
        self.home = if here { [0.0; 4] } else { [FOLD[0] - 46.0, FOLD[1], 38.0, 32.0] };
        if !here {
            key(self.home, "calendar_month");
        }
        for (i, name) in time::WEEKDAYS.iter().enumerate() {
            paint.centered(&name[..2], Font::mono(13.0), [cell(i)[0], 52.0, CELL[0], 20.0], theme.dull());
        }
        let low = self.base + self.leaf.value().floor() as i32;
        let busy = self.leaf.busy();
        let edge = self.edge();
        paint.with_clip([2.0, TOP - 2.0, WIDE - 4.0, (edge - 2.0).min(ROLLER[1] - 4.0) - TOP], |paint| {
            for at in [low, low + 1] {
                let shift = (at - self.base) as f32 - self.leaf.value();
                if shift.abs() < 1.0 && (busy || at == self.at) {
                    self.days(paint, shell, at, (shift * WIDE).round());
                }
            }
        });
        if self.fold.value > 0.02 {
            let turn = self.leaf.value();
            paint.with_clip([0.0, TOP, WIDE, edge - TOP], |paint| self.roller.draw(paint, theme, ROLLER, turn, shell.look.drift));
        }
    }

    /// Opens a plan to change when it is.
    pub fn change(&mut self, shell: &Shell, id: &str, day: Date) {
        self.choose(day);
        self.face.change(shell, id);
    }

    pub fn writes(&self) -> bool {
        self.face.writes()
    }

    /// The hand over the month.
    fn month(&mut self, input: Input) {
        self.pointer.feed(input);
        // Folded there is no roller to take.
        if (self.open || matches!(input, Input::Leave | Input::Release(_)))
            && let Some(to) = self.roller.input(input, self.at - self.base)
        {
            self.turn(self.base + to);
        }
        match input {
            Input::Press(LEFT) if self.pointer.over(self.home) => self.choose(today()),
            Input::Press(LEFT) if self.pointer.at.is_some_and(|p| p[1] < HEAD) => self.unfold(!self.open),
            Input::Press(LEFT) => self.pull = self.under().map(|day| [day, day]),
            // The week is pulled down like a blind.
            Input::Move(p) if self.pull.is_some() && !self.open && p[1] > WEEK + 14.0 => {
                self.pull = None;
                self.unfold(true);
            }
            Input::Move(_) => {
                let under = self.under();
                if let (Some(pull), Some(day)) = (&mut self.pull, under) {
                    pull[1] = day;
                }
            }
            Input::Leave => self.pull = None,
            Input::Scroll { dy, fingers } => {
                if self.rest * dy < 0.0 {
                    self.rest = 0.0;
                }
                self.rest += dy * if fingers { FINGER / SWIPE } else { 1.0 };
                let mut steps = self.rest.trunc();
                self.rest -= steps;
                if steps != 0.0 {
                    if self.spun.is_some_and(|at| at.elapsed() < SPIN) {
                        steps = 0.0;
                    } else {
                        steps = steps.signum();
                        self.spun = Some(std::time::Instant::now());
                    }
                }
                if self.open {
                    self.turn(self.at + steps as i32);
                } else if steps != 0.0 {
                    self.choose(self.face.day.saturating_add((steps as i64 * 7).days()));
                }
            }
            _ => {}
        }
    }
}

impl Part for Calendar {
    fn calm(&self) -> bool {
        true
    }

    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        let mut moves = self.face.update(shell, dt) | self.leaf.step(self.at - self.base, dt) | self.roller.step(dt);
        // The month goes to the day that was written.
        let written = self.face.days().map(|d| d[0]);
        if written != self.written {
            self.written = written;
            self.show(written.unwrap_or(self.face.day));
        }
        if self.face.asks_day() != self.asks {
            self.asks = !self.asks;
            self.unfold(self.asks);
        }
        moves |= self.fold.step(dt);
        for spring in &mut self.frame {
            moves |= spring.step(dt);
        }
        let popping = self.wave < 1.1;
        self.wave = (self.wave + dt).min(1.1);
        moves || popping
    }

    fn deadline(&self) -> Option<std::time::Instant> {
        self.face.deadline()
    }

    fn busy(&self) -> bool {
        self.face.busy() || self.roller.held() || self.pull.is_some()
    }

    fn typing(&self) -> bool {
        self.face.typing()
    }

    fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        self.face.key(shell, key)
    }

    fn escape(&mut self, shell: &Shell) -> bool {
        if self.face.close(shell) {
            return true;
        }
        let was = self.open;
        if was {
            self.unfold(false);
        }
        was
    }

    fn close(&mut self, _shell: &Shell) {
        *self = Self::new();
    }

    /// The months are pages, to the sides.
    fn fingers(&mut self, _shell: &Shell, stroke: Stroke) -> bool {
        if !self.open || self.pointer.at.is_none_or(|p| p[1] >= MONTH) {
            return false;
        }
        if let Some(at) = self.leaf.stroke(stroke) {
            self.turn(self.base + at);
        }
        true
    }

    fn scrolls(&self) -> bool {
        !self.open && self.pointer.at.is_some_and(|p| p[1] >= WEEK) && self.face.scrolls()
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        if input == Input::Release(LEFT)
            && let Some([from, to]) = self.pull.take()
        {
            if from == to {
                self.choose(from);
            } else {
                self.face.span(shell, from, to);
            }
            // The day is found, so the month has done its work.
            if self.open {
                self.unfold(false);
            }
            self.pointer.feed(input);
            return true;
        }
        let edge = if self.open { MONTH } else { WEEK };
        let here = match input {
            Input::Move(p) => p[1] < edge,
            _ => self.pointer.at.is_some_and(|p| p[1] < edge),
        };
        // What the hand holds stays with it, also beyond the line between the two.
        let both = matches!(input, Input::Move(_) | Input::Leave | Input::Release(_));
        if both || here {
            self.month(input);
        }
        if self.open {
            // What is left of the ring under the month only brings it back.
            self.face.input(shell, Input::Leave);
            if input == Input::Press(LEFT) && !here {
                self.unfold(false);
            }
        } else if both || !here {
            self.face.input(shell, offset(input, 0.0, WEEK - HEAD));
        }
        !matches!(input, Input::Scroll { fingers: true, .. }) || self.scrolls()
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, [w, h]: [f32; 2]) {
        let edge = self.edge();
        paint.with_clip([0.0, edge, w, h - edge - 2.0], |paint| {
            paint.with_origin([0.0, edge - HEAD], |paint| self.face.draw(shell, paint, plans::SIZE));
        });
        self.draw_month(shell, paint);
        rule(paint, &shell.theme, 0.0, edge, w, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_days() {
        assert_eq!(weekday(2026, 12, 21), 0);
        assert_eq!(weekday(1970, 1, 1), 3);
    }

    #[test]
    fn a_day_has_its_place() {
        let calendar = Calendar::new();
        for (year, month, day) in [(2024, 2, 29), (2026, 12, 28), (2027, 1, 1)] {
            let date = Date::new(year, month, day).unwrap();
            let (at, i) = place(date);
            assert_eq!(calendar.date(at, i), Some(date));
        }
    }
}
