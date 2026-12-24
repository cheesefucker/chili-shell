//! What a widget has over it in the edit mode: its name, and the buttons that set it, move it and take it away.

use crate::{
    parts::{words, words_width},
    shell::Shell,
    panels::Sheet,
    ui::{
        input::inside,
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS, alpha},
    },
};

const SIDE: f32 = 38.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Badge {
    Remove,
    Settings,
    /// Along its column, on a tablet.
    Up,
    Down,
}

fn all(shell: &Shell, id: &str) -> Vec<(Badge, &'static str)> {
    let mut all = vec![(Badge::Remove, "delete")];
    if !shell.panels.borrow().dash.settings(id).is_empty() {
        all.push((Badge::Settings, "settings"));
    }
    if shell.tablet() {
        all.push((Badge::Down, "arrow_downward"));
        all.push((Badge::Up, "arrow_upward"));
    }
    all
}

/// They stand from the right edge at the top of the widget.
fn place(at: usize, wide: f32) -> [f32; 4] {
    [wide - 8.0 - SIDE - at as f32 * (SIDE + 6.0), 8.0, SIDE, SIDE]
}

pub fn under(shell: &Shell, id: &str, wide: f32, p: [f32; 2]) -> Option<Badge> {
    all(shell, id).into_iter().enumerate().find(|(i, _)| inside(place(*i, wide), p)).map(|(_, (badge, _))| badge)
}

pub fn run(shell: &Shell, id: &str, badge: Badge) {
    let mut panels = shell.panels.borrow_mut();
    match badge {
        Badge::Remove => panels.remove_widget(id),
        Badge::Settings => panels.show_sheet(Sheet::Widget(id.to_owned())),
        Badge::Up => panels.dash.shift(id, -1),
        Badge::Down => panels.dash.shift(id, 1),
    }
}

pub fn draw(shell: &Shell, paint: &mut Paint, id: &str, size: [f32; 2], round: f32, pointer: Option<[f32; 2]>) {
    let theme = &shell.theme;
    paint.outline([0.0, 0.0, size[0], size[1]], alpha(theme.surface, 0.45), alpha(theme.accent, 0.6), 1.0, round);
    let badges = all(shell, id);
    let title = shell.panels.borrow().dash.title(id);
    let room = place(badges.len() - 1, size[0])[0] - 6.0 - 8.0;
    let name = [8.0, 8.0, (words_width(paint, &title, LETTERS) + 24.0).min(room), SIDE];
    paint.outline(name, theme.surface, theme.accent, 1.0, RADIUS);
    let tall = paint.measure("A", Font::mono(LETTERS))[1];
    paint.with_clip([name[0], name[1], name[2] - 6.0, name[3]], |paint| {
        words(paint, &title, LETTERS, name[0] + 12.0, name[1] + (SIDE - tall) / 2.0, theme.text);
    });
    for (i, (badge, icon)) in badges.into_iter().enumerate() {
        let rect = place(i, size[0]);
        let lit = pointer.is_some_and(|p| inside(rect, p));
        let tone = if badge == Badge::Remove { theme.error } else { theme.accent };
        paint.outline(rect, if lit { tone } else { theme.surface }, tone, 1.0, RADIUS);
        paint.centered(icon, Font::icons(22.0), rect, if lit { theme.surface } else { theme.text });
    }
}
