//! The weather of a city: now with the next hours, or the days of a week.

use std::time::{Duration, Instant};

use chili_gfx::{Pass, renderer::Renderer};
use jiff::Timestamp;

use super::{Digits, Part, rule, words, words_right, words_width};
use crate::{
    shell::{Message, Shell},
    system::{
        cities::{self, City},
        kept::Seen,
        time::{self, WEEKDAYS},
        weather::{self, Report, sky},
    },
    ui::{
        marks::Marks,
        paint::Paint,
        text::Font,
        theme::{Color, LETTERS, Theme, alpha, mix},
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
const ROW: f32 = 38.0;
const DAYS: usize = 7;
/// How tall the picture of the sky is, and the line of facts under it.
const SCENE: f32 = 132.0;
const FACTS: f32 = 56.0;
/// One mark of the bar of a day.
const BAR: f32 = 4.0;
const WATER: Color = [0.35, 0.80, 1.0, 1.0];

pub const NOW: [f32; 2] = [375.0, HEAD + SCENE + FACTS + 122.0];
pub const WEEK: [f32; 2] = [375.0, HEAD + DAYS as f32 * ROW + 12.0];

pub struct Weather {
    id: String,
    /// It shows the days, and not the hours.
    week: bool,
    digits: Digits,
    /// The weather has to be asked for again then.
    next: Option<Instant>,
    /// There is weather to be seen, and it moves.
    shows: bool,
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

/// The colour of a temperature in Celsius, from violet frost to red heat.
fn warmth(heat: f32) -> Color {
    const STEPS: [(f32, Color); 7] = [
        (-20.0, [0.72, 0.50, 1.0, 1.0]),
        (0.0, [0.35, 0.62, 1.0, 1.0]),
        (9.0, [0.25, 0.90, 0.90, 1.0]),
        (17.0, [0.45, 0.95, 0.42, 1.0]),
        (24.0, [1.0, 0.88, 0.25, 1.0]),
        (31.0, [1.0, 0.56, 0.16, 1.0]),
        (39.0, [1.0, 0.27, 0.30, 1.0]),
    ];
    let after = STEPS.iter().position(|(at, _)| heat < *at).unwrap_or(STEPS.len());
    match after {
        0 => STEPS[0].1,
        n if n == STEPS.len() => STEPS[n - 1].1,
        n => {
            let ((from, a), (to, b)) = (STEPS[n - 1], STEPS[n]);
            mix(a, b, (heat - from) / (to - from))
        }
    }
}

/// These colours shine on a dark screen; on a light one they are darker.
fn readable(theme: &Theme, tone: Color) -> Color {
    let light = theme.surface[0] + theme.surface[1] + theme.surface[2] > theme.text[0] + theme.text[1] + theme.text[2];
    if light { mix(tone, [0.0, 0.0, 0.0, 1.0], 0.5) } else { tone }
}

/// What the shader has to draw for a code: the clouds, the rain, the snow, the storm and the fog.
fn made_of(code: u32) -> [f32; 5] {
    match code {
        0 => [0.0; 5],
        1 | 2 => [0.5, 0.0, 0.0, 0.0, 0.0],
        45..=48 => [0.0, 0.0, 0.0, 0.0, 1.0],
        51..=57 => [1.0, 0.5, 0.0, 0.0, 0.0],
        61..=67 => [1.0, 1.0, 0.0, 0.0, 0.0],
        // Between showers the sun looks out.
        80..=82 => [0.5, 1.0, 0.0, 0.0, 0.0],
        71..=77 | 85 | 86 => [1.0, 0.0, 1.0, 0.0, 0.0],
        95..=99 => [1.0, 1.0, 0.0, 1.0, 0.0],
        _ => [1.0, 0.0, 0.0, 0.0, 0.0],
    }
}

/// The weather as a living picture: with the whole sky, or an icon of it.
fn draw_sky(paint: &mut Paint, theme: &Theme, rect: [f32; 4], time: f32, code: u32, light: bool, scene: bool) {
    let [cloud, rain, snow, storm, fog] = made_of(code);
    // The fog has neither the sun nor the moon in its icon.
    let cloud = if fog > 0.0 && !scene { 0.95 } else { cloud };
    Marks::new(theme, "weather").dot(if scene { 2.0 } else { 1.0 }).draw(paint, rect, |u| {
        u.float(time).float(if scene { 1.0 } else { 0.0 }).float(if light { 0.0 } else { 1.0 });
        u.float(cloud).float(rain).float(snow).float(storm).float(fog);
    });
}

/// The name of a day that begins at this moment: `Fri`.
fn day_name(at: i64, offset: i64) -> &'static str {
    // The first day of 1970 was a Thursday.
    &WEEKDAYS[((at + offset).div_euclid(86_400) + 3).rem_euclid(7) as usize][..3]
}

impl Weather {
    pub fn new(id: &str, week: bool) -> Self {
        Self { id: id.to_owned(), week, digits: Digits::new(), next: None, shows: false }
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
        draw_sky(paint, theme, [1.0, HEAD + 1.0, w - 2.0, SCENE], shell.look.drift, now.code, now.light, true);
        // The sky is as bright in every theme, and so are the letters over it.
        self.digits.draw(shell, paint, passes, &degrees(now.heat, fahrenheit), 60.0, SIDE + 2.0, HEAD, SCENE, [1.0; 4]);
        let top = HEAD + SCENE + 1.0;
        rule(paint, theme, 0.0, top, w, false);
        let third = (w - 16.0) / 3.0;
        let facts = [
            ("Feels", degrees(now.feels, fahrenheit), warmth(now.feels)),
            ("Wind", wind(now.wind, fahrenheit), [0.45, 0.95, 0.75, 1.0]),
            ("Humidity", format!("{:.0}%", now.damp), WATER),
        ];
        for (i, (name, text, tone)) in facts.iter().enumerate() {
            let x = 8.0 + i as f32 * third;
            paint.centered(&name.to_uppercase(), Font::mono(SMALL), [x, top + 8.0, third, 18.0], theme.dull());
            paint.centered(&text.to_uppercase(), Font::mono(LETTERS), [x, top + 27.0, third, 22.0], readable(theme, *tone));
        }
        let top = top + FACTS;
        rule(paint, theme, 0.0, top, w, false);
        let moment = Timestamp::now().as_second();
        let next = report.hours.iter().filter(|h| h.at > moment).step_by(STEP);
        let count = (((w - 16.0) / COLUMN) as usize).clamp(1, 8);
        let wide = (w - 16.0) / count as f32;
        for (i, hour) in next.take(count).enumerate() {
            let x = 8.0 + i as f32 * wide;
            let clock = (hour.at + report.offset).rem_euclid(86_400) / 60;
            paint.centered(&format!("{:02}:{:02}", clock / 60, clock % 60), Font::mono(SMALL), [x, top + 8.0, wide, 20.0], theme.dull());
            // They do not move in step.
            draw_sky(paint, theme, [x + (wide - 40.0) / 2.0, top + 28.0, 40.0, 40.0], shell.look.drift + i as f32 * 1.7, hour.code, hour.light, false);
            paint.centered(&degrees(hour.heat, fahrenheit), Font::mono(LETTERS), [x, top + 70.0, wide, 22.0], readable(theme, warmth(hour.heat)));
            if hour.rain >= LIKELY {
                paint.centered(&format!("{:.0}%", hour.rain), Font::mono(SMALL), [x, top + 93.0, wide, 20.0], readable(theme, WATER));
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
            draw_sky(paint, theme, [70.0, y, ROW, ROW], shell.look.drift + i as f32 * 1.7, day.code, true, false);
            if day.rain >= LIKELY {
                words_right(paint, &format!("{:.0}%", day.rain), SMALL, 146.0, y + (ROW - little) / 2.0, 40.0, readable(theme, WATER));
            }
            words_right(paint, &degrees(day.low, fahrenheit), LETTERS, 196.0, line, 50.0, theme.dull());
            words_right(paint, &degrees(day.high, fahrenheit), LETTERS, w - SIDE, line, 50.0, theme.text);
            // Where the day stands in the week, from its coldest hour to its warmest, in bars of light.
            let bar = [208.0, y + ROW / 2.0 - 5.0, w - SIDE - 58.0 - 208.0, 10.0];
            for step in 0..(bar[2] / BAR) as usize {
                let heat = low + (step as f32 + 0.5) * BAR / bar[2] * span;
                let on = heat >= day.low - span * BAR / bar[2] && heat <= day.high + span * BAR / bar[2];
                let tone = if on { warmth(heat) } else { alpha(theme.text_dim, 0.22) };
                paint.rect([bar[0] + step as f32 * BAR, bar[1], BAR - 1.0, bar[3]], tone, 0.0);
            }
        }
    }
}

impl Part for Weather {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        // What is typed into the settings is not finished while the sheet is there.
        let waits = shell.panels.borrow().sheet.is_some();
        if !waits && let Some(city) = self.city(shell) {
            let key = weather::key(&city);
            let mut all = shell.weather.borrow_mut();
            self.next = Some(Instant::now() + all.rest(&key));
            if all.due(&key) {
                let post = shell.post();
                std::thread::spawn(move || {
                    let report = weather::read(&city).map_err(|e| format!("{e:#}"));
                    post(Message::Weather(key, report));
                });
            }
        }
        self.digits.step(dt);
        // The sky is never still.
        self.shows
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
        let seen = shell.weather.borrow().seen(&weather::key(&city));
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
        self.shows = matches!(seen, Seen::Shown(..));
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
    fn warmth_goes_from_violet_to_red() {
        assert_eq!(warmth(-50.0), [0.72, 0.50, 1.0, 1.0]);
        assert_eq!(warmth(0.0), [0.35, 0.62, 1.0, 1.0]);
        assert_eq!(warmth(60.0), [1.0, 0.27, 0.30, 1.0]);
        assert!(warmth(28.0)[1] < warmth(24.0)[1]);
    }

    #[test]
    fn days_have_the_names_they_have_there() {
        // The midnight of Christmas Eve of 2026 in Berlin and in Tokyo.
        assert_eq!(day_name(1_798_066_800, 3600), "Thu");
        assert_eq!(day_name(1_798_038_000, 9 * 3600), "Thu");
    }
}
