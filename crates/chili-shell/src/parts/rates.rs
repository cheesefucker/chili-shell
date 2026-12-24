//! What money is worth: pairs of currencies and coins, each with its last week.

use std::time::Instant;

use chili_gfx::Pass;

use super::{Part, rule, words, words_right};
use crate::{
    shell::{Message, Shell},
    system::{
        kept::Seen,
        rates::{self, Quote, pairs, price},
        time,
    },
    ui::{
        paint::Paint,
        text::Font,
        theme::{Color, LETTERS, Theme, alpha, mix},
    },
};

const HEAD: f32 = 46.0;
const SIDE: f32 = 18.0;
const SMALL: f32 = 13.0;
const UP: Color = [0.30, 0.95, 0.50, 1.0];
const DOWN: Color = [1.0, 0.33, 0.40, 1.0];
/// One mark of a chart.
const BAR: f32 = 4.0;
pub const SIZE: [f32; 2] = [375.0, HEAD + 5.0 * 54.0 + 10.0];
/// What is there until somebody chooses.
pub const USUAL: &str = "EUR/USD, USD/RUB, BTC/USD, ETH/USD, SOL/USD";

pub struct Rates {
    id: String,
    next: Option<Instant>,
    shows: bool,
}

impl Rates {
    pub fn new(id: &str) -> Self {
        Self { id: id.to_owned(), next: None, shows: false }
    }

    fn wanted(&self, shell: &Shell) -> Vec<(String, String)> {
        pairs(&shell.panels.borrow().dash.setting(&self.id, "pairs"))
    }
}

fn key(pairs: &[(String, String)]) -> String {
    pairs.iter().map(|(from, to)| format!("{from}/{to}")).collect::<Vec<_>>().join(" ")
}

/// The heights of the bars from 0 to 1, between the least and the most of the week.
fn heights(past: &[f64], bars: usize) -> Vec<f32> {
    let low = past.iter().copied().fold(f64::MAX, f64::min);
    let high = past.iter().copied().fold(f64::MIN, f64::max);
    // What does not change stands in the middle.
    let level = |much: f64| if high > low { ((much - low) / (high - low)) as f32 } else { 0.5 };
    (0..bars)
        .map(|i| {
            let at = i as f64 / (bars.max(2) - 1) as f64 * (past.len() - 1) as f64;
            let (before, after) = (past[at.floor() as usize], past[at.ceil() as usize]);
            level(before + (after - before) * at.fract())
        })
        .collect()
}

fn chart(paint: &mut Paint, past: &[f64], [x, y, w, h]: [f32; 4], tone: Color, time: f32) {
    let bars = (w / BAR) as usize;
    // Light runs over it from time to time.
    let ray = (time * 0.35).fract() * 1.6 * bars as f32;
    for (i, level) in heights(past, bars).into_iter().enumerate() {
        let left = x + i as f32 * BAR;
        let top = (level * (h - 4.0) / 2.0).round() * 2.0;
        let near = (1.0 - (i as f32 - ray).abs() / 4.0).max(0.0);
        let late = 0.35 + 0.65 * i as f32 / bars as f32;
        paint.rect([left, y + h - top - 2.0, BAR - 1.0, top + 2.0], alpha(tone, 0.16 + 0.22 * near), 0.0);
        paint.rect([left, y + h - top - 4.0, BAR - 1.0, 3.0], alpha(mix(tone, [1.0; 4], near * 0.8), late.max(near)), 0.0);
    }
}

/// On a light screen the colours are darker.
fn readable(theme: &Theme, tone: Color) -> Color {
    let sum = |c: Color| c[0] + c[1] + c[2];
    if sum(theme.surface) > sum(theme.text) { mix(tone, [0.0, 0.0, 0.0, 1.0], 0.45) } else { tone }
}

fn row(shell: &Shell, paint: &mut Paint, quote: &Quote, [y, w, tall]: [f32; 3]) {
    let theme = &shell.theme;
    let line = paint.measure("A", Font::mono(LETTERS))[1];
    let small = paint.measure("A", Font::mono(SMALL))[1];
    let top = y + (tall - line - small - 3.0) / 2.0;
    let [wide, _] = words(paint, &quote.from, LETTERS, SIDE, top, theme.text);
    words(paint, &format!("/{}", quote.to), SMALL, SIDE + wide + 1.0, top + line - small - 1.0, theme.dull());
    let Some(now) = quote.now() else {
        words(paint, "Not known", SMALL, SIDE, top + line + 3.0, theme.error);
        return;
    };
    let change = quote.change();
    let tone = readable(theme, if change < 0.0 { DOWN } else { UP });
    let arrow = if change < 0.0 { "trending_down" } else { "trending_up" };
    paint.centered(arrow, Font::icons(16.0), [SIDE, top + line + 3.0, 16.0, small], tone);
    words(paint, &format!("{:.1}%", change.abs()), SMALL, SIDE + 21.0, top + line + 3.0, tone);
    let value = price(now);
    let big = paint.measure("A", Font::mono(19.0))[1];
    words_right(paint, &value, 19.0, w - SIDE, y + (tall - big) / 2.0, 124.0, theme.text);
    let left = SIDE + 98.0;
    chart(paint, &quote.past, [left, y + 7.0, w - SIDE - 132.0 - left, tall - 14.0], tone, shell.look.drift + y * 0.02);
}

impl Part for Rates {
    fn update(&mut self, shell: &Shell, _dt: f32) -> bool {
        // What is typed into the settings is not finished while the sheet is there.
        let waits = shell.panels.borrow().sheet.is_some();
        let wanted = self.wanted(shell);
        if !waits && !wanted.is_empty() {
            let key = key(&wanted);
            let mut all = shell.rates.borrow_mut();
            self.next = Some(Instant::now() + all.rest(&key));
            if all.due(&key) {
                let post = shell.post();
                std::thread::spawn(move || {
                    let quotes = rates::read(&wanted).map_err(|e| format!("{e:#}"));
                    post(Message::Rates(key, quotes));
                });
            }
        }
        self.shows
    }

    fn deadline(&self) -> Option<Instant> {
        self.next
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        let wanted = self.wanted(shell);
        words(paint, "Rates", LETTERS, SIDE, 13.0, theme.text);
        rule(paint, theme, 0.0, HEAD, w, false);
        let body = [0.0, HEAD, w, h - HEAD];
        if wanted.is_empty() {
            self.shows = false;
            paint.centered("Write some pairs in the edit mode", Font::mono(LETTERS), body, theme.dull());
            return;
        }
        let seen = shell.rates.borrow().seen(&key(&wanted));
        self.shows = matches!(seen, Seen::Shown(..));
        match seen {
            Seen::Waits => paint.centered("...", Font::mono(LETTERS), body, theme.dull()),
            Seen::Failed(error) => {
                words(paint, "No rates", LETTERS, SIDE, HEAD + 14.0, theme.error);
                paint.with_clip([0.0, HEAD, w, h - HEAD - 10.0], |paint| paint.paragraph(&error, Font::mono(SMALL), SIDE, HEAD + 44.0, w - 2.0 * SIDE, theme.dull()));
            }
            Seen::Shown(quotes, old) => {
                let (told, tone) = match old.map(time::at) {
                    Some(at) => (format!("at {}:{}", at.hours(), at.minutes()), theme.error),
                    None => ("A week".to_owned(), theme.accent),
                };
                words_right(paint, &told, LETTERS, w - SIDE, 13.0, 130.0, tone);
                let tall = ((h - HEAD - 10.0) / quotes.len() as f32).min(64.0);
                for (i, quote) in quotes.iter().enumerate() {
                    row(shell, paint, quote, [HEAD + 5.0 + i as f32 * tall, w, tall]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_stand_between_the_least_and_the_most() {
        assert_eq!(heights(&[1.0, 3.0, 2.0], 5), [0.0, 0.5, 1.0, 0.75, 0.5]);
        assert_eq!(heights(&[7.0, 7.0], 3), [0.5; 3]);
        assert_eq!(heights(&[7.0], 2), [0.5; 2]);
    }

    #[test]
    fn the_usual_pairs_are_pairs() {
        assert_eq!(key(&pairs(USUAL)), USUAL.replace(',', ""));
    }
}
