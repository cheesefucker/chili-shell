//! A month and a day of it. The month is turned by a roller, and a pull over its days makes a plan
//! of all of them; on the right is the ring of the day that is chosen.

use chili_gfx::Pass;
use jiff::{ToSpan, civil::Date};

use super::{
    Part,
    agenda::{self, today},
    plans::{self, Face, moved},
    rule, words, words_width,
};
use crate::{
    shell::Shell,
    system::{plans::Kind, time},
    ui::{
        button::Button,
        input::{FINGER, Input, Key, LEFT, Pointer, Stroke, inside},
        knob::Roller,
        leaf::Leaf,
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{Color, LETTERS, RADIUS},
    },
};

/// The month is this wide, and the day has the rest.
const MONTH: f32 = 420.0;
pub const SIZE: [f32; 2] = [MONTH + plans::SIZE[0], plans::SIZE[1]];
const HEAD: f32 = 46.0;
const STEP: [f32; 2] = [55.0, 68.0];
const CELL: [f32; 2] = [51.0, 64.0];
const ROLLER: [f32; 4] = [18.0, 508.0, MONTH - 36.0, 32.0];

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
    [19.0 + (i % 7) as f32 * STEP[0], 84.0 + (i / 7) as f32 * STEP[1], CELL[0], CELL[1]]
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
    title: [f32; 4],
    /// The frame of the chosen day jumps from one to another.
    frame: [Spring; 2],
    face: Face,
    /// The day that the hand went down on, and the one it is over now.
    pull: Option<[Date; 2]>,
    /// The first day of the one that is written, as it was seen.
    written: Option<Date>,
    rest: f32,
}

/// What a month shows of a day.
#[derive(Clone, Default)]
struct Marked {
    tones: Vec<Color>,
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
            title: [0.0; 4],
            frame: [frame(x), frame(y)],
            face,
            pull: None,
            written: None,
            rest: 0.0,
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
        let i = (0..42).find(|i| {
            let [x, y, ..] = cell(*i);
            inside([x, y, STEP[0], STEP[1]], at)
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
                    _ if on && !seen[day].tones.contains(&tone) => seen[day].tones.push(tone),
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
        let span = self.pull.filter(|p| p[0] != p[1]).map(|p| [p[0].min(p[1]), p[0].max(p[1])]).or_else(|| self.face.days());
        for (i, marks) in marked.iter().enumerate() {
            let pop = self.pop(i);
            let Some(day) = self.date(at, i).filter(|_| pop > 0.3) else { continue };
            let own = place(day).0 == at;
            let [x, y, w, h] = cell(i);
            let (x, y) = (x + shift, y + ((1.0 - pop) * 10.0).round());
            let rect = [x, y, w, h];
            let (from, to) = (i % 7 > 0, i % 7 < 6);
            // A plan of many days is one band.
            if let Some([a, b]) = span.filter(|s| (s[0]..=s[1]).contains(&day)) {
                let left = if day > a && from { STEP[0] - w } else { 0.0 };
                paint.rect([x - left, y, w + left, h], crate::ui::theme::alpha(theme.accent, 0.28), if a == b { RADIUS } else { 0.0 });
            }
            if under == Some(day) {
                agenda::lit(paint, theme, rect);
            }
            if day == now {
                let half = [(20.0 * pop).round(), (14.0 * pop).round()];
                paint.rect([x + (w / 2.0).round() - half[0], y + 21.0 - half[1], 2.0 * half[0], 2.0 * half[1]], theme.accent, 7.0);
            }
            let tone = match () {
                () if day == now => theme.surface,
                () if !own => theme.low,
                () if day < now => theme.dull(),
                () if i % 7 >= 5 => theme.accent,
                () => theme.text,
            };
            paint.centered(&day.day().to_string(), Font::mono(18.0), [x, y + 6.0, w, 30.0], tone);
            let faint = !own || day < now;
            for (at, tone) in marks.tones.iter().take(3).enumerate() {
                let count = marks.tones.len().min(3) as f32;
                let left = x + ((w - count * 10.0 + 4.0) / 2.0).round() + at as f32 * 10.0;
                paint.rect([left, y + 41.0, 6.0, 6.0], if faint { theme.low } else { *tone }, 3.0);
            }
            // The days of work that follow each other are one bar.
            if marks.work {
                let [before, after] = [from && marked[i - 1].work, to && marked[i + 1].work];
                let (l, r) = (if before { 0.0 } else { 7.0 }, if after { STEP[0] - w } else { -7.0 });
                paint.rect([x + l, y + h - 11.0, w - l + r, 5.0], if faint { theme.low } else { theme.text_dim }, if before || after { 0.0 } else { 2.0 });
            }
        }
        if place(self.face.day).0 == at {
            let [x, y] = [self.frame[0].value + shift, self.frame[1].value];
            paint.outline([x.round(), y.round(), CELL[0], CELL[1]], [0.0; 4], theme.text, 2.0, RADIUS);
        }
    }

    fn draw_month(&mut self, shell: &Shell, paint: &mut Paint, h: f32) {
        let theme = &shell.theme;
        let (year, month) = (self.at.div_euclid(12), self.at.rem_euclid(12) as usize);
        let current = self.at == place(today()).0;
        let title = format!("{} {}", time::MONTHS[month], year);
        words(paint, &title, LETTERS, 18.0, 13.0, theme.text);
        self.title = [MONTH - 56.0, 7.0, 38.0, 32.0];
        if current && self.face.day == today() {
            let told = format!("week {}", today().iso_week_date().week());
            let wide = words_width(paint, &told, LETTERS);
            words(paint, &told, LETTERS, MONTH - 18.0 - wide, 13.0, theme.dull());
            self.title = [0.0; 4];
        } else {
            // Back to this day.
            let mut button = Button::icon("calendar_month");
            button.hovered = self.pointer.over(self.title);
            button.pressed = self.pointer.pressed(self.title);
            button.draw(paint, theme, self.title);
        }
        for (i, name) in time::WEEKDAYS.iter().enumerate() {
            let tone = if i >= 5 { theme.accent } else { theme.dull() };
            paint.centered(&name[..2], Font::mono(13.0), [cell(i)[0], 56.0, CELL[0], 20.0], tone);
        }
        let low = self.base + self.leaf.value().floor() as i32;
        let busy = self.leaf.busy();
        paint.with_clip([2.0, HEAD + 30.0, MONTH - 4.0, ROLLER[1] - HEAD - 34.0], |paint| {
            for at in [low, low + 1] {
                let shift = (at - self.base) as f32 - self.leaf.value();
                if shift.abs() < 1.0 && (busy || at == self.at) {
                    self.days(paint, shell, at, (shift * MONTH).round());
                }
            }
        });
        let turn = self.leaf.value();
        self.roller.draw(paint, theme, ROLLER, turn, shell.look.drift);
        paint.rect([MONTH, 0.0, 1.0, h], theme.low, 0.0);
    }

    /// The hand over the month.
    fn month(&mut self, input: Input) {
        self.pointer.feed(input);
        if let Some(to) = self.roller.input(input, self.at - self.base) {
            self.turn(self.base + to);
        }
        match input {
            Input::Press(LEFT) if self.pointer.over(self.title) => self.choose(today()),
            Input::Press(LEFT) => self.pull = self.under().map(|day| [day, day]),
            Input::Move(_) => {
                let under = self.under();
                if let (Some(pull), Some(day)) = (&mut self.pull, under) {
                    pull[1] = day;
                }
            }
            Input::Leave => self.pull = None,
            Input::Scroll { dy, fingers } => {
                self.rest += dy * if fingers { FINGER / 60.0 } else { 1.0 };
                let steps = self.rest.trunc();
                self.rest -= steps;
                self.turn(self.at + steps as i32);
            }
            _ => {}
        }
    }
}

impl Part for Calendar {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        let wanted = shell.agenda.borrow_mut().wanted.take();
        if let Some((id, day)) = wanted {
            self.face.close(shell);
            self.choose(day);
            self.face.change(shell, &id);
        }
        let mut moves = self.face.update(shell, dt) | self.leaf.step(self.at - self.base, dt) | self.roller.step(dt);
        // The month goes to the day that was written.
        let written = self.face.days().map(|d| d[0]);
        if written != self.written {
            self.written = written;
            self.show(written.unwrap_or(self.face.day));
        }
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
        self.face.close(shell)
    }

    fn close(&mut self, _shell: &Shell) {
        *self = Self::new();
    }

    /// The months are pages, to the sides.
    fn fingers(&mut self, _shell: &Shell, stroke: Stroke) -> bool {
        if self.pointer.at.is_none_or(|p| p[0] >= MONTH) {
            return false;
        }
        if let Some(at) = self.leaf.stroke(stroke) {
            self.turn(self.base + at);
        }
        true
    }

    fn scrolls(&self) -> bool {
        self.pointer.at.is_some_and(|p| p[0] >= MONTH) && self.face.scrolls()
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
            self.pointer.feed(input);
            return true;
        }
        let here = match input {
            Input::Move(p) => p[0] < MONTH,
            _ => self.pointer.at.is_some_and(|p| p[0] < MONTH),
        };
        // What the hand holds stays with it, also beyond the line between the two.
        if matches!(input, Input::Move(_) | Input::Leave | Input::Release(_)) || here {
            self.month(input);
        }
        if matches!(input, Input::Move(_) | Input::Leave | Input::Release(_)) || !here {
            self.face.input(shell, moved(input, MONTH));
        }
        !matches!(input, Input::Scroll { fingers: true, .. }) || self.scrolls()
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, [w, h]: [f32; 2]) {
        self.draw_month(shell, paint, h);
        rule(paint, &shell.theme, 0.0, HEAD, MONTH, false);
        paint.with_origin([MONTH, 0.0], |paint| self.face.draw(shell, paint, [w - MONTH, h]));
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
