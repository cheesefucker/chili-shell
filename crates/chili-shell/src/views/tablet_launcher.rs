//! The menu of apps of a tablet, pulled up from the bottom: the search, the projects, the apps
//! that were chosen to be first, and all of them. It shares the search with the launcher.

use chili_ipc::{Request, Visibility};

use super::{Found, Launcher, found};
use crate::{
    shell::Shell,
    ui::{
        input::{Input, LEFT, inside},
        marks::Plate,
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS, STATUS_HEIGHT, alpha},
    },
};

const HEAD: f32 = 124.0;
const CARD: f32 = 72.0;
const CELL_HIGH: f32 = 132.0;
const EMOJI: f32 = 84.0;
const ROW: f32 = 64.0;
/// Pulled down this far from its beginning, it goes away.
const PULL: f32 = 90.0;

#[derive(Clone)]
enum Hit {
    Field,
    Tab(&'static str),
    Item(Box<Found>),
    /// The plates take the touch, so that it does not close the menu.
    Plate,
    /// The list that scrolls.
    Page,
}

#[derive(Default)]
pub(super) struct Pad {
    pub fade: Option<Spring>,
    scroll: f32,
    most: f32,
    focused: bool,
    hits: Vec<(Hit, [f32; 4])>,
    page: [f32; 4],
    /// Where the finger went down, and the scroll then.
    press: Option<([f32; 2], f32, Option<Hit>)>,
    moved: bool,
    pressed_item: Option<String>,
}

/// The tabs of a tablet: no apps and commands, they are on the page.
fn tabs(_shell: &Shell) -> Vec<(&'static str, &'static str)> {
    let mut all = vec![("all", "All"), ("projects", "Projects")];
    if found::tabs().iter().any(|t| t.0 == "music") {
        all.push(("music", "Music"));
    }
    all.extend([("clipboard", "Clips"), ("emoji", "Emoji")]);
    all
}

impl Pad {
    fn fade(&mut self) -> &mut Spring {
        self.fade.get_or_insert_with(|| Spring::new(0.0, 420.0, 40.0).precision(0.002))
    }

    pub fn reset(&mut self) {
        self.scroll = 0.0;
        self.focused = false;
        self.press = None;
        self.moved = false;
    }

    pub fn step(&mut self, open: bool, pulled: Option<f32>, dt: f32) -> bool {
        let fade = self.fade();
        fade.set(pulled.unwrap_or(if open { 1.0 } else { 0.0 }));
        fade.hold(pulled.is_some());
        fade.step(dt)
    }

    pub fn seen(&self) -> bool {
        self.fade.as_ref().is_some_and(|f| f.value > 0.002)
    }

    fn hit(&self, p: [f32; 2]) -> Option<Hit> {
        self.hits.iter().rev().find(|(_, r)| inside(*r, p)).map(|(h, _)| h.clone())
    }
}

impl Launcher {
    fn searching(&self, shell: &Shell) -> bool {
        !self.field.text.trim().is_empty() || Self::tab(shell) != "all"
    }

    fn pick(&mut self, shell: &Shell, item: &Found) {
        shell.panels.borrow_mut().close();
        if let Some(act) = &item.open {
            found::open(shell, act);
        }
    }

    pub(super) fn tablet_input(&mut self, shell: &Shell, input: Input) -> bool {
        match input {
            Input::Move(p) => {
                self.at = Some(p);
                if let Some((from, scroll, _)) = self.pad.press.clone() {
                    let dy = p[1] - from[1];
                    if dy.abs() > 10.0 {
                        self.pad.moved = true;
                        self.pad.pressed_item = None;
                    }
                    if self.pad.moved && inside(self.pad.page, from) {
                        self.pad.scroll = (scroll - dy).clamp(-PULL * 1.6, self.pad.most);
                    }
                }
            }
            Input::Leave => self.at = None,
            Input::Press(LEFT) => {
                let p = self.at.unwrap_or_default();
                let hit = self.pad.hit(p);
                self.pad.pressed_item = match &hit {
                    Some(Hit::Item(item)) => Some(item.title.clone()),
                    _ => None,
                };
                self.pad.press = Some((p, self.pad.scroll, hit));
                self.pad.moved = false;
            }
            Input::Release(LEFT) => {
                let Some((_, _, hit)) = self.pad.press.take() else {
                    return true;
                };
                self.pad.pressed_item = None;
                if self.pad.moved {
                    self.pad.moved = false;
                    if self.pad.scroll < -PULL {
                        shell.panels.borrow_mut().close();
                    }
                    self.pad.scroll = self.pad.scroll.max(0.0);
                    return true;
                }
                match hit {
                    Some(Hit::Field) => {
                        self.pad.focused = true;
                        shell.ask(Request::Keyboard { keyboard: Visibility::Show });
                    }
                    Some(Hit::Tab(name)) => {
                        shell.panels.borrow_mut().tab = name.into();
                        self.pad.scroll = 0.0;
                    }
                    Some(Hit::Item(item)) => self.pick(shell, &item),
                    Some(Hit::Plate | Hit::Page) => {}
                    None => shell.panels.borrow_mut().close(),
                }
            }
            Input::Scroll { dy, fingers } => {
                let step = crate::ui::input::scrolled(dy, fingers, 60.0);
                self.pad.scroll = (self.pad.scroll + step).clamp(0.0, self.pad.most);
            }
            _ => return false,
        }
        true
    }

    /// Typing goes to the search.
    pub(super) fn tablet_typed(&mut self) {
        self.pad.focused = true;
        self.pad.scroll = 0.0;
    }

    pub(super) fn tablet_draw(&mut self, shell: &Shell, paint: &mut Paint, area: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = area;
        let fade = self.pad.fade.as_ref().map_or(0.0, |f| f.value).clamp(0.0, 1.0);
        let rise = ((1.0 - fade) * 60.0).round();
        let portrait = h > w;
        let margin = if portrait { 32.0 } else { 64.0 };
        let mut hits = Vec::new();
        paint.rect([0.0, 0.0, w, h], alpha(theme.surface, 0.94 * fade), 0.0);
        let left = margin;
        let wide = w - 2.0 * margin;
        let mut y = STATUS_HEIGHT + if portrait { 40.0 } else { 24.0 } + rise;
        // The search and the tabs.
        let head = [left, y, wide, HEAD];
        Plate { opacity: fade, ..Plate::default() }.draw(paint, theme, shell.look.drift, head);
        hits.push((Hit::Plate, head));
        let tab = Self::tab(shell);
        self.field.draw(paint, theme, [left + 16.0, y + 2.0, wide - 32.0, 66.0], 2.0, "Search", self.pad.focused);
        hits.push((Hit::Field, [left, y, wide, 68.0]));
        paint.rect([left + 2.0, y + 68.0, wide - 4.0, 1.0], theme.edge(), 0.0);
        let mut tx = left + 8.0;
        for (name, title) in tabs(shell) {
            let font = Font::mono(LETTERS);
            let tw = paint.measure(&title.to_uppercase(), font)[0] + 36.0;
            let rect = [tx, y + 70.0, tw, 48.0];
            if name == tab {
                crate::ui::marks::charge(paint, theme, shell.look.drift, [rect[0], rect[1] + 6.0, rect[2], rect[3] - 12.0], RADIUS);
            }
            let ink = if name == tab { theme.surface } else { theme.dull() };
            paint.centered(&title.to_uppercase(), font, rect, ink);
            hits.push((Hit::Tab(name), rect));
            tx += tw + 4.0;
        }
        y += HEAD + 16.0;
        let searching = self.searching(shell);
        let pressed = self.pad.pressed_item.clone();
        if !searching {
            // The projects.
            let columns = if portrait { 2 } else { 3 };
            let projects: Vec<Found> = found::projects(shell, "").into_iter().take(if portrait { 4 } else { 3 }).collect();
            if !projects.is_empty() {
                let card_w = ((wide - (columns - 1) as f32 * 16.0) / columns as f32 / 2.0).floor() * 2.0;
                for (i, item) in projects.iter().enumerate() {
                    let rect = [left + (i % columns) as f32 * (card_w + 16.0), y + (i / columns) as f32 * (CARD + 16.0), card_w, CARD];
                    let down = pressed.as_deref() == Some(&item.title);
                    Plate { bright: down, opacity: fade, ..Plate::default() }.draw(paint, theme, shell.look.drift, rect);
                    let sunk = if down { 2.0 } else { 0.0 };
                    paint.rect([rect[0] + 14.0 + sunk, rect[1] + 14.0 + sunk, 44.0, 44.0], theme.text, RADIUS);
                    paint.centered(&item.icon, Font::icons(24.0), [rect[0] + 14.0 + sunk, rect[1] + 14.0 + sunk, 44.0, 44.0], theme.surface);
                    let tx = rect[0] + 72.0 + sunk;
                    paint.with_clip([tx, rect[1], rect[2] - 86.0, rect[3]], |paint| {
                        let line = paint.measure("A", Font::mono(LETTERS))[1];
                        let top = rect[1] + (CARD - 2.0 * line) / 2.0;
                        paint.label(&item.title, Font::mono(LETTERS), tx, top, theme.text);
                        paint.label(&item.detail, Font::mono(LETTERS), tx, top + line, theme.text_dim);
                    });
                    hits.push((Hit::Item(Box::new(item.clone())), rect));
                }
                let rows = projects.len().div_ceil(columns) as f32;
                y += rows * CARD + (rows - 1.0) * 16.0 + 16.0;
            }
        }
        let columns = ((wide - 12.0) / 160.0).floor().max(3.0) as usize;
        let cell_w = (wide - 12.0) / columns as f32;
        if !searching {
            // The apps that come first.
            let apps = shell.apps.borrow();
            let favourites: Vec<Found> = shell
                .config
                .dock
                .apps
                .iter()
                .filter_map(|id| apps.list.iter().find(|e| &e.id == id || e.id.trim_end_matches(".desktop") == id.trim_end_matches(".desktop")))
                .take(columns)
                .map(|e| Found {
                    title: e.name.clone(),
                    image: if e.icon.is_empty() { e.id.clone() } else { e.icon.clone() },
                    open: Some(super::Act::App(e.id.clone())),
                    ..Found::default()
                })
                .collect();
            drop(apps);
            if !favourites.is_empty() {
                let rect = [left, y, wide, 138.0];
                Plate { opacity: fade, ..Plate::default() }.draw(paint, theme, shell.look.drift, rect);
                hits.push((Hit::Plate, rect));
                for (i, item) in favourites.iter().enumerate() {
                    let cell = [left + 6.0 + i as f32 * cell_w, y + 3.0, cell_w, CELL_HIGH];
                    self.draw_app(shell, paint, cell, item, pressed.as_deref() == Some(&item.title));
                    hits.push((Hit::Item(Box::new(item.clone())), cell));
                }
                y += 138.0 + 16.0;
            }
        }
        // The page: all apps, or what was found.
        let page = [left, y, wide, (h - 24.0 - y).max(80.0)];
        self.pad.page = page;
        Plate { opacity: fade, ..Plate::default() }.draw(paint, theme, shell.look.drift, page);
        hits.push((Hit::Page, page));
        let inner = [page[0] + 6.0, page[1] + 6.0, page[2] - 12.0, page[3] - 12.0];
        let scroll = self.pad.scroll;
        let mut content = 0.0;
        let mut item_hits = Vec::new();
        paint.with_clip(inner, |paint| {
            if !searching {
                let apps = found::apps(shell, "", usize::MAX);
                for (i, item) in apps.iter().enumerate() {
                    let cell = [inner[0] + (i % columns) as f32 * cell_w, inner[1] + 14.0 + (i / columns) as f32 * CELL_HIGH - scroll, cell_w, CELL_HIGH];
                    if cell[1] + cell[3] >= inner[1] && cell[1] <= inner[1] + inner[3] {
                        self.draw_app(shell, paint, cell, item, pressed.as_deref() == Some(&item.title));
                        item_hits.push((Hit::Item(Box::new(item.clone())), cell));
                    }
                }
                content = 14.0 + apps.len().div_ceil(columns) as f32 * CELL_HIGH;
            } else if tab == "emoji" {
                let per = ((inner[2] / EMOJI).floor() as usize).max(1);
                let size = inner[2] / per as f32;
                for (i, item) in self.list.iter().enumerate() {
                    let cell = [inner[0] + (i % per) as f32 * size, inner[1] + (i / per) as f32 * EMOJI - scroll, size, EMOJI];
                    paint.centered(&item.title, Font::mono(EMOJI * 0.55), cell, theme.text);
                    item_hits.push((Hit::Item(Box::new(item.clone())), cell));
                }
                content = self.list.len().div_ceil(per) as f32 * EMOJI;
            } else if self.list.is_empty() {
                paint.label("Nothing found", Font::mono(LETTERS), inner[0] + 12.0, inner[1] + 10.0, theme.text_dim);
            } else {
                for (i, item) in self.list.iter().enumerate().take(12) {
                    let row = [inner[0], inner[1] + i as f32 * ROW - scroll, inner[2], ROW];
                    if pressed.as_deref() == Some(&item.title) {
                        paint.rect(row, theme.hover(), RADIUS);
                    }
                    Self::emblem(shell, paint, [row[0] + 14.0, row[1] + 14.0, 36.0, 36.0], item, theme.text);
                    let line = paint.measure("A", Font::mono(LETTERS))[1];
                    let two = !item.detail.is_empty();
                    let top = row[1] + (ROW - if two { 2.0 * line } else { line }) / 2.0;
                    paint.with_clip([row[0] + 64.0, row[1], row[2] - 76.0, ROW], |paint| {
                        paint.label(&item.title, Font::mono(LETTERS), row[0] + 64.0, top, theme.text);
                        if two {
                            paint.label(&item.detail, Font::mono(LETTERS), row[0] + 64.0, top + line, theme.dull());
                        }
                    });
                    item_hits.push((Hit::Item(Box::new(item.clone())), row));
                }
                content = self.list.len().min(12) as f32 * ROW;
            }
        });
        self.pad.most = (content - inner[3]).max(0.0);
        // Only what is in sight of the page can be touched.
        hits.extend(item_hits.into_iter().filter_map(|(hit, r)| {
            let top = r[1].max(inner[1]);
            let bottom = (r[1] + r[3]).min(inner[1] + inner[3]);
            (bottom > top).then_some((hit, [r[0], top, r[2], bottom - top]))
        }));
        self.pad.hits = hits;
    }

    fn draw_app(&self, shell: &Shell, paint: &mut Paint, cell: [f32; 4], item: &Found, down: bool) {
        let theme = &shell.theme;
        if down {
            paint.rect([cell[0] + 4.0, cell[1] + 4.0, cell[2] - 8.0, cell[3] - 8.0], theme.low, RADIUS);
        }
        let sunk = if down { 6.0 } else { 0.0 };
        Self::emblem(shell, paint, [cell[0] + ((cell[2] - 64.0) / 2.0).round(), cell[1] + 14.0 + sunk, 64.0, 64.0], item, theme.text);
        let title = paint.elided(&item.title, Font::mono(LETTERS), cell[2] - 12.0);
        paint.centered(&title, Font::mono(LETTERS), [cell[0] + 6.0, cell[1] + 92.0, cell[2] - 12.0, 24.0], theme.text);
    }
}
