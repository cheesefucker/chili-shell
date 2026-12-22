//! A framed button with words or an icon.

use super::{
    paint::Paint,
    text::Font,
    theme::{Color, LETTERS, RADIUS, Theme},
};

pub struct Button<'a> {
    pub text: &'a str,
    pub icon: bool,
    pub active: bool,
    pub hovered: bool,
    pub pressed: bool,
    pub enabled: bool,
    /// The colour when it is on, instead of the text's.
    pub tone: Option<Color>,
}

impl<'a> Button<'a> {
    pub fn words(text: &'a str) -> Self {
        Self {
            text,
            icon: false,
            active: false,
            hovered: false,
            pressed: false,
            enabled: true,
            tone: None,
        }
    }

    pub fn icon(name: &'a str) -> Self {
        Self {
            icon: true,
            ..Self::words(name)
        }
    }

    pub fn width(&self, paint: &mut Paint) -> f32 {
        if self.icon {
            22.0 + 24.0
        } else {
            paint.measure(self.text, Font::mono(LETTERS))[0] + 24.0
        }
    }

    pub fn draw(&self, paint: &mut Paint, theme: &Theme, rect: [f32; 4]) {
        let pressed = self.pressed && self.enabled;
        let hovered = self.hovered && self.enabled;
        let fill = if pressed {
            theme.accent
        } else if self.active {
            self.tone.unwrap_or(theme.text)
        } else if hovered {
            theme.hover()
        } else {
            [0.0; 4]
        };
        let line = if pressed {
            theme.accent
        } else if self.active {
            self.tone.unwrap_or(theme.text)
        } else if hovered {
            theme.text
        } else {
            theme.edge()
        };
        let dim = |c: [f32; 4]| if self.enabled { c } else { [c[0] * 0.35, c[1] * 0.35, c[2] * 0.35, c[3] * 0.35] };
        paint.outline(rect, dim(fill), dim(line), 1.0, RADIUS);
        let ink = dim(if self.active || pressed { theme.surface } else { theme.text });
        let font = if self.icon { Font::icons(20.0) } else { Font::mono(LETTERS) };
        paint.centered(self.text, font, rect, ink);
    }
}
