//! Finds programs and more, as one types: the field at the bottom, and blocks that jump out of
//! one point over it.

use std::time::Instant;

use chili_gfx::{Pass, renderer::Renderer, shaders};
use chili_ipc::{Request, SearchKind};

use super::{
    block::{Block, Edge},
    found::{self, Act, Found, LIMIT, tabs},
};

#[path = "tablet_launcher.rs"]
mod tablet;
use crate::{
    shell::Shell,
    ui::{
        field::{Edit, Field},
        input::{Input, Key, Keysym, LEFT, inside},
        marks::{Marks, charge},
        motion::{Curve, Spring, Tween},
        paint::{Paint, Uniforms},
        text::Font,
        theme::{Color, LETTERS, RADIUS},
    },
};

const WIDE: f32 = 929.0;
const GAP: f32 = 24.0;
const ROW: f32 = 58.0;
const KIND: f32 = 44.0;
/// The emoji stand in a grid of cells this big.
const CELL: f32 = 52.0;
const COLUMNS: usize = 10;
const GRID_ROWS: usize = 7;
/// `Easing.OutCubic`.
const OUT_CUBIC: Curve = Curve([0.33, 1.0, 0.68, 1.0]);

#[derive(Debug, Clone, PartialEq)]
enum Hit {
    Row(usize),
    Tab(&'static str),
    Block,
}

pub struct Launcher {
    field: Field,
    search: Block,
    kinds: Block,
    found: Block,
    glance: Block,
    wires: [crate::views::wire::Wire; 3],
    canvas: Tween,
    open: bool,
    /// Open, or on its way with the fingers.
    shown: bool,
    list: Vec<Found>,
    current: usize,
    /// The first row in sight.
    first: usize,
    place: Spring,
    /// Across, in the grid of the emoji.
    place_x: Spring,
    grid: bool,
    tab_place: Spring,
    /// What was asked of the services last.
    asked: (String, String),
    hits: Vec<(Hit, [f32; 4])>,
    at: Option<[f32; 2]>,
    pressed: Option<Hit>,
    /// Opened in tablet mode: the menu of apps over the whole screen.
    tablet: bool,
    pad: tablet::Pad,
}

impl Launcher {
    pub fn new() -> Self {
        let mut kinds = Block::new([150.0, tabs().len() as f32 * KIND + 12.0], Edge::Bottom);
        kinds.delay = 2.0 * 0.024;
        let mut found = Block::new([535.0, LIMIT as f32 * ROW + 12.0], Edge::Bottom);
        found.delay = 0.024;
        let mut glance = Block::new([WIDE - 535.0 - 150.0 - 2.0 * GAP, 340.0], Edge::Bottom);
        glance.delay = 3.0 * 0.024;
        Self {
            field: Field::default(),
            search: Block::new([WIDE, 72.0], Edge::Bottom),
            kinds,
            found,
            glance,
            wires: std::array::from_fn(|_| crate::views::wire::Wire::new("", "", Default::default())),
            canvas: Tween::new(0.0, 0.28, OUT_CUBIC),
            open: false,
            shown: false,
            list: Vec::new(),
            current: 0,
            first: 0,
            place: Spring::new(0.0, 520.0, 44.0).precision(0.05),
            place_x: Spring::new(0.0, 420.0, 26.0).precision(0.05),
            grid: false,
            tab_place: Spring::new(0.0, 520.0, 44.0).precision(0.05),
            asked: (String::new(), String::new()),
            hits: Vec::new(),
            at: None,
            pressed: None,
            tablet: false,
            pad: Default::default(),
        }
    }

    fn blocks(&mut self) -> [&mut Block; 4] {
        [&mut self.search, &mut self.kinds, &mut self.found, &mut self.glance]
    }

    pub fn open(&self) -> bool {
        self.open
    }

    /// Something of it is still in sight.
    pub fn seen(&self) -> bool {
        self.open || self.pad.seen() || self.canvas.value > 0.0 || [&self.search, &self.kinds, &self.found, &self.glance].iter().any(|b| !b.gone())
    }

    fn tab(shell: &Shell) -> String {
        shell.panels.borrow().tab.clone()
    }

    fn ask(shell: &Shell, kind: SearchKind, text: &str) {
        shell.ask(Request::Search {
            kind,
            text: text.to_owned(),
        });
    }

    /// Asks the services for what the tab needs, as the text changes.
    fn refresh(&mut self, shell: &Shell, tab: &str) {
        let query = self.field.text.trim().to_owned();
        if self.asked == (tab.to_owned(), query.clone()) {
            return;
        }
        let tab_changed = self.asked.0 != tab;
        self.asked = (tab.to_owned(), query.clone());
        let long = query.chars().count() > 1;
        if tab == "all" && long {
            Self::ask(shell, SearchKind::Folders, &query);
        }
        if tab == "emoji" || (tab == "clipboard" && tab_changed) {
            Self::ask(
                shell,
                if tab == "emoji" { SearchKind::Emoji } else { SearchKind::Clipboard },
                &query,
            );
        }
        if tab == "music" || (tab == "all" && long) {
            Self::ask(shell, SearchKind::Music, &query);
        }
        if (tab == "all" || tab == "commands") && long {
            Self::ask(shell, SearchKind::Commands, &query);
        }
    }

    fn chosen(&self) -> Option<&Found> {
        self.list.get(self.current)
    }

    fn select(&mut self, index: usize) {
        if self.list.is_empty() {
            return;
        }
        self.current = index.min(self.list.len() - 1);
        if self.grid {
            let row = self.current / COLUMNS;
            let first = self.first / COLUMNS;
            if row < first {
                self.first = row * COLUMNS;
            } else if row >= first + GRID_ROWS {
                self.first = (row + 1 - GRID_ROWS) * COLUMNS;
            }
            return;
        }
        if self.current < self.first {
            self.first = self.current;
        } else if self.current >= self.first + LIMIT {
            self.first = self.current + 1 - LIMIT;
        }
    }

    fn step(&mut self, by: i32) {
        let count = self.list.len() as i32;
        if count > 0 {
            self.select(((self.current as i32 + by).rem_euclid(count)) as usize);
        }
    }

    fn switch_tab(&mut self, shell: &Shell, by: i32) {
        let tab = Self::tab(shell);
        let at = tabs().iter().position(|t| t.0 == tab).unwrap_or(0) as i32;
        let next = (at + by).rem_euclid(tabs().len() as i32) as usize;
        shell.panels.borrow_mut().tab = tabs()[next].0.into();
    }

    fn launch(&mut self, shell: &Shell, alternative: bool) {
        let Some(chosen) = self.chosen().cloned() else {
            return;
        };
        shell.panels.borrow_mut().close();
        let act: Option<Act> = if alternative {
            chosen.alternative.map(|(a, _)| a).or(chosen.open)
        } else {
            chosen.open
        };
        if let Some(act) = act {
            found::open(shell, &act);
        }
    }

    pub fn update(&mut self, shell: &Shell, screen: &str, area: [f32; 2], dt: f32) -> bool {
        let (open, pulled, taken) = {
            let panels = shell.panels.borrow();
            (
                panels.open == "launcher" && panels.screen == screen,
                panels.pulled("launcher", screen),
                panels.taken("launcher", screen),
            )
        };
        let shown = open || pulled.is_some();
        if shown && !self.shown {
            self.tablet = shell.tablet();
            self.pad.reset();
            self.field.clear();
            self.current = 0;
            self.first = 0;
            self.asked = (String::new(), String::new());
            Self::ask(shell, SearchKind::Projects, "");
        }
        self.open = open;
        self.shown = shown;
        let tab = Self::tab(shell);
        let grid = tab == "emoji";
        if grid != self.grid {
            self.grid = grid;
            self.first = 0;
            self.select(self.current);
        }
        if shown {
            self.refresh(shell, &tab);
            let list = found::list(shell, &tab, &self.field.text);
            if list != self.list {
                let same_head = list.first().map(|f| &f.title) == self.list.first().map(|f| &f.title);
                self.list = list;
                if !same_head {
                    self.current = 0;
                    self.first = 0;
                }
                self.select(self.current);
            }
        }
        // Where the blocks are.
        let [w, h] = area;
        let start = ((w - WIDE) / 32.0).round() * 16.0;
        let lowest = ((h - self.search.size[1]) / 16.0).round() * 16.0;
        let floor = lowest - GAP;
        let hub = [
            start + WIDE / 2.0,
            (floor - self.found.size[1] + lowest + self.search.size[1]) / 2.0,
        ];
        self.search.home = [start, lowest];
        self.kinds.home = [start, floor - self.kinds.size[1]];
        self.found.home = [start + self.kinds.size[0] + GAP, floor - self.found.size[1]];
        self.glance.home = [
            self.found.home[0] + self.found.size[0] + GAP,
            floor - self.glance.size[1],
        ];
        let mut busy = false;
        let classic = open && !self.tablet;
        // Only the search goes with the fingers, the others jump out when it is let go.
        let hand = pulled.filter(|_| !self.tablet);
        for (i, block) in self.blocks().into_iter().enumerate() {
            block.area = area;
            block.source = (i > 0).then_some(hub);
            block.pulled = hand.filter(|_| i == 0);
            block.gather = if i > 0 { taken.map_or(0.0, |t| 0.4 * t.min(1.0)) } else { 0.0 };
            block.set_open(shell, classic);
            busy |= block.step(shell, dt);
        }
        match hand {
            Some(pulled) => self.canvas.jump(0.9 * pulled.clamp(0.0, 1.0)),
            None => self.canvas.set(if classic { 0.9 } else { 0.0 }),
        }
        busy |= self.canvas.step(dt);
        busy |= self.pad.step(open && self.tablet, pulled.filter(|_| self.tablet), dt);
        let tab_at = tabs().iter().position(|t| t.0 == tab).unwrap_or(0) as f32;
        self.tab_place.set(tab_at);
        busy |= self.tab_place.step(dt);
        if self.grid {
            let at = self.current.saturating_sub(self.first);
            self.place.set((at / COLUMNS) as f32 * CELL);
            self.place_x.set((at % COLUMNS) as f32 * (535.0 - 12.0) / COLUMNS as f32);
            busy |= self.place_x.step(dt);
        } else {
            self.place.set((self.current.saturating_sub(self.first)) as f32 * ROW);
        }
        busy |= self.place.step(dt);
        busy || self.wires.iter().any(|w| w.coming())
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.field.deadline(self.open)
    }

    pub fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        if !self.open {
            return false;
        }
        let grid = Self::tab(shell) == "emoji";
        let ctrl = key.ctrl;
        match key.sym {
            Keysym::Up => self.step(if grid { -(COLUMNS as i32) } else { -1 }),
            Keysym::Down => self.step(if grid { COLUMNS as i32 } else { 1 }),
            Keysym::p if ctrl => self.step(-1),
            Keysym::n if ctrl => self.step(1),
            Keysym::Left if grid => self.step(-1),
            Keysym::Right if grid => self.step(1),
            Keysym::Tab => self.switch_tab(shell, 1),
            Keysym::ISO_Left_Tab => self.switch_tab(shell, -1),
            Keysym::Return | Keysym::KP_Enter if ctrl => self.launch(shell, true),
            Keysym::Delete if self.chosen().is_some_and(|c| c.remove.is_some()) => {
                if let Some(id) = self.chosen().and_then(|c| c.remove.clone()) {
                    shell.ask(Request::Clipboard {
                        action: chili_ipc::ClipboardAction::Delete,
                        id: id.clone(),
                    });
                    if let Some((_, items)) = shell.answers.get(&SearchKind::Clipboard) {
                        // Gone at once, before the services answer.
                        let _ = items;
                    }
                    self.list.retain(|f| f.remove.as_ref() != Some(&id));
                    self.select(self.current);
                }
            }
            _ => match self.field.key(key) {
                Edit::Accepted => self.launch(shell, false),
                Edit::Nothing => return false,
                _ => {
                    if self.tablet {
                        self.tablet_typed();
                    }
                }
            },
        }
        true
    }

    pub fn input(&mut self, shell: &Shell, input: Input) -> bool {
        if !self.open {
            return false;
        }
        if self.tablet {
            return self.tablet_input(shell, input);
        }
        match input {
            Input::Move(p) => self.at = Some(p),
            Input::Leave => self.at = None,
            _ => {}
        }
        let hit = self
            .at
            .and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p)))
            .map(|(h, _)| h.clone());
        for block in self.blocks() {
            let rect = block.rect();
            block.hovered = false;
            block.pointer.feed(crate::ui::input::offset(input, rect[0], rect[1]));
        }
        match input {
            Input::Move(_) => {
                if let Some(Hit::Row(i)) = hit
                    && i != self.current
                {
                    self.current = i;
                }
            }
            Input::Press(LEFT) => self.pressed = hit,
            Input::Release(LEFT) => {
                let pressed = self.pressed.take();
                match (pressed, hit) {
                    (Some(Hit::Row(a)), Some(Hit::Row(b))) if a == b => {
                        self.current = a;
                        self.launch(shell, false);
                    }
                    (Some(Hit::Tab(a)), Some(Hit::Tab(b))) if a == b => {
                        shell.panels.borrow_mut().tab = a.into();
                    }
                    (None, None) => shell.panels.borrow_mut().close(),
                    _ => {}
                }
            }
            Input::Scroll { dy, fingers } if !fingers || dy.abs() >= 1.0 => {
                let row = if self.grid { COLUMNS as i32 } else { 1 };
                self.step(dy.signum() as i32 * row);
            }
            _ => {}
        }
        true
    }

    fn emblem(shell: &Shell, paint: &mut Paint, rect: [f32; 4], found: &Found, ink: Color) {
        let px = (rect[2] * 2.0 * paint.scale).round() as u32;
        if !found.picture.is_empty() {
            if let Some(texture) = shell.icons.borrow_mut().get(&found.picture, px) {
                paint.image(texture, rect, 4.0, 1.0);
            }
            return;
        }
        if !found.image.is_empty() {
            if let Some(texture) = shell.icons.borrow_mut().get_or_any(&found.image, px) {
                Marks::new(&shell.theme, "stamp")
                    .dot(1.0)
                    .ink(ink)
                    .texture(1, texture)
                    .draw(paint, rect, |_| {});
            }
            return;
        }
        let zoom = if rect[2] >= 60.0 { 2.0 } else { 1.0 };
        let font = if found.icon.is_empty() && !found.title.is_empty() {
            // Emoji show themselves.
            Font::mono(rect[3] * 0.8)
        } else {
            Font::icons(20.0 * zoom)
        };
        let text = if found.icon.is_empty() { found.title.as_str() } else { found.icon.as_str() };
        paint.centered(text, font, rect, ink);
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, area: [f32; 2]) {
        if self.pad.seen() {
            self.tablet_draw(shell, paint, area);
        }
        if self.tablet {
            return;
        }
        self.draw_blocks(shell, paint, passes, area);
        // From the search through the blocks, once they stand.
        let style = crate::views::wire::Style { spread: true, ..Default::default() };
        let blocks = [&self.search, &self.found, &self.kinds, &self.glance];
        for (wire, (a, b)) in self.wires.iter_mut().zip([(0, 1), (1, 2), (1, 3)]) {
            let (from, to) = (blocks[a], blocks[b]);
            let come = wire.come(self.open && from.started && to.started, from.settled() && to.settled());
            let tone = if to.hovered { shell.theme.accent } else { shell.theme.text_dim };
            let route = crate::views::wire::path(from.rect(), to.rect(), style);
            crate::views::wire::draw(shell, paint, &route, tone, come * from.tube.warm.min(to.tube.warm), self.at);
        }
    }

    fn draw_blocks(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, area: [f32; 2]) {
        let theme = &shell.theme;
        self.hits.clear();
        if self.canvas.value > 0.0 {
            let mut u = Uniforms::new(self.canvas.value);
            u.vec2(area).vec4(theme.surface).vec4(theme.text_dim);
            paint.effect("grid", shaders::GRID_FRAG, [0.0, 0.0, area[0], area[1]], &mut u, [None; 4]);
        }
        if self.open {
            for block in [&self.search, &self.kinds, &self.found, &self.glance] {
                self.hits.push((Hit::Block, block.rect()));
            }
        }
        let tab = Self::tab(shell);
        let tab_name = tabs().iter().find(|t| t.0 == tab).map_or("", |t| t.1);
        let count = self.list.len();

        // The field.
        let field = &mut self.field;
        let focused = self.open;
        self.search.draw(shell, paint, passes, |paint, _| {
            let kind = format!("{} {count}", tab_name).to_uppercase();
            let size = paint.measure(&kind, Font::mono(LETTERS));
            paint.label(&kind, Font::mono(LETTERS), WIDE - size[0] - 24.0, (72.0 - size[1]) / 2.0, theme.dull());
            field.draw(paint, theme, [20.0, 9.0, WIDE - 40.0 - size[0] - 16.0, 54.0], 2.0, "Search", focused);
        });

        // The kinds.
        let kinds_rect = self.kinds.rect();
        let place = self.tab_place.value;
        let at = self.at;
        let mut tab_hits = Vec::new();
        self.kinds.draw(shell, paint, passes, |paint, _| {
            let w = 150.0;
            charge(paint, theme, shell.look.drift, [6.0, 6.0 + (place * KIND / 2.0).round() * 2.0, w - 12.0, KIND], RADIUS);
            for (i, (name, title, icon)) in tabs().iter().enumerate() {
                let y = 6.0 + i as f32 * KIND;
                let rect = [6.0, y, w - 12.0, KIND];
                let global = [kinds_rect[0] + rect[0], kinds_rect[1] + rect[1], rect[2], rect[3]];
                let lit = *name == tab || at.is_some_and(|p| inside(global, p));
                let ink = if lit { theme.text } else { theme.dull() };
                if icon.is_empty() {
                    paint.centered("☺", Font::mono(LETTERS), [16.0, y, 24.0, KIND], ink);
                } else {
                    paint.centered(icon, Font::icons(20.0), [16.0, y, 24.0, KIND], ink);
                }
                let words = title.to_uppercase();
                let size = paint.measure(&words, Font::mono(LETTERS));
                paint.label(&words, Font::mono(LETTERS), 50.0, y + (KIND - size[1]) / 2.0, ink);
                tab_hits.push((Hit::Tab(name), global));
            }
        });
        self.hits.splice(0..0, tab_hits);

        // The rows.
        let found_rect = self.found.rect();
        let list = &self.list;
        let first = self.first;
        let current = self.current;
        let place = self.place.value;
        let place_x = self.place_x.value;
        let in_grid = self.grid;
        let mut row_hits = Vec::new();
        self.found.draw(shell, paint, passes, |paint, _| {
            let w = 535.0;
            if list.is_empty() {
                let size = paint.measure("Nothing found", Font::mono(LETTERS));
                paint.label("Nothing found", Font::mono(LETTERS), 20.0, (64.0 - size[1]) / 2.0, theme.text_dim);
                return;
            }
            if in_grid {
                let cell_w = (w - 12.0) / COLUMNS as f32;
                let mark = [6.0 + (place_x / 2.0).round() * 2.0, 6.0 + (place / 2.0).round() * 2.0, cell_w, CELL];
                charge(paint, theme, shell.look.drift, mark, RADIUS);
                for (i, item) in list.iter().enumerate().skip(first).take(COLUMNS * GRID_ROWS) {
                    let at = i - first;
                    let rect = [6.0 + (at % COLUMNS) as f32 * cell_w, 6.0 + (at / COLUMNS) as f32 * CELL, cell_w, CELL];
                    let size = if i == current { CELL * 0.6 } else { CELL * 0.5 };
                    paint.centered(&item.title, Font::mono(size), rect, theme.text);
                    row_hits.push((Hit::Row(i), [found_rect[0] + rect[0], found_rect[1] + rect[1], rect[2], rect[3]]));
                }
                return;
            }
            charge(paint, theme, shell.look.drift, [6.0, 6.0 + (place / 2.0).round() * 2.0, w - 12.0, ROW], RADIUS);
            for (row, item) in list.iter().enumerate().skip(first).take(LIMIT) {
                let y = 6.0 + (row - first) as f32 * ROW;
                let selected = row == current;
                Self::emblem(shell, paint, [18.0, y + 13.0, 32.0, 32.0], item, theme.text);
                let tag_w = if item.tag.is_empty() { 0.0 } else { paint.measure(&item.tag, Font::mono(LETTERS))[0] + 12.0 };
                let text_w = w - 12.0 - 58.0 - 14.0 - tag_w;
                let title = paint.layout(&item.title, Font::mono(LETTERS), None);
                let line = title.height;
                let two = !item.detail.is_empty();
                let ty = y + (ROW - if two { line * 2.0 } else { line }) / 2.0;
                paint.with_clip([64.0, y, text_w, ROW], |paint| {
                    paint.draw_layout(&title, 64.0, ty, theme.text);
                    if two {
                        let detail = paint.layout(&item.detail, Font::mono(LETTERS), None);
                        paint.draw_layout(&detail, 64.0, ty + line, if selected { theme.text } else { theme.dull() });
                    }
                });
                if !item.tag.is_empty() {
                    let size = paint.measure(&item.tag, Font::mono(LETTERS));
                    paint.label(&item.tag, Font::mono(LETTERS), w - 6.0 - 14.0 - size[0], y + (ROW - size[1]) / 2.0, if selected { theme.text } else { theme.dull() });
                }
                row_hits.push((Hit::Row(row), [found_rect[0] + 6.0, found_rect[1] + y, w - 12.0, ROW]));
            }
        });
        self.hits.splice(0..0, row_hits);

        // A closer look at the chosen one.
        let chosen = self.list.get(self.current).cloned();
        let grid = tab == "emoji";
        self.glance.draw(shell, paint, passes, |paint, _| {
            let [w, h] = [WIDE - 535.0 - 150.0 - 2.0 * GAP, 340.0];
            let Some(chosen) = chosen else {
                paint.centered("Nothing", Font::mono(LETTERS), [0.0, 0.0, w, h], theme.text_dim);
                return;
            };
            let look = [((w - 96.0) / 2.0).round(), 20.0, 96.0, 96.0];
            if grid {
                paint.centered(&chosen.title, Font::mono(64.0), look, theme.text);
            } else if !chosen.picture.is_empty() {
                Self::emblem(shell, paint, look, &chosen, theme.text);
            } else {
                let size = 64.0;
                Self::emblem(shell, paint, [look[0] + 16.0, look[1] + 16.0, size, size], &chosen, theme.text);
            }
            let mut y = look[1] + look[3] + 16.0;
            if !grid {
                let title = paint.layout(&chosen.title, Font::mono(LETTERS), Some(w - 32.0));
                paint.with_clip([16.0, y, w - 32.0, title.height.min(LETTERS * 2.8)], |paint| {
                    paint.draw_layout(&title, 16.0 + ((w - 32.0 - title.width) / 2.0).max(0.0), y, theme.text);
                });
                y += title.height.min(LETTERS * 2.8) + 6.0;
            }
            if !chosen.detail.is_empty() {
                let detail = paint.layout(&chosen.detail, Font::mono(LETTERS), Some(w - 32.0));
                paint.with_clip([16.0, y, w - 32.0, detail.height.min(LETTERS * 4.2)], |paint| {
                    paint.draw_layout(&detail, 16.0 + ((w - 32.0 - detail.width) / 2.0).max(0.0), y, theme.dull());
                });
            }
            let mut hints: Vec<(&str, String)> = vec![("enter", "open".into())];
            if let Some((_, other)) = &chosen.alternative {
                hints.push(("ctrl enter", other.clone()));
            }
            if chosen.remove.is_some() {
                hints.push(("del", "remove".into()));
            }
            hints.push(("tab", "kind".into()));
            let font = Font::mono(12.0);
            let mut y = h - 16.0 - hints.len() as f32 * 24.0 + 4.0;
            for (key, does) in hints {
                let key = key.to_uppercase();
                let does = does.to_uppercase();
                let k = paint.measure(&key, font);
                paint.label(&key, font, 16.0, y + (20.0 - k[1]) / 2.0, theme.accent);
                let d = paint.measure(&does, font);
                paint.label(&does, font, w - 16.0 - d[0], y + (20.0 - d[1]) / 2.0, theme.dull());
                y += 24.0;
            }
        });
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        for block in self.blocks() {
            block.free(renderer);
        }
    }
}
