//! A month: the days that passed struck through, today marked, months turned by the wheel.

use chili_gfx::Pass;

use super::{Part, rule, words, words_width};
use crate::{
    shell::Shell,
    system::time,
    ui::{
        button::Button,
        input::{Input, LEFT, Pointer, Stroke, inside},
        leaf::Leaf,
        paint::Paint,
        text::Font,
        theme::LETTERS,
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
        }
    }

    fn turn(&mut self, step: i32) {
        if step != 0 {
            self.at += step;
            self.wave = 0.0;
        }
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

    fn days(&self, paint: &mut Paint, shell: &Shell, at: i32, x: f32, y: f32) {
        let theme = &shell.theme;
        let now = time::now();
        let (year, month) = (at.div_euclid(12), at.rem_euclid(12) as u32 + 1);
        let before = weekday(year, month, 1) as usize;
        let length = length(year, month) as usize;
        let shift = index(now.year, now.month) - at;
        let passed = if shift > 0 { 99 } else if shift < 0 { 0 } else { now.day as usize - 1 };
        let today = (shift == 0).then_some(before + passed);
        let cell = |i: usize| [x + 15.0 + (i % 7) as f32 * 50.0, y + 7.0 + (i / 7) as f32 * 38.0, 45.0, 35.0];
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
            paint.rect(cell(u), crate::ui::theme::alpha(theme.text_dim, 0.25), 7.0);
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
        }
    }
}

impl Part for Calendar {
    fn update(&mut self, _shell: &Shell, dt: f32) -> bool {
        let moving = self.leaf.step(self.at - self.base, dt);
        let popping = self.wave < 1.1;
        self.wave = (self.wave + dt).min(1.1);
        moving || popping
    }

    /// The months are pages, to the sides and up and down.
    fn fingers(&mut self, _shell: &Shell, stroke: Stroke) -> bool {
        if let Some(at) = self.leaf.stroke(stroke) {
            self.at = self.base + at;
        }
        true
    }

    fn input(&mut self, _shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        let over = self.pointer.at.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(h, _)| *h);
        match input {
            Input::Press(LEFT) => self.pressed = over,
            Input::Release(LEFT) => {
                if self.pressed.take() == over {
                    match over {
                        Some(Hit::Back) => self.turn(-1),
                        Some(Hit::Forward) => self.turn(1),
                        Some(Hit::Title) => {
                            let now = time::now();
                            self.turn(index(now.year, now.month) - self.at);
                        }
                        None => {}
                    }
                }
            }
            Input::Scroll { dy, fingers: false } => self.turn(if dy < 0.0 { -1 } else { 1 }),
            _ => {}
        }
        !matches!(input, Input::Scroll { fingers: true, .. })
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        let now = time::now();
        let (year, month) = (self.at.div_euclid(12), self.at.rem_euclid(12) as u32 + 1);
        let current = self.at == index(now.year, now.month);
        let title = format!("{} {}", time::MONTHS[month as usize - 1], year);
        let th = paint.measure("A", Font::mono(LETTERS))[1];
        words(paint, &title, LETTERS, 18.0, 13.0 + (33.0 - th) / 2.0, if current { theme.text } else { theme.accent });
        let mut hits = vec![(Hit::Title, [18.0, 13.0, words_width(paint, &title, LETTERS), 33.0])];
        let over = self.pointer.at.and_then(|p| hits.iter().chain(self.hits.iter()).find(|(_, r)| inside(*r, p))).map(|(h, _)| *h);
        for (i, (hit, text)) in [(Hit::Back, "<"), (Hit::Forward, ">")].into_iter().enumerate() {
            let rect = [w - 103.0 + i as f32 * 45.0, 13.0, 35.0, 30.0];
            let mut button = Button::words(text);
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
                    self.days(paint, shell, at, shift * w, 81.0);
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
