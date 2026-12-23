//! The menu of an item of the tray, as a page for fingers.

use chili_gfx::Pass;

use super::Part;
use crate::{
    shell::Shell,
    system::tray::{Ask, Entry},
    ui::{
        input::{Input, LEFT, Pointer, inside},
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS, alpha},
    },
};

const ROW: f32 = 52.0;
const LINE: f32 = 13.0;
const PAD: f32 = 10.0;
/// The room for a word while there are no entries.
const EMPTY: f32 = 112.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Back,
    Entry(usize),
}

pub struct Tray {
    key: String,
    /// The way into nested menus, by index.
    path: Vec<usize>,
    scroll: Spring,
    /// The list is longer than its room by this much.
    more: f32,
    pointer: Pointer,
    pressed: Option<Hit>,
    hits: Vec<(Hit, [f32; 4])>,
    natural: f32,
}

impl Tray {
    pub fn new(shell: &Shell) -> Self {
        let key = shell.tray_menu.borrow().page.clone();
        let _ = shell.trays.send(Ask::Menu(key.clone()));
        Self {
            key,
            path: Vec::new(),
            scroll: Spring::new(0.0, 520.0, 40.0).precision(0.1),
            more: 0.0,
            pointer: Pointer::default(),
            pressed: None,
            hits: Vec::new(),
            natural: EMPTY,
        }
    }

    /// The entries of the open menu; nothing until they come.
    fn page(&self, shell: &Shell) -> Option<Vec<Entry>> {
        let wanted = shell.tray_menu.borrow();
        let (_, entries) = wanted.entries.as_ref().filter(|(key, _)| *key == self.key)?;
        let mut list = entries;
        for &i in &self.path {
            list = &list.get(i)?.children;
        }
        Some(list.clone())
    }

    fn turn(&mut self) {
        self.scroll.jump(0.0);
        self.hits.clear();
    }

    fn run(&mut self, shell: &Shell, hit: Hit) {
        match hit {
            Hit::Back => {
                self.path.pop();
                self.turn();
            }
            Hit::Entry(i) => {
                let list = self.page(shell).unwrap_or_default();
                let Some(entry) = list.get(i).filter(|e| e.enabled) else { return };
                if entry.children.is_empty() {
                    let _ = shell.trays.send(Ask::Click(self.key.clone(), entry.id));
                    shell.panels.borrow_mut().clear();
                } else {
                    self.path.push(i);
                    self.turn();
                }
            }
        }
    }
}

impl Part for Tray {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        // The program has gone, and its menu with it.
        if !shell.tray.iter().any(|i| i.key == self.key) {
            let mut panels = shell.panels.borrow_mut();
            if panels.shade_page.as_deref() == Some("tray") {
                panels.shade_page = None;
                panels.changed = true;
            }
        }
        // The menu came anew without the one that was open in it.
        if !self.path.is_empty() && self.page(shell).is_none_or(|l| l.is_empty()) {
            self.path.clear();
            self.turn();
        }
        let list = self.page(shell).unwrap_or_default();
        let back = if self.path.is_empty() { 0.0 } else { ROW };
        let rows: f32 = list.iter().map(|e| if e.separator { LINE } else { ROW }).sum();
        self.natural = if list.is_empty() { EMPTY } else { back + rows + PAD };
        self.scroll.step(dt)
    }

    fn natural(&self) -> Option<f32> {
        Some(self.natural)
    }

    fn scrolls(&self) -> bool {
        self.more > 1.0
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        let hit = self.pointer.at.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(h, _)| *h);
        match input {
            Input::Press(LEFT) => self.pressed = hit,
            Input::Release(LEFT) => {
                let pressed = self.pressed.take();
                if let Some(hit) = hit.filter(|_| pressed == hit) {
                    self.run(shell, hit);
                }
            }
            Input::Scroll { dy, fingers } => {
                let to = (self.scroll.target + crate::ui::input::scrolled(dy, fingers, ROW)).clamp(0.0, self.more.max(0.0));
                if fingers {
                    self.scroll.jump(to);
                } else {
                    self.scroll.set(to);
                }
            }
            _ => {}
        }
        true
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        self.hits.clear();
        let font = Font::mono(LETTERS);
        let list = self.page(shell);
        let Some(list) = list.filter(|l| !l.is_empty()) else {
            paint.centered("Nothing in the menu", font, [0.0, 0.0, w, EMPTY], theme.text_dim);
            return;
        };
        let area = [PAD, 0.0, w - 2.0 * PAD, h - PAD];
        self.more = self.natural - PAD - area[3];
        // What is left of the scroll when the card has grown.
        if self.scroll.target > self.more.max(0.0) {
            self.scroll.set(self.more.max(0.0));
        }
        let line = paint.measure("A", font)[1];
        let mut hits = Vec::new();
        paint.with_clip(area, |paint| {
            let mut y = -self.scroll.value;
            if !self.path.is_empty() {
                let row = [area[0], y, area[2], ROW];
                if self.pressed == Some(Hit::Back) {
                    paint.rect(row, theme.hover(), RADIUS);
                }
                paint.centered("chevron_left", Font::icons(20.0), [area[0] + 10.0, y, 24.0, ROW], theme.text);
                paint.label("Back", font, area[0] + 46.0, y + (ROW - line) / 2.0, theme.text);
                hits.push((Hit::Back, row));
                y += ROW;
            }
            for (i, entry) in list.iter().enumerate() {
                if entry.separator {
                    paint.rect([area[0], (y + LINE / 2.0).round(), area[2], 1.0], theme.edge(), 0.0);
                    y += LINE;
                    continue;
                }
                let row = [area[0], y, area[2], ROW];
                if entry.enabled && self.pressed == Some(Hit::Entry(i)) {
                    paint.rect(row, theme.hover(), RADIUS);
                }
                let ink = if entry.enabled { theme.text } else { alpha(theme.text, 0.45) };
                let mut x = area[0] + 10.0;
                if let Some((kind, on)) = &entry.toggle {
                    let icon = match (kind.as_str(), on) {
                        ("radio", true) => "radio_button_checked",
                        ("radio", false) => "radio_button_unchecked",
                        (_, true) => "check_box",
                        (_, false) => "check_box_outline_blank",
                    };
                    paint.centered(icon, Font::icons(20.0), [x, y, 24.0, ROW], ink);
                    x += 36.0;
                } else if !entry.icon.is_empty()
                    && let Some(texture) = shell.icons.borrow_mut().get(&entry.icon, (44.0 * paint.scale) as u32)
                {
                    paint.image(texture, [x, y + (ROW - 22.0) / 2.0, 22.0, 22.0], 0.0, ink[3]);
                    x += 36.0;
                }
                let right = area[0] + area[2] - if entry.children.is_empty() { 10.0 } else { 38.0 };
                let words = paint.elided(&entry.label, font, right - x);
                paint.label(&words, font, x, y + (ROW - line) / 2.0, ink);
                if !entry.children.is_empty() {
                    paint.centered("chevron_right", Font::icons(20.0), [right + 4.0, y, 24.0, ROW], ink);
                }
                hits.push((Hit::Entry(i), row));
                y += ROW;
            }
        });
        // Rows hidden by the clip are not to be hit.
        hits.retain(|(_, r)| r[1] + r[3] > area[1] && r[1] < area[1] + area[3]);
        self.hits = hits;
    }
}
