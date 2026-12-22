//! A square switch: an icon over a word, charged while it is on.

use super::{
    marks::charge_with,
    paint::Paint,
    text::Font,
    theme::{Color, LETTERS, RADIUS, Theme},
};

pub struct Tile<'a> {
    pub icon: &'a str,
    pub title: &'a str,
    pub active: bool,
    pub hovered: bool,
    /// It opens a page too.
    pub paged: bool,
    pub tone: Option<Color>,
}

impl Tile<'_> {
    pub fn draw(&self, paint: &mut Paint, theme: &Theme, drift: f32, rect: [f32; 4]) {
        let over = self.hovered;
        paint.outline(
            rect,
            if over { theme.hover() } else { [0.0; 4] },
            if over { theme.text } else { theme.edge() },
            1.0,
            RADIUS,
        );
        if self.active {
            let tone = self.tone.unwrap_or(theme.pick_color());
            let tone = if over { [(tone[0] * 1.2).min(1.0), (tone[1] * 1.2).min(1.0), (tone[2] * 1.2).min(1.0), tone[3]] } else { tone };
            charge_with(paint, theme, tone, drift, rect, RADIUS);
        }
        let ink = if self.active || over { theme.text } else { theme.dull() };
        let large = rect[3] > 90.0;
        let icon = if large { 40.0 } else { 20.0 };
        let gap = if large { 8.0 } else { 4.0 };
        let line = paint.measure("A", Font::mono(LETTERS))[1];
        let top = rect[1] + (rect[3] - icon - gap - line) / 2.0;
        paint.centered(self.icon, Font::icons(icon), [rect[0], top, rect[2], icon], ink);
        paint.centered(&self.title.to_uppercase(), Font::mono(LETTERS), [rect[0], top + icon + gap, rect[2], line], ink);
        if self.paged {
            paint.centered("chevron_right", Font::icons(14.0), [rect[0] + rect[2] - 18.0, rect[1] + 4.0, 14.0, 14.0], if self.active { theme.surface } else { theme.dull() });
        }
    }
}
