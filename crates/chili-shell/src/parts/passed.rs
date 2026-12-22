//! How much of the day, the week, the month and the year has passed.

use chili_gfx::Pass;

use super::{Part, rule, words, words_width};
use crate::{
    shell::Shell,
    system::time,
    ui::{marks::Marks, motion::Spring, paint::Paint, text::Font, theme::LETTERS},
};

pub struct Passed {
    levels: [Spring; 4],
}

fn leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

const MONTH_DAYS: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

fn month_length(year: i32, month: u32) -> u32 {
    if month == 2 && leap(year) { 29 } else { MONTH_DAYS[month as usize - 1] }
}

fn day_of_year(now: &time::Local) -> u32 {
    (1..now.month).map(|m| month_length(now.year, m)).sum::<u32>() + now.day
}

/// The week of the year by ISO 8601: the week of its Thursday.
fn iso_week(now: &time::Local) -> u32 {
    use super::calendar::days_from_civil as days;
    let thursday = days(now.year, now.month, now.day) + 3 - now.weekday as i64;
    let mut year = now.year;
    if thursday < days(year, 1, 1) {
        year -= 1;
    } else if thursday >= days(year + 1, 1, 1) {
        year += 1;
    }
    ((thursday - days(year, 1, 1)) / 7 + 1) as u32
}

impl Passed {
    pub fn new() -> Self {
        let spring = || Spring::new(0.0, 420.0, 40.0).precision(0.006);
        Self {
            levels: [spring(), spring(), spring(), spring()],
        }
    }

    fn parts() -> [(&'static str, f32); 4] {
        let now = time::now();
        let day = (now.hour * 60 + now.minute) as f32 / 1440.0;
        let length = if leap(now.year) { 366.0 } else { 365.0 };
        [
            ("DAY", day),
            ("WEEK", (now.weekday as f32 + day) / 7.0),
            ("MONTH", (now.day as f32 - 1.0 + day) / month_length(now.year, now.month) as f32),
            ("YEAR", (day_of_year(&now) as f32 - 1.0 + day) / length),
        ]
    }
}

impl Part for Passed {
    fn update(&mut self, _shell: &Shell, dt: f32) -> bool {
        let mut moving = false;
        for (spring, (_, part)) in self.levels.iter_mut().zip(Self::parts()) {
            spring.set(part);
            moving |= spring.step(dt);
        }
        moving
    }

    fn deadline(&self) -> Option<std::time::Instant> {
        Some(std::time::Instant::now() + std::time::Duration::from_secs(time::now().to_next_minute()))
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, _] = size;
        let th = paint.measure("A", Font::mono(LETTERS))[1];
        for (row, ((name, part), spring)) in Self::parts().into_iter().zip(&self.levels).enumerate() {
            let y = 12.0 + row as f32 * 36.0;
            words(paint, name, LETTERS, 18.0, y + (36.0 - th) / 2.0, theme.dull());
            Marks::new(theme, "code").draw(paint, [90.0, y + 12.0, w - 36.0 - 144.0, 12.0], |u| {
                u.float(shell.look.drift).float(spring.value.clamp(0.0, 1.0)).float(0.0).vec4(theme.accent);
            });
            let number = format!("{}%", (part * 100.0).floor());
            let big = paint.measure("A", Font::mono(19.0))[1];
            let nw = words_width(paint, &number, 19.0);
            words(paint, &number, 19.0, w - 18.0 - nw, y + (36.0 - big) / 2.0, theme.text);
        }
        rule(paint, theme, 0.0, 164.0, w, false);
        let now = time::now();
        let length = if leap(now.year) { 366 } else { 365 };
        words(paint, &format!("Week {}", iso_week(&now)), LETTERS, 18.0, 165.0 + (42.0 - th) / 2.0, theme.text);
        let text = format!("Day {} of {}", day_of_year(&now), length);
        let tw = words_width(paint, &text, LETTERS);
        words(paint, &text, LETTERS, w - tw - 18.0, 165.0 + (42.0 - th) / 2.0, theme.text_dim);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_weeks() {
        let day = |year, month, day, weekday| time::Local { year, month, day, weekday, ..Default::default() };
        assert_eq!(iso_week(&day(2026, 12, 21, 0)), 52);
        assert_eq!(iso_week(&day(2021, 1, 1, 4)), 53);
        assert_eq!(iso_week(&day(2024, 12, 30, 0)), 1);
        assert_eq!(day_of_year(&day(2024, 3, 1, 4)), 61);
    }
}
