//! The line that takes a password. The lock, the login and the dialog of polkit have the same one.

use crate::{
    parts::{words, words_width},
    shell::Shell,
    ui::{
        input::inside,
        motion::{LINEAR, Tween},
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS},
    },
};

pub const WIDE: f32 = 420.0;
pub const TALL: f32 = 60.0;
/// A cell of the field, and the room after it.
const CELL: f32 = 10.0;
const APART: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Touch {
    Submit,
    /// The keys of the screen come or go.
    Keys,
}

/// What is written on it.
pub struct Face<'a> {
    /// The last word was wrong.
    pub wrong: bool,
    pub hint: &'a str,
    /// What was typed, where it may be seen.
    pub echo: Option<&'a str>,
    /// The keys of the screen are there.
    pub keys: bool,
    pub enabled: bool,
}

pub struct Gate {
    typed: usize,
    pulse: Tween,
    busy: bool,
}

impl Gate {
    pub fn new() -> Self {
        Self {
            typed: 0,
            pulse: Tween::new(1.0, 0.35, LINEAR),
            busy: false,
        }
    }

    /// How many keys were typed, and whether they are being checked.
    pub fn feed(&mut self, typed: usize, busy: bool) {
        if typed > self.typed {
            self.pulse.jump(0.0);
            self.pulse.set(1.0);
        }
        self.typed = typed;
        self.busy = busy;
    }

    pub fn update(&mut self, dt: f32) -> bool {
        self.pulse.step(dt)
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
            paint.label(&hint, Font::mono(LETTERS), left + CELL + 10.0, y + (h - tall) / 2.0, if face.wrong { theme.error } else { theme.dull() });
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

    /// Draws it into a rectangle. Returns what can be touched.
    pub fn draw(&self, shell: &Shell, paint: &mut Paint, rect: [f32; 4], face: &Face, at: Option<[f32; 2]>) -> Vec<(Touch, [f32; 4])> {
        let theme = &shell.theme;
        let [x, y, w, h] = rect;
        let mut hits = Vec::new();
        let mut right = x + w - 10.0;
        let ready = face.enabled && !self.busy && self.typed > 0;
        for (icon, touch, shown) in [
            (if self.busy { "hourglass_top" } else { "arrow_forward" }, Touch::Submit, ready || self.busy),
            ("keyboard", Touch::Keys, shell.tablet() || face.keys),
        ] {
            if !shown {
                continue;
            }
            let button = [right - 40.0, y + (h - 40.0) / 2.0, 40.0, 40.0];
            let over = at.is_some_and(|p| inside(button, p));
            if over {
                paint.rect(button, theme.hover(), RADIUS);
            }
            paint.centered(icon, Font::icons(20.0), button, if over { theme.text } else { theme.dull() });
            if touch == Touch::Keys || ready {
                hits.push((touch, button));
            }
            right -= 44.0;
        }
        if shell.state.caps_lock {
            paint.centered("keyboard_capslock", Font::icons(20.0), [right - 30.0, y, 20.0, h], theme.error);
            right -= 32.0;
        }
        let layout = &shell.hypr.layout;
        if !layout.is_empty() {
            let wide = words_width(paint, layout, LETTERS);
            let tall = paint.measure("A", Font::mono(LETTERS))[1];
            words(paint, layout, LETTERS, right - 8.0 - wide, y + (h - tall) / 2.0, theme.dull());
            right -= wide + 16.0;
        }
        self.cells(shell, paint, [x + 18.0, y, right - x - 18.0 - 6.0, h], face);
        hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_rests_when_nobody_types() {
        let mut gate = Gate::new();
        assert!(!gate.update(1.0 / 60.0));
        gate.feed(3, false);
        assert!(gate.update(1.0 / 60.0));
        while gate.update(1.0 / 60.0) {}
        gate.feed(2, true);
        assert!(!gate.update(1.0 / 60.0));
    }
}
