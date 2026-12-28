//! A month: the days that passed struck through, today marked, months turned by the wheel. Days with
//! events have marks, and a click on a day shows what is on it.

use chili_gfx::Pass;
use jiff::{ToSpan, civil::Date};

use super::{Part, agenda::{self, Listing}, plans::{Desk, tapped}, rule, words, words_width};
use crate::{
    shell::Shell,
    system::{plans::Kind, time},
    ui::{
        button::Button,
        input::{Input, Key, LEFT, Pointer, Stroke, inside},
        leaf::Leaf,
        paint::Paint,
        text::Font,
        theme::{Color, LETTERS},
    },
};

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

fn length(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    (days_from_civil(ny, nm, 1) - days_from_civil(year, month, 1)) as u32
}

/// Months since the year 0, January being 0.
fn index(year: i32, month: u32) -> i32 {
    year * 12 + month as i32 - 1
}

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Title,
    Back,
    Forward,
    /// From a day to its month.
    Month,
    Day(u32),
    Add,
    /// A day of work becomes one of rest, or the other way.
    Shift(usize),
}

/// The place of a day among the six weeks of a month.
fn cell(i: usize) -> [f32; 4] {
    [15.0 + (i % 7) as f32 * 50.0, 88.0 + (i / 7) as f32 * 38.0, 45.0, 35.0]
}

pub struct Calendar {
    pointer: Pointer,
    at: i32,
    /// The pages are counted from this month: a spring cannot rest among numbers as large as `at`.
    base: i32,
    leaf: Leaf,
    /// Seconds since a month came in, for the days to pop up one by one.
    wave: f32,
    hits: Vec<(Hit, [f32; 4])>,
    pressed: Option<Hit>,
    /// The day that is seen instead of the month.
    day: Option<Date>,
    list: Listing,
    desk: Desk,
    /// The schedules of the day that is seen.
    shifts: Vec<String>,
}

/// What a month shows of a day.
#[derive(Clone, Default)]
struct Marked {
    tones: Vec<Color>,
    work: bool,
}

impl Calendar {
    pub fn new() -> Self {
        let now = time::now();
        let at = index(now.year, now.month);
        Self {
            pointer: Pointer::default(),
            at,
            base: at,
            leaf: Leaf::new(0, 260.0),
            wave: 0.0,
            hits: Vec::new(),
            pressed: None,
            day: None,
            list: Listing::default(),
            desk: Desk::default(),
            shifts: Vec::new(),
        }
    }

    fn turn(&mut self, step: i32) {
        if step != 0 {
            self.at += step;
            self.wave = 0.0;
        }
    }

    /// The day under the pointer, while the month stands still.
    fn under(&self) -> Option<u32> {
        let at = self.pointer.at.filter(|_| self.day.is_none() && !self.leaf.busy())?;
        let (year, month) = (self.at.div_euclid(12), self.at.rem_euclid(12) as u32 + 1);
        let before = weekday(year, month, 1);
        (1..=length(year, month)).find(|day| inside(cell((before + day - 1) as usize), at))
    }

    fn act(&mut self, shell: &Shell, hit: Hit) {
        let step = match hit {
            Hit::Back => -1,
            Hit::Forward => 1,
            _ => 0,
        };
        match hit {
            Hit::Day(day) => {
                let (year, month) = (self.at.div_euclid(12), self.at.rem_euclid(12) + 1);
                self.day = Date::new(year as i16, month as i8, day as i8).ok();
                self.list.top();
            }
            Hit::Add => self.desk.begin(shell, self.day),
            Hit::Shift(at) => {
                if let (Some(day), Some(id)) = (self.day, self.shifts.get(at)) {
                    shell.agenda.borrow_mut().plan(|plans| plans.shift(id, day));
                }
            }
            Hit::Month => {
                self.day = None;
                self.wave = 0.0;
            }
            Hit::Back | Hit::Forward if self.day.is_none() => self.turn(step),
            Hit::Back | Hit::Forward => {
                self.day = self.day.map(|day| day.saturating_add(step.days()));
                self.list.top();
                // The month behind it follows.
                if let Some(day) = self.day {
                    self.turn(index(i32::from(day.year()), day.month() as u32) - self.at);
                }
            }
            Hit::Title if self.day.is_some() => self.day = Some(agenda::today()),
            Hit::Title => {
                let now = time::now();
                self.turn(index(now.year, now.month) - self.at);
            }
        }
    }

    /// The colours of what is on each day of a month. The days of work are apart: they are many.
    fn marked(shell: &Shell, year: i32, month: u32) -> Vec<Marked> {
        let agenda = shell.agenda.borrow();
        let Some(first) = Date::new(year as i16, month as i8, 1).ok().filter(|_| !agenda.events.is_empty()) else { return Vec::new() };
        let starts: Vec<i64> = (0..=i64::from(length(year, month))).map(|day| agenda::midnight(first.saturating_add(day.days()))).collect();
        let mut seen = vec![Marked::default(); starts.len() - 1];
        for event in agenda.between(starts[0], starts[starts.len() - 1]) {
            for (day, pair) in starts.windows(2).enumerate() {
                let on = event.start < pair[1] && (event.end > pair[0] || event.start >= pair[0]);
                let tone = agenda::colour(&shell.theme, event);
                match event.plan.as_ref().map(|p| p.kind) {
                    Some(Kind::Shifts) => seen[day].work |= event.start >= pair[0] && event.start < pair[1],
                    _ if on && !seen[day].tones.contains(&tone) => seen[day].tones.push(tone),
                    _ => {}
                }
            }
        }
        seen
    }

    fn draw_day(&mut self, shell: &Shell, paint: &mut Paint, day: Date, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        let title = format!("{} {} {}", &time::WEEKDAYS[day.weekday().to_monday_zero_offset() as usize][..3], day.day(), time::MONTHS[day.month() as usize - 1]);
        let tall = paint.measure("A", Font::mono(LETTERS))[1];
        words(paint, &title, LETTERS, 18.0, 13.0 + (33.0 - tall) / 2.0, if day == agenda::today() { theme.text } else { theme.accent });
        let mut hits = vec![(Hit::Title, [18.0, 13.0, words_width(paint, &title, LETTERS), 33.0])];
        for (i, (hit, mut button)) in [(Hit::Add, Button::icon("add")), (Hit::Month, Button::icon("calendar_month")), (Hit::Back, Button::words("<")), (Hit::Forward, Button::words(">"))].into_iter().enumerate() {
            let rect = [w - 183.0 + i as f32 * 42.0, 13.0, 35.0, 30.0];
            button.hovered = self.pointer.over(rect);
            button.pressed = button.hovered && self.pressed == Some(hit);
            button.draw(paint, theme, rect);
            hits.push((hit, rect));
        }
        rule(paint, theme, 0.0, 52.0, w, false);
        let span = [agenda::midnight(day), agenda::midnight(agenda::tomorrow(day))];
        let events: Vec<_> = shell.agenda.borrow().between(span[0], span[1]).cloned().collect();
        let shifts = shell.agenda.borrow().plans.schedules(day);
        let foot = if shifts.is_empty() { 0.0 } else { 46.0 };
        self.list.draw(shell, paint, [0.0, 58.0, w, h - 66.0 - foot], &[(String::new(), events)]);
        self.shifts = shifts.iter().map(|(id, ..)| id.clone()).collect();
        let one = (w - 36.0 + 8.0) / shifts.len().max(1) as f32 - 8.0;
        for (i, (_, title, works)) in shifts.iter().enumerate() {
            let text = format!("{title}: {}", if *works { "take the day off" } else { "work this day" });
            let text = paint.elided(&text, Font::mono(LETTERS), one - 16.0);
            let rect = [18.0 + i as f32 * (one + 8.0), h - 48.0, one, 34.0];
            let mut button = Button::words(&text);
            button.hovered = self.pointer.over(rect);
            button.pressed = button.hovered && self.pressed == Some(Hit::Shift(i));
            button.draw(paint, theme, rect);
            hits.push((Hit::Shift(i), rect));
        }
        self.hits = hits;
    }

    fn pop(&self, cell: usize) -> f32 {
        let t = (self.wave * 1000.0 - 1.0 - cell as f32 * 10.0) / 1000.0;
        if t <= 0.0 {
            0.0
        } else if self.wave >= 1.1 {
            1.0
        } else {
            1.0 - (1.0 + 16.0 * t) * (-16.0 * t).exp()
        }
    }

    fn days(&self, paint: &mut Paint, shell: &Shell, at: i32, x: f32) {
        let theme = &shell.theme;
        let now = time::now();
        let (year, month) = (at.div_euclid(12), at.rem_euclid(12) as u32 + 1);
        let before = weekday(year, month, 1) as usize;
        let length = length(year, month) as usize;
        let shift = index(now.year, now.month) - at;
        let passed = if shift > 0 { 99 } else if shift < 0 { 0 } else { now.day as usize - 1 };
        let today = (shift == 0).then_some(before + passed);
        let marked = Self::marked(shell, year, month);
        let cell = |i: usize| {
            let [cx, cy, w, h] = cell(i);
            [x + cx, cy, w, h]
        };
        let under = self.pointer.at.and_then(|p| {
            (0..42).find(|i| {
                let day = *i as i64 - before as i64 + 1;
                day > 0 && day <= length as i64 && inside(cell(*i), p)
            })
        });
        if let Some(t) = today {
            let pop = self.pop(t);
            let [cx, cy, _, _] = cell(t);
            let (w, h) = ((23.0 * pop).round() * 2.0, (16.0 * pop).round() * 2.0);
            paint.rect([cx + (22.5 - w / 2.0).round(), cy + (17.5 - h / 2.0).round(), w, h], theme.accent, 7.0);
        }
        if let Some(u) = under.filter(|u| Some(*u) != today) {
            agenda::lit(paint, theme, cell(u));
        }
        let font = Font::mono(LETTERS);
        for i in 0..42 {
            let day = i as i64 - before as i64 + 1;
            if day <= 0 || day > length as i64 || self.pop(i) <= 0.5 {
                continue;
            }
            let past = day as usize <= passed;
            let near = under == Some(i);
            let late = i % 7 >= 5;
            let text = if past && !near { "//".to_owned() } else { day.to_string() };
            let color = if today == Some(i) {
                theme.surface
            } else if past && !near {
                theme.low
            } else if late && !near {
                theme.text_dim
            } else {
                theme.text
            };
            paint.centered(&text, font, cell(i), color);
            if let Some(marked) = marked.get(day as usize - 1) {
                let one = if today == Some(i) { Some(theme.surface) } else { past.then_some(theme.low) };
                if marked.work {
                    let [x, y, w, _] = cell(i);
                    paint.rect([x + 9.0, y + 3.0, w - 18.0, 2.0], one.unwrap_or(theme.text_dim), 0.0);
                }
                let tones: Vec<Color> = marked.tones.iter().map(|tone| one.unwrap_or(*tone)).collect();
                agenda::marks(paint, &tones, cell(i));
            }
        }
    }
}

impl Part for Calendar {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        let pasted = self.desk.update(shell);
        let moving = self.leaf.step(self.at - self.base, dt);
        let popping = self.wave < 1.1;
        self.wave = (self.wave + dt).min(1.1);
        moving || popping || pasted
    }

    fn deadline(&self) -> Option<std::time::Instant> {
        self.desk.deadline()
    }

    fn typing(&self) -> bool {
        self.desk.is_open()
    }

    fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        self.desk.key(shell, key)
    }

    fn escape(&mut self, shell: &Shell) -> bool {
        self.desk.close(shell)
    }

    fn close(&mut self, _shell: &Shell) {
        self.desk = Desk::default();
    }

    /// The months are pages, to the sides and up and down.
    fn fingers(&mut self, _shell: &Shell, stroke: Stroke) -> bool {
        if self.day.is_some() || self.desk.is_open() {
            return false;
        }
        if let Some(at) = self.leaf.stroke(stroke) {
            self.at = self.base + at;
        }
        true
    }

    fn scrolls(&self) -> bool {
        self.day.is_some() && !self.desk.is_open() && self.list.scrolls()
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        if self.desk.is_open() {
            self.desk.input(shell, input);
            return true;
        }
        if self.day.is_some()
            && let Some((plan, checked)) = self.list.input(shell, input)
        {
            tapped(shell, &mut self.desk, &plan, checked);
            return true;
        }
        let over = self.pointer.at.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(h, _)| *h);
        let over = over.or_else(|| self.under().map(Hit::Day));
        match input {
            Input::Press(LEFT) => self.pressed = over,
            Input::Release(LEFT) => {
                let pressed = self.pressed.take();
                if let Some(hit) = over.filter(|_| pressed == over) {
                    self.act(shell, hit);
                }
            }
            Input::Leave => self.pressed = None,
            Input::Scroll { .. } if self.day.is_some() => {
                return true;
            }
            Input::Scroll { dy, fingers: false } => self.turn(if dy < 0.0 { -1 } else { 1 }),
            _ => {}
        }
        !matches!(input, Input::Scroll { fingers: true, .. })
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        if self.desk.is_open() {
            self.desk.draw(shell, paint, size);
            return;
        }
        if let Some(day) = self.day {
            self.draw_day(shell, paint, day, size);
            return;
        }
        let now = time::now();
        let (year, month) = (self.at.div_euclid(12), self.at.rem_euclid(12) as u32 + 1);
        let current = self.at == index(now.year, now.month);
        let title = format!("{} {}", time::MONTHS[month as usize - 1], year);
        let th = paint.measure("A", Font::mono(LETTERS))[1];
        words(paint, &title, LETTERS, 18.0, 13.0 + (33.0 - th) / 2.0, if current { theme.text } else { theme.accent });
        let mut hits = vec![(Hit::Title, [18.0, 13.0, words_width(paint, &title, LETTERS), 33.0])];
        let over = self.pointer.at.and_then(|p| hits.iter().chain(self.hits.iter()).find(|(_, r)| inside(*r, p))).map(|(h, _)| *h);
        for (i, (hit, mut button)) in [(Hit::Add, Button::icon("add")), (Hit::Back, Button::words("<")), (Hit::Forward, Button::words(">"))].into_iter().enumerate() {
            let rect = [w - 148.0 + i as f32 * 45.0, 13.0, 35.0, 30.0];
            button.hovered = over == Some(hit);
            button.pressed = button.hovered && self.pressed == Some(hit);
            button.draw(paint, theme, rect);
            hits.push((hit, rect));
        }
        for i in 0..7 {
            let color = if i >= 5 { theme.accent } else { theme.text_dim };
            let letter = &time::WEEKDAYS[i][..1];
            paint.centered(letter, Font::mono(LETTERS), [15.0 + i as f32 * 50.0, 50.0, 45.0, th], color);
        }
        rule(paint, theme, 0.0, 80.0, w, false);
        let low = self.base + self.leaf.value().floor() as i32;
        let busy = self.leaf.busy();
        let area = [0.0, 81.0, w, h - 83.0];
        paint.with_clip(area, |paint| {
            for at in [low, low + 1] {
                let shift = (at - self.base) as f32 - self.leaf.value();
                if shift.abs() < 1.0 && (busy || at == self.at) {
                    self.days(paint, shell, at, shift * w);
                }
            }
        });
        self.hits = hits;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_days() {
        assert_eq!(weekday(2026, 12, 21), 0);
        assert_eq!(weekday(1970, 1, 1), 3);
        assert_eq!(length(2024, 2), 29);
        assert_eq!(length(2026, 12), 31);
    }
}
