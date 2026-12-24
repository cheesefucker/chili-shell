//! The weather of a city: now with the next hours, or the days of a week.

use std::time::{Duration, Instant};

use chili_gfx::{Pass, renderer::Renderer};
use jiff::Timestamp;

use super::{Digits, Part, rule, words, words_right, words_width};
use crate::{
    shell::{Message, Shell},
    system::{
        cities::{self, City},
        time::{self, WEEKDAYS},
        weather::{self, Report, Seen, sky},
    },
    ui::{
        paint::Paint,
        text::Font,
        theme::{LETTERS, alpha},
    },
};

const HEAD: f32 = 46.0;
const SIDE: f32 = 18.0;
const SMALL: f32 = 13.0;
/// What is below this is not worth a word, in percent.
const LIKELY: f32 = 15.0;
/// Hours between two columns, and how wide a column is at least.
const STEP: usize = 3;
const COLUMN: f32 = 54.0;
const ROW: f32 = 34.0;
const DAYS: usize = 7;

pub const NOW: [f32; 2] = [375.0, 266.0];
pub const WEEK: [f32; 2] = [375.0, HEAD + DAYS as f32 * ROW + 12.0];

pub struct Weather {
    id: String,
    /// It shows the days, and not the hours.
    week: bool,
    digits: Digits,
    /// The weather has to be asked for again then.
    next: Option<Instant>,
}

/// Degrees as they are written. The service tells them in Celsius.
fn degrees(heat: f32, fahrenheit: bool) -> String {
    let heat = if fahrenheit { heat * 1.8 + 32.0 } else { heat };
    // Through a whole number, or there would be a -0.
    format!("{}°", heat.round() as i32)
}

fn wind(speed: f32, fahrenheit: bool) -> String {
    if fahrenheit { format!("{:.0} mph", speed / 1.609) } else { format!("{speed:.0} km/h") }
}

/// The name of a day that begins at this moment: `Fri`.
fn day_name(at: i64, offset: i64) -> &'static str {
    // The first day of 1970 was a Thursday.
    &WEEKDAYS[((at + offset).div_euclid(86_400) + 3).rem_euclid(7) as usize][..3]
}

impl Weather {
    pub fn new(id: &str, week: bool) -> Self {
        Self { id: id.to_owned(), week, digits: Digits::new(), next: None }
    }

    fn city(&self, shell: &Shell) -> Option<City> {
        let panels = shell.panels.borrow();
        let zone = panels.dash.setting(&self.id, "zone");
        // Nothing was chosen yet: it is the city of the clock of the computer.
        if zone.is_empty() { cities::home().cloned() } else { Some(City { name: panels.dash.setting(&self.id, "city"), zone }) }
    }

    fn hours(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, report: &Report, fahrenheit: bool, w: f32) {
        let theme = &shell.theme;
        let now = &report.now;
        paint.centered(sky(now.code, now.light).0, Font::icons(56.0), [SIDE - 4.0, HEAD, 64.0, 104.0], theme.accent);
        self.digits.draw(shell, paint, passes, &degrees(now.heat, fahrenheit), 46.0, 86.0, HEAD, 104.0, theme.text);
        let lines = [("Feels", degrees(now.feels, fahrenheit)), ("Wind", wind(now.wind, fahrenheit)), ("Humidity", format!("{:.0}%", now.damp))];
        for (i, (name, text)) in lines.iter().enumerate() {
            let y = HEAD + 19.0 + i as f32 * 24.0;
            words_right(paint, text, SMALL, w - SIDE, y, 80.0, theme.text);
            words(paint, name, SMALL, w - SIDE - 134.0, y, theme.dull());
        }
        let top = HEAD + 104.0;
        rule(paint, theme, 0.0, top, w, false);
        let moment = Timestamp::now().as_second();
        let next = report.hours.iter().filter(|h| h.at > moment).step_by(STEP);
        let count = (((w - 16.0) / COLUMN) as usize).clamp(1, 8);
        let wide = (w - 16.0) / count as f32;
        for (i, hour) in next.take(count).enumerate() {
            let x = 8.0 + i as f32 * wide;
            let clock = (hour.at + report.offset).rem_euclid(86_400) / 60;
            paint.centered(&format!("{:02}:{:02}", clock / 60, clock % 60), Font::mono(SMALL), [x, top + 8.0, wide, 20.0], theme.dull());
            paint.centered(sky(hour.code, hour.light).0, Font::icons(24.0), [x, top + 30.0, wide, 28.0], theme.text);
            paint.centered(&degrees(hour.heat, fahrenheit), Font::mono(LETTERS), [x, top + 60.0, wide, 22.0], theme.text);
            if hour.rain >= LIKELY {
                paint.centered(&format!("{:.0}%", hour.rain), Font::mono(SMALL), [x, top + 84.0, wide, 20.0], theme.accent);
            }
        }
    }

    fn days(&self, shell: &Shell, paint: &mut Paint, report: &Report, fahrenheit: bool, w: f32) {
        let theme = &shell.theme;
        let moment = Timestamp::now().as_second();
        // Those that are over by now are left out.
        let days: Vec<_> = report.days.iter().filter(|d| d.at + 86_400 > moment).take(DAYS).collect();
        let low = days.iter().map(|d| d.low).fold(f32::MAX, f32::min);
        let high = days.iter().map(|d| d.high).fold(f32::MIN, f32::max);
        let span = (high - low).max(1.0);
        let tall = paint.measure("A", Font::mono(LETTERS))[1];
        let little = paint.measure("A", Font::mono(SMALL))[1];
        for (i, day) in days.into_iter().enumerate() {
            let y = HEAD + 6.0 + i as f32 * ROW;
            let line = y + (ROW - tall) / 2.0;
            let today = day.at <= moment;
            words(paint, if today { "Today" } else { day_name(day.at, report.offset) }, LETTERS, SIDE, line, if today { theme.text } else { theme.dull() });
            paint.centered(sky(day.code, true).0, Font::icons(24.0), [72.0, y, 32.0, ROW], theme.text);
            if day.rain >= LIKELY {
                words_right(paint, &format!("{:.0}%", day.rain), SMALL, 144.0, y + (ROW - little) / 2.0, 40.0, theme.accent);
            }
            words_right(paint, &degrees(day.low, fahrenheit), LETTERS, 196.0, line, 50.0, theme.dull());
            words_right(paint, &degrees(day.high, fahrenheit), LETTERS, w - SIDE, line, 50.0, theme.text);
            // Where the day stands in the week, from its coldest hour to its warmest.
            let bar = [208.0, y + ROW / 2.0 - 3.0, w - SIDE - 58.0 - 208.0, 6.0];
            paint.rect(bar, alpha(theme.text_dim, 0.25), 3.0);
            let from = (day.low - low) / span * bar[2];
            let long = ((day.high - day.low) / span * bar[2]).max(6.0);
            paint.rect([bar[0] + from.min(bar[2] - long), bar[1], long, bar[3]], theme.accent, 3.0);
        }
    }
}

impl Part for Weather {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        // What is typed into the settings is not finished while the sheet is there.
        let waits = shell.panels.borrow().sheet.is_some();
        if !waits && let Some(city) = self.city(shell) {
            let mut all = shell.weather.borrow_mut();
            if all.due(&city) {
                let (post, city) = (shell.post(), city.clone());
                std::thread::spawn(move || {
                    let report = weather::read(&city).map_err(|e| format!("{e:#}"));
                    post(Message::Weather(city, report));
                });
            }
            self.next = Some(Instant::now() + all.rest(&city));
        }
        self.digits.step(dt)
    }

    fn deadline(&self) -> Option<Instant> {
        // The hours go on as well.
        let minute = Instant::now() + Duration::from_secs(60);
        Some(self.next.map_or(minute, |next| next.min(minute)))
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        let Some(city) = self.city(shell) else {
            paint.centered("Choose a city in the edit mode", Font::mono(LETTERS), [0.0, 0.0, w, h], theme.dull());
            return;
        };
        let fahrenheit = shell.panels.borrow().dash.setting(&self.id, "unit") == "°F";
        let seen = shell.weather.borrow().seen(&city);
        let (told, tone) = match &seen {
            Seen::Shown(_, Some(at)) => {
                let at = time::at(*at);
                (format!("at {}:{}", at.hours(), at.minutes()), theme.error)
            }
            Seen::Shown(report, None) if !self.week => (sky(report.now.code, report.now.light).1.to_owned(), theme.accent),
            Seen::Shown(..) => ("Forecast".to_owned(), theme.accent),
            _ => (String::new(), theme.text),
        };
        words_right(paint, &told, LETTERS, w - SIDE, 13.0, 130.0, tone);
        let room = w - 2.0 * SIDE - words_width(paint, &told, LETTERS) - 12.0;
        let name = paint.elided(&city.name.to_uppercase(), Font::mono(LETTERS), room);
        words(paint, &name, LETTERS, SIDE, 13.0, theme.text);
        rule(paint, theme, 0.0, HEAD, w, false);
        match seen {
            Seen::Waits => paint.centered("...", Font::mono(LETTERS), [0.0, HEAD, w, h - HEAD], theme.dull()),
            Seen::Failed(error) => {
                words(paint, "No weather", LETTERS, SIDE, HEAD + 14.0, theme.error);
                paint.with_clip([0.0, HEAD, w, h - HEAD - 10.0], |paint| paint.paragraph(&error, Font::mono(SMALL), SIDE, HEAD + 44.0, w - 2.0 * SIDE, theme.dull()));
            }
            Seen::Shown(report, _) if self.week => self.days(shell, paint, &report, fahrenheit, w),
            Seen::Shown(report, _) => self.hours(shell, paint, passes, &report, fahrenheit, w),
        }
    }

    fn free(&mut self, renderer: &mut Renderer) {
        self.digits.free(renderer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn degrees_and_wind_are_told_in_two_ways() {
        assert_eq!(degrees(-0.4, false), "0°");
        assert_eq!(degrees(-12.6, false), "-13°");
        assert_eq!(degrees(20.0, true), "68°");
        assert_eq!((wind(16.09, false), wind(16.09, true)), ("16 km/h".into(), "10 mph".into()));
    }

    #[test]
    fn days_have_the_names_they_have_there() {
        // The midnight of Christmas Eve of 2026 in Berlin and in Tokyo.
        assert_eq!(day_name(1_798_066_800, 3600), "Thu");
        assert_eq!(day_name(1_798_038_000, 9 * 3600), "Thu");
    }
}
