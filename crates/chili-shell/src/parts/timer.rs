//! A timer. It is kept by the shell, so it rings with the dashboard closed too, see
//! `system/timers.rs`.

use std::time::{Duration, Instant};

use chili_gfx::{Pass, renderer::Renderer};
use chili_ipc::{Request, Visibility};

use super::{Digits, Part, memo::Hits, meter, rule, words, words_right};
use crate::{
    shell::Shell,
    system::{time, timers},
    ui::{button::Button, input::{Input, Key, Keysym, inside}, paint::Paint, theme::{LETTERS, RADIUS}},
};

const HEAD: f32 = 46.0;
const SIDE: f32 = 18.0;
const GAP: f32 = 8.0;
pub const SIZE: [f32; 2] = [375.0, 226.0];
/// Lengths to begin with, in minutes.
const USUAL: [i64; 4] = [5, 15, 25, 45];
/// The digits, where the wheel changes the minutes and a click begins to write.
const FACE: [f32; 4] = [0.0, HEAD, 375.0, 84.0];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Set(i64),
    Add(i64),
    /// The digits: they are written, or taken as they are.
    Face,
    Leave,
    Start,
    Pause,
    Stop,
}

pub struct Timer {
    id: String,
    digits: Digits,
    hits: Hits<Hit>,
    runs: bool,
    /// The digits that are being written, without what stands between them.
    draft: Option<String>,
}

impl Timer {
    pub fn new(id: &str) -> Self {
        Self { id: id.to_owned(), digits: Digits::new(), hits: Hits::default(), runs: false, draft: None }
    }

    fn change(&self, shell: &Shell, change: impl FnOnce(&mut timers::Timer)) {
        shell.timers.borrow_mut().change(&self.id, change);
    }

    /// What was written becomes the length; an empty line leaves the old one.
    fn take(&mut self, shell: &Shell) {
        if let Some(seconds) = self.draft.take().map(|d| written(&d)).filter(|s| *s > 0) {
            self.change(shell, |t| t.set(seconds));
        }
    }

    fn keyboard(&self, shell: &Shell, keyboard: Visibility) {
        if shell.tablet() {
            shell.ask(Request::Keyboard { keyboard });
        }
    }
}

/// Hours, minutes and seconds of the digits; they come from the right, as on a microwave oven.
fn parts(draft: &str) -> [i64; 3] {
    let all: i64 = draft.parse().unwrap_or(0);
    [all / 10_000, all / 100 % 100, all % 100]
}

/// The digits that are written, in seconds: `130` is a minute and a half, and so is `90`.
fn written(draft: &str) -> i64 {
    let [hours, minutes, seconds] = parts(draft);
    hours * 3600 + minutes * 60 + seconds
}

/// `25 min`, `45 s` or `1 min 30 s`.
pub fn span(seconds: i64) -> String {
    match (seconds / 60, seconds % 60) {
        (0, rest) => format!("{rest} s"),
        (minutes, 0) => format!("{minutes} min"),
        (minutes, rest) => format!("{minutes} min {rest} s"),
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
            Some(Hit::Set(minutes)) => {
                self.escape(shell);
                self.change(shell, |t| t.set(minutes * 60));
            }
            Some(Hit::Face) if self.draft.is_some() => {
                self.take(shell);
                self.keyboard(shell, Visibility::Hide);
            }
            Some(Hit::Face) => {
                self.draft = Some(String::new());
                self.keyboard(shell, Visibility::Show);
            }
            Some(Hit::Leave) => {
                self.escape(shell);
            }
            Some(Hit::Add(minutes)) => self.change(shell, |t| t.add(minutes)),
            Some(Hit::Start) => {
                if self.draft.is_some() {
                    self.take(shell);
                    self.keyboard(shell, Visibility::Hide);
                }
                self.change(shell, |t| t.start(now));
            }
            Some(Hit::Pause) => self.change(shell, |t| t.pause(now)),
            Some(Hit::Stop) => self.change(shell, |t| t.set(t.length())),
            None => {}
        }
        if let Input::Scroll { dy, fingers: false } = input
            && self.draft.is_none()
            && self.hits.pointer.at.is_some_and(|p| inside(FACE, p))
        {
            let timer = shell.timers.borrow().get(&self.id);
            if !timer.runs() && !timer.rests() {
                self.change(shell, |t| t.set(t.length() + if dy < 0.0 { 60 } else { -60 }));
            }
        }
        true
    }

    fn typing(&self) -> bool {
        self.draft.is_some()
    }

    fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        let Some(draft) = &mut self.draft else { return false };
        match key.sym {
            Keysym::Return | Keysym::KP_Enter => {
                self.take(shell);
                self.keyboard(shell, Visibility::Hide);
                self.change(shell, |t| t.start(timers::now()));
            }
            Keysym::Escape => return self.escape(shell),
            Keysym::BackSpace if key.ctrl => draft.clear(),
            Keysym::BackSpace => {
                draft.pop();
            }
            _ if key.ctrl || key.alt => return false,
            _ => {
                let digits = key.text.iter().flat_map(|text| text.chars()).filter(char::is_ascii_digit);
                for digit in digits {
                    // A zero before the others says nothing.
                    if draft.len() < 6 && (digit != '0' || !draft.is_empty()) {
                        draft.push(digit);
                    }
                }
                // The arrows and Tab turn the pages.
                return key.text.as_ref().is_some_and(|text| text.chars().any(|c| !c.is_control()));
            }
        }
        true
    }

    fn escape(&mut self, shell: &Shell) -> bool {
        let wrote = self.draft.take().is_some();
        if wrote {
            self.keyboard(shell, Visibility::Hide);
        }
        wrote
    }

    fn close(&mut self, _shell: &Shell) {
        self.draft = None;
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
            _ if self.draft.is_some() => ("h : min : s".to_owned(), theme.accent),
            Some(end) => (format!("until {}:{}", end.hours(), end.minutes()), theme.accent),
            None if timer.over => ("Time is up".to_owned(), theme.accent),
            None if timer.rests() => ("Paused".to_owned(), theme.dull()),
            None => (span(timer.length()), theme.dull()),
        };
        words_right(paint, &told, LETTERS, w - SIDE, 13.0, 124.0, tone);
        rule(paint, theme, 0.0, HEAD, w, false);
        let text = match &self.draft {
            Some(draft) => {
                let [hours, minutes, seconds] = parts(draft);
                if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes:02}:{seconds:02}") }
            }
            None => clock(left),
        };
        let size = match text.len() {
            ..=5 => 64.0,
            6 | 7 => 54.0,
            _ => 46.0,
        };
        let active = timer.runs() || timer.rests();
        // The buttons are to the right of them.
        let face = [8.0, HEAD + 6.0, w - SIDE - 96.0 - 16.0, FACE[3] - 12.0];
        if self.draft.is_some() {
            paint.outline(face, theme.field(), theme.accent, 1.0, RADIUS);
        } else if !active && self.hits.pointer.at.is_some_and(|p| inside(face, p)) {
            paint.rect(face, theme.hover(), RADIUS);
        }
        self.digits.draw(shell, paint, passes, &text, size, 15.0, HEAD, FACE[3], if timer.over || self.draft.is_some() { theme.accent } else { theme.text });
        let part = 1.0 - left as f32 / (timer.length() * 1000) as f32;
        meter(paint, theme, [SIDE, HEAD + FACE[3] + 6.0, w - 2.0 * SIDE, 16.0], shell.look.drift, part, theme.pick_color());
        // Beside the digits is what goes on, and under them what to change.
        let main = match () {
            () if timer.runs() => ("pause", Hit::Pause),
            () if timer.over && self.draft.is_none() => ("restart_alt", Hit::Start),
            () => ("play", Hit::Start),
        };
        let y = HEAD + (FACE[3] - 44.0) / 2.0;
        self.hits.button(shell, paint, Button::icon(main.0), main.1, [w - SIDE - 44.0, y, 44.0, 44.0], true);
        if active {
            self.hits.button(shell, paint, Button::icon("close"), Hit::Stop, [w - SIDE - 96.0, y, 44.0, 44.0], true);
        } else if self.draft.is_some() {
            self.hits.button(shell, paint, Button::icon("close"), Hit::Leave, [w - SIDE - 96.0, y, 44.0, 44.0], true);
        }
        if !active {
            self.hits.rects.push((Hit::Face, face));
        }
        let labels: Vec<(String, Hit, bool)> = if active {
            [1, 5, 10].into_iter().map(|m| (format!("+{m} min"), Hit::Add(m), false)).collect()
        } else {
            USUAL.into_iter().map(|m| (m.to_string(), Hit::Set(m), !timer.over && self.draft.is_none() && timer.length() == m * 60)).collect()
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
    use super::{clock, span, written};

    #[test]
    fn the_time_that_is_left_is_told() {
        assert_eq!(clock(25 * 60_000), "25:00");
        assert_eq!(clock(59_001), "01:00");
        assert_eq!(clock(1), "00:01");
        assert_eq!(clock(0), "00:00");
        assert_eq!(clock(3_899_000), "1:04:59");
    }

    #[test]
    fn the_digits_come_from_the_right() {
        assert_eq!(written(""), 0);
        assert_eq!(written("7"), 7);
        assert_eq!(written("90"), 90);
        assert_eq!(written("130"), 90);
        assert_eq!(written("10459"), 3899);
    }

    #[test]
    fn a_length_is_told() {
        assert_eq!([span(45), span(90), span(1500)], ["45 s", "1 min 30 s", "25 min"]);
    }
}
