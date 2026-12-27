//! A timer. It is kept by the shell, so it rings with the dashboard closed too, see
//! `system/timers.rs`.

use std::time::{Duration, Instant};

use chili_gfx::{Pass, renderer::Renderer};

use super::{Digits, Part, memo::Hits, meter, rule, words, words_right};
use crate::{
    shell::Shell,
    system::{time, timers},
    ui::{button::Button, input::{Input, inside}, paint::Paint, theme::LETTERS},
};

const HEAD: f32 = 46.0;
const SIDE: f32 = 18.0;
const GAP: f32 = 8.0;
pub const SIZE: [f32; 2] = [375.0, 226.0];
/// Lengths to begin with, in minutes.
const USUAL: [i64; 4] = [5, 15, 25, 45];
/// The digits, where the wheel changes the minutes.
const FACE: [f32; 4] = [0.0, HEAD, 375.0, 84.0];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Set(i64),
    Add(i64),
    Start,
    Pause,
    Stop,
}

pub struct Timer {
    id: String,
    digits: Digits,
    hits: Hits<Hit>,
    runs: bool,
}

impl Timer {
    pub fn new(id: &str) -> Self {
        Self { id: id.to_owned(), digits: Digits::new(), hits: Hits::default(), runs: false }
    }

    fn change(&self, shell: &Shell, change: impl FnOnce(&mut timers::Timer)) {
        shell.timers.borrow_mut().change(&self.id, change);
    }
}

/// `4:59`, or `1:04:59`; a second that has begun counts.
fn clock(left: i64) -> String {
    let seconds = (left + 999) / 1000;
    let (hours, minutes, rest) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{rest:02}") } else { format!("{minutes:02}:{rest:02}") }
}

impl Part for Timer {
    fn update(&mut self, _shell: &Shell, dt: f32) -> bool {
        self.digits.step(dt)
    }

    fn deadline(&self) -> Option<Instant> {
        // The seconds change with the end of the timer and not with the clock, so it looks more often.
        self.runs.then(|| Instant::now() + Duration::from_millis(200))
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        let now = timers::now();
        match self.hits.feed(input) {
            Some(Hit::Set(minutes)) => self.change(shell, |t| t.set(minutes)),
            Some(Hit::Add(minutes)) => self.change(shell, |t| t.add(minutes)),
            Some(Hit::Start) => self.change(shell, |t| t.start(now)),
            Some(Hit::Pause) => self.change(shell, |t| t.pause(now)),
            Some(Hit::Stop) => self.change(shell, |t| t.set(t.long)),
            None => {}
        }
        if let Input::Scroll { dy, fingers: false } = input
            && self.hits.pointer.at.is_some_and(|p| inside(FACE, p))
        {
            let timer = shell.timers.borrow().get(&self.id);
            if !timer.runs() && !timer.rests() {
                self.change(shell, |t| t.set(t.long + if dy < 0.0 { 1 } else { -1 }));
            }
        }
        true
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        let timer = shell.timers.borrow().get(&self.id);
        let left = timer.left(timers::now());
        self.runs = timer.runs();
        let name = shell.panels.borrow().dash.setting(&self.id, "name");
        self.hits.rects.clear();
        let title = if name.is_empty() { "Timer" } else { &name };
        let title = paint.elided(&title.to_uppercase(), crate::ui::text::Font::mono(LETTERS), w - 2.0 * SIDE - 130.0);
        words(paint, &title, LETTERS, SIDE, 13.0, theme.text);
        let (told, tone) = match timer.end().map(time::at) {
            Some(end) => (format!("until {}:{}", end.hours(), end.minutes()), theme.accent),
            None if timer.over => ("Time is up".to_owned(), theme.accent),
            None if timer.rests() => ("Paused".to_owned(), theme.dull()),
            None => (format!("{} min", timer.long), theme.dull()),
        };
        words_right(paint, &told, LETTERS, w - SIDE, 13.0, 124.0, tone);
        rule(paint, theme, 0.0, HEAD, w, false);
        let text = clock(left);
        let size = if text.len() > 5 { 54.0 } else { 64.0 };
        self.digits.draw(shell, paint, passes, &text, size, 15.0, HEAD, FACE[3], if timer.over { theme.accent } else { theme.text });
        let part = 1.0 - left as f32 / (timer.long * 60_000) as f32;
        meter(paint, theme, [SIDE, HEAD + FACE[3] + 6.0, w - 2.0 * SIDE, 16.0], shell.look.drift, part, theme.pick_color());
        let active = timer.runs() || timer.rests();
        // Beside the digits is what goes on, and under them what to change.
        let main = match () {
            () if timer.runs() => ("pause", Hit::Pause),
            () if timer.over => ("restart_alt", Hit::Start),
            () => ("play", Hit::Start),
        };
        let y = HEAD + (FACE[3] - 44.0) / 2.0;
        self.hits.button(shell, paint, Button::icon(main.0), main.1, [w - SIDE - 44.0, y, 44.0, 44.0], true);
        if active {
            self.hits.button(shell, paint, Button::icon("close"), Hit::Stop, [w - SIDE - 96.0, y, 44.0, 44.0], true);
        }
        let labels: Vec<(String, Hit, bool)> = if active {
            [1, 5, 10].into_iter().map(|m| (format!("+{m} min"), Hit::Add(m), false)).collect()
        } else {
            USUAL.into_iter().map(|m| (m.to_string(), Hit::Set(m), !timer.over && timer.long == m)).collect()
        };
        let wide = (w - 2.0 * SIDE + GAP) / labels.len() as f32 - GAP;
        for (i, (text, hit, active)) in labels.iter().enumerate() {
            let mut button = Button::words(text);
            button.active = *active;
            self.hits.button(shell, paint, button, *hit, [SIDE + i as f32 * (wide + GAP), h - 50.0, wide, 34.0], true);
        }
    }

    fn free(&mut self, renderer: &mut Renderer) {
        self.digits.free(renderer);
    }
}

#[cfg(test)]
mod tests {
    use super::clock;

    #[test]
    fn the_time_that_is_left_is_told() {
        assert_eq!(clock(25 * 60_000), "25:00");
        assert_eq!(clock(59_001), "01:00");
        assert_eq!(clock(1), "00:01");
        assert_eq!(clock(0), "00:00");
        assert_eq!(clock(3_899_000), "1:04:59");
    }
}
