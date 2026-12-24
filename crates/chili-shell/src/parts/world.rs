//! The time in another city.

use std::time::{Duration, Instant};

use chili_gfx::{Pass, renderer::Renderer};
use jiff::{Timestamp, tz::TimeZone};

use super::{Digits, Part, rule, words, words_right};
use crate::{
    dash::Ask,
    shell::Shell,
    system::cities,
    ui::{
        paint::Paint,
        text::Font,
        theme::LETTERS,
    },
};

pub const SMALL: [f32; 2] = [208.0, 116.0];

pub struct World {
    id: String,
    small: bool,
    digits: Digits,
    /// The zone that was read last, by its name.
    zone: (String, Option<TimeZone>),
}

impl World {
    pub fn new(id: &str, small: bool) -> Self {
        Self { id: id.to_owned(), small, digits: Digits::new(), zone: Default::default() }
    }
}

/// How far it is from here, in hours: `+5:30 h`.
fn apart(seconds: i32) -> String {
    if seconds == 0 {
        return "as here".into();
    }
    let sign = if seconds < 0 { '-' } else { '+' };
    let minutes = seconds.abs() / 60;
    match minutes % 60 {
        0 => format!("{sign}{} h", minutes / 60),
        rest => format!("{sign}{}:{rest:02} h", minutes / 60),
    }
}

impl Part for World {
    fn update(&mut self, _shell: &Shell, dt: f32) -> bool {
        self.digits.step(dt)
    }

    fn deadline(&self) -> Option<Instant> {
        let past = Timestamp::now().as_millisecond().rem_euclid(60_000) as u64;
        Some(Instant::now() + Duration::from_millis(60_010 - past))
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        let (city, name, zone) = {
            let panels = shell.panels.borrow();
            debug_assert!(panels.dash.settings(&self.id).iter().any(|s| s.ask == Ask::City));
            let read = |key: &str| panels.dash.setting(&self.id, key);
            (read("city"), read("name"), read("zone"))
        };
        if self.zone.0 != zone {
            self.zone = (zone.clone(), cities::zone(&zone));
        }
        let Some(zone) = &self.zone.1 else {
            paint.centered(if self.small { "Choose a city" } else { "Choose a city in the edit mode" }, Font::mono(LETTERS), [0.0, 0.0, w, h], theme.dull());
            return;
        };
        let now = Timestamp::now();
        let there = now.to_zoned_datetime(zone.clone());
        let here = now.to_zoned_datetime(TimeZone::system());
        let name = if name.is_empty() { &city } else { &name };
        let far = apart(there.offset().seconds() - here.offset().seconds());
        let text = format!("{:02}:{:02}", there.hour(), there.minute());
        let day = match there.date().since(here.date()).map_or(0, |s| s.get_days()) {
            0 => "today",
            1 => "tomorrow",
            _ => "yesterday",
        };
        if self.small {
            let name = paint.elided(&name.to_uppercase(), Font::mono(LETTERS), w - 32.0);
            words(paint, &name, LETTERS, 16.0, 10.0, theme.text);
            self.digits.draw(shell, paint, passes, &text, 44.0, 14.0, 32.0, h - 62.0, theme.text);
            words(paint, day, 13.0, 16.0, h - 27.0, theme.dull());
            words_right(paint, &far, 13.0, w - 16.0, h - 27.0, 80.0, theme.accent);
            return;
        }
        words(paint, name, LETTERS, 18.0, 13.0, theme.text);
        words_right(paint, &far, LETTERS, w - 18.0, 13.0, 110.0, theme.accent);
        rule(paint, theme, 0.0, 46.0, w, false);
        self.digits.draw(shell, paint, passes, &text, 64.0, 15.0, 46.0, h - 46.0, theme.text);
        let week = crate::system::time::WEEKDAYS[there.weekday().to_monday_zero_offset() as usize];
        let month = &crate::system::time::MONTHS[there.month() as usize - 1][..3];
        let middle = 46.0 + (h - 46.0) / 2.0;
        for (i, (line, tone)) in [(day.to_owned(), theme.text), (week.to_owned(), theme.text_dim), (format!("{} {month}", there.day()), theme.text_dim)].iter().enumerate() {
            words_right(paint, line, LETTERS, w - 18.0, middle - 32.0 + i as f32 * 22.0, 130.0, *tone);
        }
    }

    fn free(&mut self, renderer: &mut Renderer) {
        self.digits.free(renderer);
    }
}

#[cfg(test)]
mod tests {
    use super::apart;

    #[test]
    fn the_way_from_here_is_told() {
        assert_eq!(apart(0), "as here");
        assert_eq!(apart(-3 * 3600), "-3 h");
        assert_eq!(apart(5 * 3600 + 1800), "+5:30 h");
    }
}
