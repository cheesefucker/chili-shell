//! The tabs of the themes of the dashboard.

use chili_gfx::Pass;

use super::{Part, words, words_width};
use crate::{
    shell::Shell,
    ui::{
        input::{Input, LEFT, Pointer, inside},
        marks::charge,
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::LETTERS,
    },
};

pub struct Topics {
    pointer: Pointer,
    leaf: Spring,
    tabs: Vec<(&'static str, [f32; 4])>,
    pressed: Option<&'static str>,
}

impl Topics {
    pub fn new(shell: &Shell) -> Self {
        Self {
            pointer: Pointer::default(),
            leaf: Spring::new(shell.panels.borrow().theme_index() as f32, 300.0, 30.0),
            tabs: Vec::new(),
            pressed: None,
        }
    }
}

impl Part for Topics {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        self.leaf.set(shell.panels.borrow().theme_index() as f32);
        self.leaf.step(dt)
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        let over = self.pointer.at.and_then(|p| self.tabs.iter().find(|(_, r)| inside(*r, p))).map(|(n, _)| *n);
        match input {
            Input::Press(LEFT) => self.pressed = over,
            Input::Release(LEFT) => {
                if let Some(name) = self.pressed.take().filter(|n| Some(*n) == over) {
                    shell.panels.borrow_mut().choose(name);
                }
            }
            Input::Scroll { dy, fingers: false } => {
                shell.panels.borrow_mut().turn(if dy < 0.0 { -1 } else { 1 });
            }
            _ => {}
        }
        true
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        let panels = shell.panels.borrow();
        let themes: Vec<_> = panels.themes().collect();
        let cell = (w - 12.0) / themes.len().max(1) as f32;
        let x = 6.0 + (self.leaf.value * cell / 2.0).round() * 2.0;
        charge(paint, theme, shell.look.drift, [x, 6.0, cell, h - 12.0], 10.0);
        let over = self.pointer.at.and_then(|p| self.tabs.iter().find(|(_, r)| inside(*r, p))).map(|(n, _)| *n);
        let mut tabs = Vec::new();
        for (i, t) in themes.iter().enumerate() {
            let rect = [6.0 + i as f32 * cell, 6.0, cell, h - 12.0];
            let active = t.name == panels.theme;
            let hovered = over == Some(t.name);
            if hovered && !active {
                paint.rect(rect, theme.hover(), 10.0);
            }
            let ink = if active || hovered { theme.text } else { theme.dull() };
            let tw = words_width(paint, t.name, LETTERS);
            let left = rect[0] + (cell - 22.0 - 10.0 - tw) / 2.0;
            paint.centered(t.icon, Font::icons(22.0), [left, rect[1], 22.0, rect[3]], ink);
            let th = paint.measure("A", Font::mono(LETTERS))[1];
            words(paint, t.name, LETTERS, left + 32.0, rect[1] + (rect[3] - th) / 2.0, ink);
            tabs.push((t.name, rect));
        }
        self.tabs = tabs;
    }
}
