//! What stands between a password and what it opens: a dial that feels every key, and the field under
//! it. The lock, the login and the dialog of polkit have the same one.

use std::time::Instant;

use crate::{
    parts::{rule, words, words_width},
    shell::Shell,
    ui::{
        input::inside,
        marks::{Marks, charge},
        motion::{LINEAR, Spring, Tween},
        paint::Paint,
        text::Font,
        theme::{Color, LETTERS, RADIUS, Theme},
    },
};

pub const WIDE: f32 = 420.0;
pub const TALL: f32 = 346.0;
/// Without the dial, where there is no room for it.
pub const SHORT: f32 = HEAD + 38.0 + FIELD;
pub const HEAD: f32 = 44.0;
pub const FIELD: f32 = 60.0;
const DIAL: f32 = 176.0;
/// A cell of the field, and the room after it.
const CELL: f32 = 10.0;
const APART: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Touch {
    Submit,
    /// The keys of the screen come or go.
    Keys,
    /// The one before, and the one after the name.
    Before,
    After,
}

/// What is written on it.
pub struct Face<'a> {
    pub title: &'a str,
    pub icon: &'a str,
    pub name: &'a str,
    /// There are other names to choose from.
    pub several: bool,
    pub status: &'a str,
    /// The status is bad news.
    pub wrong: bool,
    pub hint: &'a str,
    /// What was typed, where it may be seen.
    pub echo: Option<&'a str>,
    /// The keys of the screen are there.
    pub keys: bool,
    pub enabled: bool,
}

pub struct Gate {
    count: Spring,
    typed: usize,
    pulse: Tween,
    work: Spring,
    busy: bool,
    turn: f32,
    fault: Tween,
    refused: Option<Instant>,
    open: Spring,
}

impl Gate {
    pub fn new() -> Self {
        Self {
            count: Spring::new(0.0, 700.0, 40.0).precision(0.02),
            typed: 0,
            pulse: Tween::new(1.0, 0.6, LINEAR),
            work: Spring::new(0.0, 160.0, 24.0).precision(0.004),
            busy: false,
            turn: 0.0,
            fault: Tween::new(0.0, 0.7, LINEAR),
            refused: None,
            open: Spring::new(0.0, 420.0, 26.0).precision(0.004),
        }
    }

    /// How many keys were typed, whether they are being checked, and when they were wrong last.
    pub fn feed(&mut self, typed: usize, busy: bool, refused: Option<Instant>) {
        if typed != self.typed {
            // It fills with a wave, and empties without one.
            if typed > self.typed {
                self.pulse.jump(0.0);
                self.pulse.set(1.0);
            }
            self.typed = typed;
            self.count.set(typed as f32);
        }
        self.busy = busy;
        self.work.set(if busy { 1.0 } else { 0.0 });
        if refused != self.refused {
            self.refused = refused;
            if refused.is_some() {
                self.fault.jump(1.0);
                self.fault.set(0.0);
            }
        }
    }

    /// The word was right, or it is shut again.
    pub fn set_open(&mut self, open: bool) {
        self.open.set(if open { 1.0 } else { 0.0 });
    }

    pub fn update(&mut self, dt: f32) -> bool {
        let moving = self.count.step(dt)
            | self.pulse.step(dt)
            | self.work.step(dt)
            | self.fault.step(dt)
            | self.open.step(dt);
        if self.busy || self.work.moving() {
            self.turn = (self.turn + dt.min(0.05) * 0.9 * self.work.value.max(0.0)).rem_euclid(1.0);
        }
        moving || self.busy
    }

    fn dial(&self, shell: &Shell, paint: &mut Paint, rect: [f32; 4], icon: &str) {
        let theme = &shell.theme;
        let time = shell.look.drift;
        let second = shell.now.second as f32 / 60.0;
        Marks::new(theme, "dial").fill(theme.error).draw(paint, rect, |u| {
            u.float(time)
                .float(self.turn + time * 0.02)
                .float(self.count.value.max(0.0))
                .float(self.pulse.value)
                .float(self.work.value.clamp(0.0, 1.0))
                .float(self.fault.value)
                .float(self.open.value.clamp(0.0, 1.2))
                .float(second);
        });
        let (icon, tone) = if self.open.target > 0.0 {
            ("check", theme.accent)
        } else if self.fault.value > 0.0 {
            ("close", theme.error)
        } else {
            (icon, theme.text)
        };
        // On whole dots of the dial.
        paint.centered(icon, Font::icons(40.0), rect, tone);
    }

    /// The marks of what was typed, and the caret after them.
    fn cells(&self, shell: &Shell, paint: &mut Paint, rect: [f32; 4], face: &Face) {
        let theme = &shell.theme;
        let [x, y, w, h] = rect;
        let font = Font::mono(23.0);
        let line = paint.measure(">", font);
        paint.label(">", font, x, y + (h - line[1]) / 2.0, if face.wrong { theme.error } else { theme.accent });
        let left = x + line[0] + 8.0;
        let room = w - (left - x);
        let ink = if self.busy { theme.text_dim } else { theme.text };
        let caret = |at: f32| [at, y + (h - 24.0) / 2.0, CELL, 24.0];
        let lit = face.enabled && !self.busy && {
            // It blinks with the clock of moving things, and burns when that stands.
            let still = shell.system.on_battery || theme.motion() == 0.0;
            still || self.pulse.moving() || shell.look.time.fract() < 0.6
        };
        if self.typed == 0 {
            if lit {
                paint.rect(caret(left), theme.accent, 0.0);
            }
            let hint = face.hint.to_uppercase();
            let tall = paint.measure(&hint, Font::mono(LETTERS))[1];
            paint.label(&hint, Font::mono(LETTERS), left + CELL + 10.0, y + (h - tall) / 2.0, theme.dull());
            return;
        }
        if let Some(text) = face.echo {
            let size = paint.measure(text, font);
            let back = (size[0] + CELL + 4.0 - room).max(0.0);
            paint.with_clip([left, y, room, h], |paint| {
                paint.label(text, font, left - back, y + (h - size[1]) / 2.0, ink);
            });
            if lit {
                paint.rect(caret(left - back + size[0] + 4.0), theme.accent, 0.0);
            }
            return;
        }
        // The last ones, if there are too many.
        let most = ((room - CELL) / (CELL + APART)).floor().max(1.0) as usize;
        let shown = self.typed.min(most);
        for i in 0..shown {
            // The newest one jumps out of the line.
            let fresh = if i + 1 == shown { 1.0 - self.pulse.value } else { 0.0 };
            let tall = (18.0 + 10.0 * fresh * fresh).round();
            let at = [left + i as f32 * (CELL + APART), y + ((h - tall) / 2.0).round(), CELL, tall];
            paint.rect(at, if fresh > 0.4 { theme.accent } else { ink }, 0.0);
        }
        if lit {
            // Thin, or it would look like one more of them.
            let at = caret(left + shown as f32 * (CELL + APART) + 2.0);
            paint.rect([at[0], at[1], 3.0, at[3]], theme.accent, 0.0);
        }
    }

    /// Draws it in a block of this size. Returns what can be touched, in its coordinates.
    pub fn draw(&self, shell: &Shell, paint: &mut Paint, size: [f32; 2], face: &Face, at: Option<[f32; 2]>) -> Vec<(Touch, [f32; 4])> {
        let theme = &shell.theme;
        let [w, h] = size;
        let mut hits = Vec::new();
        let over = |rect: [f32; 4]| at.is_some_and(|p| inside(rect, p));
        head(paint, theme, w, face.icon, face.title);
        let mut right = w - 18.0;
        let layout = &shell.hypr.layout;
        right -= words_width(paint, layout, LETTERS);
        let top = (HEAD - paint.measure("A", Font::mono(LETTERS))[1]) / 2.0;
        words(paint, layout, LETTERS, right, top, theme.dull());
        if shell.state.caps_lock {
            paint.centered("keyboard_capslock", Font::icons(20.0), [right - 30.0, 0.0, 20.0, HEAD], theme.error);
        }
        let low = h - FIELD;
        let tall = h >= TALL;
        let status = if face.wrong { theme.error } else { theme.text_dim };
        if tall {
            self.dial(shell, paint, [14.0, HEAD + 8.0, w - 28.0, DIAL], face.icon);
            let y = HEAD + 8.0 + DIAL + 6.0;
            let name = face.name.to_uppercase();
            paint.centered(&name, Font::mono(23.0), [0.0, y, w, 28.0], theme.text);
            if face.several {
                let half = (paint.measure(&name, Font::mono(23.0))[0] / 2.0 + 34.0).min(w / 2.0 - 24.0);
                for (icon, middle, touch) in [("chevron_left", w / 2.0 - half, Touch::Before), ("chevron_right", w / 2.0 + half, Touch::After)] {
                    let rect = [(middle - 18.0).round(), y - 4.0, 36.0, 36.0];
                    if over(rect) {
                        paint.rect(rect, theme.hover(), RADIUS);
                    }
                    paint.centered(icon, Font::icons(20.0), rect, if over(rect) { theme.text } else { theme.dull() });
                    hits.push((touch, rect));
                }
            }
            line(paint, face.status, [18.0, y + 28.0, w - 36.0, 22.0], status);
        } else {
            line(paint, if face.status.is_empty() { face.name } else { face.status }, [18.0, HEAD, w - 36.0, low - HEAD], status);
        }
        rule(paint, theme, 0.0, low, w, false);
        let button = |i: f32| [w - 10.0 - 40.0 - i * 44.0, low + 10.0, 40.0, 40.0];
        let ready = face.enabled && !self.busy && self.typed > 0;
        let submit = button(0.0);
        if ready {
            charge(paint, theme, shell.look.drift, submit, RADIUS);
        }
        paint.centered(
            if self.busy { "hourglass_top" } else { "arrow_forward" },
            Font::icons(20.0),
            submit,
            if ready { theme.text } else { theme.dull() },
        );
        if ready {
            hits.push((Touch::Submit, submit));
        }
        let keys = button(1.0);
        if face.keys || over(keys) {
            paint.rect(keys, theme.hover(), RADIUS);
        }
        paint.centered("keyboard", Font::icons(20.0), keys, if face.keys || over(keys) { theme.text } else { theme.dull() });
        hits.push((Touch::Keys, keys));
        self.cells(shell, paint, [18.0, low, keys[0] - 18.0 - 10.0, FIELD], face);
        hits
    }
}

/// The head of an instrument: an icon, its name, and a line under them.
pub fn head(paint: &mut Paint, theme: &Theme, width: f32, icon: &str, title: &str) {
    let top = (HEAD - paint.measure("A", Font::mono(LETTERS))[1]) / 2.0;
    paint.centered(icon, Font::icons(20.0), [16.0, 0.0, 20.0, HEAD], theme.accent);
    words(paint, title, LETTERS, 46.0, top, theme.text);
    rule(paint, theme, 0.0, HEAD, width, false);
}

/// Words in the middle of a rectangle, cut where they do not fit.
fn line(paint: &mut Paint, text: &str, rect: [f32; 4], tone: Color) {
    let text = paint.elided(&text.to_uppercase(), Font::mono(LETTERS), rect[2]);
    paint.centered(&text, Font::mono(LETTERS), rect, tone);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rest(gate: &mut Gate) {
        for _ in 0..600 {
            if !gate.update(1.0 / 60.0) {
                return;
            }
        }
        panic!("it never rests");
    }

    #[test]
    fn it_rests_when_nobody_types() {
        let mut gate = Gate::new();
        assert!(!gate.update(1.0 / 60.0));
        gate.feed(3, false, None);
        assert!(gate.update(1.0 / 60.0));
        rest(&mut gate);
        assert_eq!(gate.count.value, 3.0);
        gate.feed(3, true, None);
        for _ in 0..600 {
            assert!(gate.update(1.0 / 60.0));
        }
        gate.feed(0, false, Some(Instant::now()));
        assert!(gate.fault.value > 0.9);
        rest(&mut gate);
        assert_eq!(gate.fault.value, 0.0);
    }

    #[test]
    fn an_old_refusal_is_not_shown_twice() {
        let mut gate = Gate::new();
        let when = Some(Instant::now());
        gate.feed(0, false, when);
        rest(&mut gate);
        gate.feed(1, false, when);
        assert_eq!(gate.fault.value, 0.0);
    }
}
