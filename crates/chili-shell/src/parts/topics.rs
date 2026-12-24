//! The tabs of the pages of the dashboard, and the button that begins to edit them.

use chili_gfx::Pass;

use super::{Part, words, words_width};
use crate::{
    dash::PAGES,
    panels::Sheet,
    shell::Shell,
    ui::{
        button::Button,
        input::{Input, LEFT, Pointer, inside},
        marks::charge,
        paint::Paint,
        text::Font,
        theme::LETTERS,
    },
};

#[derive(Debug, Clone, PartialEq)]
enum Hit {
    Tab(String),
    /// The edit mode, on and off.
    Edit,
    Page,
    Widget,
    Layouts,
}

pub struct Topics {
    pointer: Pointer,
    hits: Vec<(Hit, [f32; 4])>,
    pressed: Option<Hit>,
}

impl Topics {
    pub fn new() -> Self {
        Self {
            pointer: Pointer::default(),
            hits: Vec::new(),
            pressed: None,
        }
    }

    fn under(&self) -> Option<Hit> {
        let at = self.pointer.at?;
        self.hits.iter().find(|(_, r)| inside(*r, at)).map(|(hit, _)| hit.clone())
    }

    fn run(shell: &Shell, hit: Hit) {
        let mut panels = shell.panels.borrow_mut();
        match hit {
            Hit::Tab(id) if panels.editing && panels.current_theme().id == id => panels.show_sheet(Sheet::Page(id)),
            Hit::Tab(id) => panels.choose(&id),
            Hit::Edit => {
                let on = !panels.editing;
                panels.edit(on);
            }
            Hit::Page => panels.add_page(),
            Hit::Widget => panels.show_sheet(Sheet::Catalog),
            Hit::Layouts => {
                let number = panels.dash.layout();
                panels.show_sheet(Sheet::Layouts(number));
            }
        }
    }
}

impl Part for Topics {
    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        match input {
            Input::Press(LEFT) => self.pressed = self.under(),
            Input::Release(LEFT) => {
                let pressed = self.pressed.take();
                if let Some(hit) = self.under().filter(|hit| Some(hit) == pressed.as_ref()) {
                    Self::run(shell, hit);
                }
            }
            Input::Scroll { dy, fingers: false } => {
                shell.panels.borrow_mut().turn(if dy < 0.0 { -1 } else { 1 });
            }
            _ => {}
        }
        !matches!(input, Input::Scroll { fingers: true, .. })
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        let panels = shell.panels.borrow();
        let editing = panels.editing;
        let over = self.under();
        self.hits.clear();
        // The buttons are on the right, from the edge.
        let tall = h - 14.0;
        let mut right = w - 7.0;
        let mut buttons = vec![(Button::icon(if editing { "check" } else { "edit" }), Hit::Edit)];
        if editing {
            buttons.push((Button::words("+ Widget"), Hit::Widget));
            let mut page = Button::words("+ Page");
            page.enabled = panels.dash.tabs().len() < PAGES;
            buttons.push((page, Hit::Page));
            buttons.push((Button::icon("dashboard"), Hit::Layouts));
        }
        for (mut button, hit) in buttons {
            let wide = button.width(paint).max(tall);
            let rect = [right - wide, 7.0, wide, tall];
            right -= wide + 6.0;
            button.active = editing && hit == Hit::Edit;
            button.hovered = over.as_ref() == Some(&hit);
            button.pressed = button.hovered && self.pressed.as_ref() == Some(&hit);
            button.draw(paint, theme, rect);
            if button.enabled {
                self.hits.push((hit, rect));
            }
        }
        let themes: Vec<_> = panels.themes().collect();
        let current = panels.theme_index();
        let cell = (right - 6.0) / themes.len().max(1) as f32;
        let x = 6.0 + (panels.leaf * cell / 2.0).round() * 2.0;
        charge(paint, theme, shell.look.drift, [x, 6.0, cell, h - 12.0], 10.0);
        for (i, t) in themes.iter().enumerate() {
            let rect = [6.0 + i as f32 * cell, 6.0, cell, h - 12.0];
            let active = i == current;
            let hit = Hit::Tab(t.id.clone());
            let hovered = over.as_ref() == Some(&hit);
            if hovered && !active {
                paint.rect(rect, theme.hover(), 10.0);
            }
            let ink = if active || hovered { theme.text } else { theme.dull() };
            // The page that is edited is opened by its pencil.
            let icon = if active && editing { "edit" } else { &t.icon };
            let room = cell - 22.0 - 10.0 - 12.0;
            let tw = words_width(paint, &t.name, LETTERS).min(room);
            // Where there is no room for a word there is only the picture.
            if tw < 24.0 {
                paint.centered(icon, Font::icons(22.0), rect, ink);
            } else {
                let left = rect[0] + (cell - 22.0 - 10.0 - tw) / 2.0;
                paint.centered(icon, Font::icons(22.0), [left, rect[1], 22.0, rect[3]], ink);
                let th = paint.measure("A", Font::mono(LETTERS))[1];
                paint.with_clip([left + 32.0, rect[1], tw + 1.0, rect[3]], |paint| {
                    words(paint, &t.name, LETTERS, left + 32.0, rect[1] + (rect[3] - th) / 2.0, ink);
                });
            }
            self.hits.push((hit, rect));
        }
    }
}
