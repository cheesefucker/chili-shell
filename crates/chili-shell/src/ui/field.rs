use std::time::{Duration, Instant};

use super::{
    input::{Key, Keysym},
    paint::Paint,
    text::Font,
    theme::{LETTERS, RADIUS, Theme},
};

/// What a key did to a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    Nothing,
    Moved,
    Changed,
    Accepted,
}

/// One line of text to type, after a prompt.
#[derive(Default)]
pub struct Field {
    pub text: String,
    /// Where the caret is, in bytes.
    pub caret: usize,
    pub secret: bool,
    pub failed: bool,
    /// The caret blinks from here.
    typed: Option<Instant>,
    /// How far the text is pushed left to keep the caret in sight.
    shift: f32,
}

const BLINK: Duration = Duration::from_millis(560);

impl Field {
    pub fn secret() -> Self {
        Self {
            secret: true,
            ..Self::default()
        }
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.caret = 0;
        self.shift = 0.0;
    }

    pub fn set(&mut self, text: &str) {
        self.text = text.to_owned();
        self.caret = self.text.len();
    }

    fn before(&self, at: usize) -> usize {
        self.text[..at].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn after(&self, at: usize) -> usize {
        self.text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
    }

    /// The beginning of the word before the caret.
    fn word_before(&self) -> usize {
        let head = &self.text[..self.caret];
        let trimmed = head.trim_end();
        trimmed
            .rfind(|c: char| c.is_whitespace() || c == '/' || c == '-')
            .map_or(0, |i| i + 1)
            .min(trimmed.len())
    }

    pub fn key(&mut self, key: &Key) -> Edit {
        self.typed = Some(Instant::now());
        let edit = match key.sym {
            Keysym::Return | Keysym::KP_Enter => return Edit::Accepted,
            Keysym::BackSpace if self.caret > 0 => {
                let from = if key.ctrl { self.word_before() } else { self.before(self.caret) };
                self.text.replace_range(from..self.caret, "");
                self.caret = from;
                Edit::Changed
            }
            Keysym::Delete if self.caret < self.text.len() => {
                let to = self.after(self.caret);
                self.text.replace_range(self.caret..to, "");
                Edit::Changed
            }
            Keysym::Left if self.caret > 0 => {
                self.caret = if key.ctrl { self.word_before() } else { self.before(self.caret) };
                Edit::Moved
            }
            Keysym::Right if self.caret < self.text.len() => {
                self.caret = self.after(self.caret);
                Edit::Moved
            }
            Keysym::Home => {
                self.caret = 0;
                Edit::Moved
            }
            Keysym::End => {
                self.caret = self.text.len();
                Edit::Moved
            }
            _ if key.ctrl && key.sym == Keysym::a => {
                self.caret = self.text.len();
                Edit::Moved
            }
            _ if key.ctrl && key.sym == Keysym::u => {
                self.text.replace_range(..self.caret, "");
                self.caret = 0;
                Edit::Changed
            }
            _ if key.ctrl || key.alt => Edit::Nothing,
            _ => match &key.text {
                Some(text) if !text.is_empty() => {
                    self.text.insert_str(self.caret, text);
                    self.caret += text.len();
                    Edit::Changed
                }
                _ => Edit::Nothing,
            },
        };
        if self.failed && edit == Edit::Changed {
            self.failed = false;
        }
        edit
    }

    /// When the caret blinks next.
    pub fn deadline(&self, focused: bool) -> Option<Instant> {
        if !focused || self.secret {
            return None;
        }
        let since = self.typed.map_or(Duration::ZERO, |t| t.elapsed());
        let left = BLINK.as_millis() as u64 - (since.as_millis() as u64 % BLINK.as_millis() as u64);
        Some(Instant::now() + Duration::from_millis(left))
    }

    fn lit(&self) -> bool {
        let since = self.typed.map_or(Duration::ZERO, |t| t.elapsed());
        (since.as_millis() / BLINK.as_millis()) % 2 == 0
    }

    pub fn draw(&mut self, paint: &mut Paint, theme: &Theme, rect: [f32; 4], zoom: f32, placeholder: &str, focused: bool) {
        let [x, y, w, h] = rect;
        let font = Font::mono(LETTERS * zoom);
        let tone = if self.failed { theme.error } else { theme.accent };
        let prompt = paint.measure(">", font);
        paint.label(">", font, x, y + (h - prompt[1]) / 2.0, tone);
        let left = x + prompt[0] + 4.0 * zoom;
        let room = (w - (left - x)).max(0.0);
        if self.secret {
            let count = self.text.chars().count() as f32;
            let dots = (count * 8.0).min(room);
            if dots > 0.0 {
                paint.rect(
                    [left, y + (h - 10.0) / 2.0, dots, 10.0],
                    if self.failed { theme.error } else { theme.pick_color() },
                    RADIUS,
                );
            }
        } else {
            let layout = paint.layout(&self.text, font, None);
            let caret_x = layout.x_of(self.caret);
            // The caret stays in sight.
            if caret_x - self.shift > room - 2.0 {
                self.shift = caret_x - room + 2.0;
            } else if caret_x < self.shift {
                self.shift = caret_x;
            }
            self.shift = self.shift.min((layout.width - room + 2.0).max(0.0)).max(0.0);
            paint.with_clip([left, y, room, h], |paint| {
                paint.draw_layout(&layout, left - self.shift, y + (h - layout.height) / 2.0, theme.text);
            });
            if focused && self.lit() {
                let cx = left + (caret_x - self.shift).round().min(room - 2.0);
                paint.rect([cx, y + (h - 16.0 * zoom) / 2.0, 2.0, 16.0 * zoom], tone, 0.0);
            }
        }
        if self.text.is_empty() {
            let hint = paint.layout(placeholder, font, None);
            paint.with_clip([left + 6.0, y, (room - 6.0).max(0.0), h], |paint| {
                paint.draw_layout(&hint, left + 6.0, y + (h - hint.height) / 2.0, theme.dull());
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(sym: Keysym, text: Option<&str>, ctrl: bool) -> Key {
        Key {
            sym,
            text: text.map(str::to_owned),
            ctrl,
            shift: false,
            alt: false,
        }
    }

    #[test]
    fn types_and_erases() {
        let mut field = Field::default();
        for c in ["п", "р", "и", "в", "е", "т"] {
            field.key(&key(Keysym::a, Some(c), false));
        }
        assert_eq!(field.text, "привет");
        field.key(&key(Keysym::Left, None, false));
        field.key(&key(Keysym::BackSpace, None, false));
        assert_eq!(field.text, "привт");
        field.key(&key(Keysym::End, None, false));
        field.key(&key(Keysym::space, Some(" "), false));
        field.key(&key(Keysym::m, Some("m"), false));
        field.key(&key(Keysym::BackSpace, None, true));
        assert_eq!(field.text, "привт ");
        assert_eq!(field.key(&key(Keysym::Return, None, false)), Edit::Accepted);
    }
}
