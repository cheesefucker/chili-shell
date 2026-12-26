//! Finds programs and more, as one types: the field at the bottom, and blocks that jump out of
//! one point over it.

use std::time::{Duration, Instant};

use chili_gfx::{Pass, TextureId, renderer::Renderer, shaders};
use chili_ipc::{Request, SearchKind};

use super::{
    block::{Block, Edge},
    found::{self, Act, Found, LIMIT, TABS},
};

#[path = "tablet_launcher.rs"]
mod tablet;
use crate::{
    shell::Shell,
    ui::{
        button::Button,
        field::{Edit, Field},
        input::{FINGER, Fingers, Input, Key, Keysym, LEFT, Stroke, inside},
        leaf::Leaf,
        marks::{charge, phosphor},
        motion::{Curve, Spring, Tween},
        paint::{Paint, Uniforms},
        text::Font,
        theme::{Color, LETTERS, RADIUS},
    },
};

const WIDE: f32 = 929.0;
const GAP: f32 = 24.0;
/// The width of the list, which is a page.
const FOUND: f32 = 535.0;
/// The way of the fingers for one page, and for one row.
const PITCH: f32 = 330.0;
const STEP: f32 = 30.0;
/// How long the button that clears the clipboard waits for the second click.
const SURE: Duration = Duration::from_secs(3);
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
    /// Clears the history of the clipboard.
    Wipe,
    Block,
}

/// The hand beside the blocks: a click closes the launcher, and a pull to the side turns its kinds.
struct Ground {
    from: f32,
    past: f32,
    at: Instant,
    speed: f32,
    turning: bool,
}

/// What was found of one kind, as it is seen.
struct Page<'a> {
    items: &'a [Found],
    grid: bool,
    first: usize,
    current: usize,
    /// Where the light is.
    mark: [f32; 2],
    aside: f32,
}

impl Page<'_> {
    fn draw(&self, shell: &Shell, paint: &mut Paint, mut row: impl FnMut(usize, [f32; 4])) {
        let theme = &shell.theme;
        let (w, x) = (FOUND, self.aside);
        if self.items.is_empty() {
            let size = paint.measure("Nothing found", Font::mono(LETTERS));
            paint.label("Nothing found", Font::mono(LETTERS), x + 20.0, (64.0 - size[1]) / 2.0, theme.text_dim);
            return;
        }
        let shown = self.items.iter().enumerate().skip(self.first);
        if self.grid {
            let cell_w = (w - 12.0) / COLUMNS as f32;
            charge(paint, theme, shell.look.drift, [x + 6.0 + self.mark[0], 6.0 + self.mark[1], cell_w, CELL], RADIUS);
            for (i, item) in shown.take(COLUMNS * GRID_ROWS) {
                let at = i - self.first;
                let rect = [x + 6.0 + (at % COLUMNS) as f32 * cell_w, 6.0 + (at / COLUMNS) as f32 * CELL, cell_w, CELL];
                let size = if i == self.current { CELL * 0.6 } else { CELL * 0.5 };
                paint.centered(&item.title, Font::mono(size), rect, theme.text);
                row(i, rect);
            }
            return;
        }
        charge(paint, theme, shell.look.drift, [x + 6.0, 6.0 + self.mark[1], w - 12.0, ROW], RADIUS);
        for (i, item) in shown.take(LIMIT) {
            let y = 6.0 + (i - self.first) as f32 * ROW;
            let selected = i == self.current;
            Launcher::emblem(shell, paint, [x + 18.0, y + 13.0, 32.0, 32.0], item, theme.text);
            let tag = (!item.tag.is_empty()).then(|| paint.measure(&item.tag, Font::mono(LETTERS)));
            let text_w = w - 12.0 - 58.0 - 14.0 - tag.map_or(0.0, |size| size[0] + 12.0);
            let title = paint.layout(&item.title, Font::mono(LETTERS), None);
            let line = title.height;
            let two = !item.detail.is_empty();
            let ty = y + (ROW - if two { line * 2.0 } else { line }) / 2.0;
            let dull = if selected { theme.text } else { theme.dull() };
            paint.with_clip([x + 64.0, y, text_w, ROW], |paint| {
                paint.draw_layout(&title, x + 64.0, ty, theme.text);
                if two {
                    let detail = paint.layout(&item.detail, Font::mono(LETTERS), None);
                    paint.draw_layout(&detail, x + 64.0, ty + line, dull);
                }
            });
            if let Some(size) = tag {
                paint.label(&item.tag, Font::mono(LETTERS), x + w - 20.0 - size[0], y + (ROW - size[1]) / 2.0, dull);
            }
            row(i, [x + 6.0, y, w - 12.0, ROW]);
        }
    }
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
    /// The kinds are pages.
    leaf: Leaf,
    /// The page beside the chosen one: which way it is, whether it is a grid, and what is there.
    beside: Option<(i32, bool, Vec<Found>)>,
    /// The page beside that was asked for.
    beside_asked: String,
    fingers: Fingers,
    /// Whether the stroke that goes on now turns the kinds.
    turning: Option<bool>,
    ground: Option<Ground>,
    /// What two fingers went up or down since the last row.
    rolled: f32,
    tug: Spring,
    /// What was asked of the services last.
    asked: (String, String),
    hits: Vec<(Hit, [f32; 4])>,
    at: Option<[f32; 2]>,
    pressed: Option<Hit>,
    /// The button that clears the clipboard was clicked once.
    sure: Option<Instant>,
    /// Opened in tablet mode: the search over the whole screen.
    tablet: bool,
    pad: tablet::Pad,
}

impl Launcher {
    pub fn new() -> Self {
        let mut kinds = Block::new([150.0, TABS.len() as f32 * KIND + 12.0], Edge::Bottom);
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
            leaf: Leaf::new(0, PITCH),
            beside: None,
            beside_asked: String::new(),
            fingers: Fingers::default(),
            turning: None,
            ground: None,
            rolled: 0.0,
            tug: Spring::new(0.0, 520.0, 21.0).precision(0.05),
            asked: (String::new(), String::new()),
            hits: Vec::new(),
            at: None,
            pressed: None,
            sure: None,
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
        Self::ask_for(shell, tab, &query, tab_changed);
    }

    fn ask_for(shell: &Shell, tab: &str, query: &str, tab_changed: bool) {
        let long = query.chars().count() > 1;
        if tab == "all" && long {
            Self::ask(shell, SearchKind::Folders, query);
        }
        if tab == "emoji" || (tab == "clipboard" && tab_changed) {
            Self::ask(
                shell,
                if tab == "emoji" { SearchKind::Emoji } else { SearchKind::Clipboard },
                query,
            );
        }
        if (tab == "all" || tab == "commands") && long {
            Self::ask(shell, SearchKind::Commands, query);
        }
    }

    /// What was in the clipboard comes back only from there, so it takes two clicks.
    fn wipe(&mut self, shell: &Shell) {
        if self.sure.take().is_none() {
            self.sure = Some(Instant::now());
            return;
        }
        shell.ask(Request::Clipboard { action: chili_ipc::ClipboardAction::Wipe, id: String::new() });
        Self::ask(shell, SearchKind::Clipboard, "");
    }

    /// The button that clears the clipboard, where there is something to clear.
    fn wipes(&self, tab: &str) -> Option<&'static str> {
        (tab == "clipboard" && !self.list.is_empty()).then_some(if self.sure.is_some() { "Sure?" } else { "Clear all" })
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
        let at = TABS.iter().position(|t| t.0 == tab).unwrap_or(0) as i32;
        let next = (at + by).rem_euclid(TABS.len() as i32) as usize;
        shell.panels.borrow_mut().tab = TABS[next].0.into();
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

    /// Two fingers over the launcher; returns whether they turn its kinds.
    pub fn fingers(&mut self, shell: &Shell, delta: Option<[f32; 2]>) -> bool {
        if self.tablet {
            return false;
        }
        match self.fingers.feed(delta) {
            Some(stroke) => self.follow(shell, stroke),
            None => false,
        }
    }

    fn follow(&mut self, shell: &Shell, stroke: Stroke) -> bool {
        let turning = *self.turning.get_or_insert(!stroke.upright);
        if turning && let Some(page) = self.leaf.stroke(stroke) {
            self.turn_to(shell, page);
        }
        if stroke.done {
            self.turning = None;
        }
        turning
    }

    fn turn_to(&self, shell: &Shell, page: i32) {
        if let Some(tab) = TABS.get(page.max(0) as usize) {
            shell.panels.borrow_mut().tab = tab.0.into();
        }
    }

    /// The hand beside the blocks, one to one with the cursor.
    fn aside(&mut self, shell: &Shell, input: Input) {
        let gain = PITCH / FOUND;
        let Some(ground) = self.ground.as_mut() else {
            return;
        };
        match input {
            Input::Move([x, _]) => {
                let now = Instant::now();
                let dt = now.duration_since(ground.at).as_secs_f32().max(0.001);
                ground.speed += ((x - ground.past) / dt - ground.speed) * 0.5;
                ground.past = x;
                ground.at = now;
                if !ground.turning && (x - ground.from).abs() > 12.0 {
                    ground.turning = true;
                    self.leaf.take();
                }
                if ground.turning {
                    self.leaf.pull((x - ground.from) * gain);
                }
            }
            Input::Release(LEFT) | Input::Leave => {
                let still = ground.at.elapsed().as_millis() > 90;
                let speed = if still { 0.0 } else { ground.speed * gain };
                let turning = ground.turning;
                self.ground = None;
                if turning {
                    let page = self.leaf.drop(speed);
                    self.turn_to(shell, page);
                } else if input != Input::Leave {
                    shell.panels.borrow_mut().close();
                }
            }
            _ => {}
        }
    }

    pub fn update(&mut self, shell: &Shell, screen: &str, area: [f32; 2], dt: f32) -> bool {
        if let Some(stroke) = self.fingers.rest() {
            self.follow(shell, stroke);
        }
        let tug = shell.panels.borrow().tugged("launcher", screen);
        let (open, pulled, taken) = {
            let panels = shell.panels.borrow();
            (
                panels.open == "launcher" && panels.screen == screen,
                panels.pulled("launcher", screen),
                panels.taken("launcher", screen),
            )
        };
        let beneath = {
            let panels = shell.panels.borrow();
            panels.beneath && panels.screen == screen
        };
        let shown = open || pulled.is_some() || beneath;
        let opening = shown && !self.shown;
        if opening {
            self.tablet = shell.tablet();
            self.pad.reset(screen);
            self.field.clear();
            if open && let Some(typed) = shell.panels.borrow_mut().typed.take() {
                self.field.set(&typed);
            }
            self.current = 0;
            self.first = 0;
            self.asked = (String::new(), String::new());
            Self::ask(shell, SearchKind::Projects, "");
        }
        self.open = open;
        self.shown = shown;
        let mut busy = false;
        let tab = Self::tab(shell);
        if opening || tab != "clipboard" || self.sure.is_some_and(|at| at.elapsed() >= SURE) {
            self.sure = None;
        }
        let tab_at = TABS.iter().position(|t| t.0 == tab).unwrap_or(0) as i32;
        self.leaf.first = 0.0;
        self.leaf.last = TABS.len() as f32 - 1.0;
        // It opens at its page and does not turn the others over on the way.
        if open && !opening {
            busy |= self.leaf.step(tab_at, dt);
        } else {
            self.leaf.jump(tab_at);
            self.ground = None;
            self.turning = None;
        }
        self.tug.hold(tug.is_some());
        self.tug.set(tug.unwrap_or(0.0));
        busy |= self.tug.step(dt);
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
        // The page that comes into sight beside the chosen one.
        let way = if self.leaf.value() > tab_at as f32 { 1 } else { -1 };
        let near = (self.leaf.busy() && (self.leaf.value() - tab_at as f32).abs() > 0.002)
            .then(|| usize::try_from(tab_at + way).ok().and_then(|at| TABS.get(at)))
            .flatten();
        self.beside = near.map(|near| {
            if self.beside_asked != near.0 {
                self.beside_asked = near.0.into();
                Self::ask_for(shell, near.0, self.field.text.trim(), true);
            }
            (way, near.0 == "emoji", found::list(shell, near.0, &self.field.text))
        });
        if self.beside.is_none() {
            self.beside_asked.clear();
        }
        // Where the blocks are.
        let [w, h] = area;
        let start = ((w - WIDE) / 32.0).round() * 16.0;
        // Over the border of the screen, with the same room as beside the other panels.
        let lowest = ((h - shell.thickness() - 14.0 - self.search.size[1]) / 16.0).floor() * 16.0;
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
        let classic = open && !self.tablet;
        // Only the search goes with the fingers, the others jump out when it is let go.
        let hand = pulled.filter(|_| !self.tablet);
        let sag = -self.tug.value;
        let at = self.at;
        for (i, block) in self.blocks().into_iter().enumerate() {
            block.area = area;
            block.gaze = at;
            block.sag = sag;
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
        if self.tablet {
            busy |= self.pad.step(shell, shown, pulled, dt);
            if !shown {
                self.pad.let_go();
            }
        }
        if self.grid {
            let at = self.current.saturating_sub(self.first);
            self.place.set((at / COLUMNS) as f32 * CELL);
            self.place_x.set((at % COLUMNS) as f32 * (535.0 - 12.0) / COLUMNS as f32);
            busy |= self.place_x.step(dt);
        } else {
            self.place.set((self.current.saturating_sub(self.first)) as f32 * ROW);
        }
        if opening {
            self.place.jump(self.place.target);
            self.place_x.jump(self.place_x.target);
        }
        busy |= self.place.step(dt);
        busy || self.wires.iter().any(|w| w.coming())
    }

    pub fn deadline(&self) -> Option<Instant> {
        [self.field.deadline(self.open), self.fingers.rest_at(), self.pad.deadline(), self.sure.map(|at| at + SURE)].into_iter().flatten().min()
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
                    Self::ask(shell, SearchKind::Clipboard, "");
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
        self.aside(shell, input);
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
            Input::Press(LEFT) => {
                if let (None, Some([x, _])) = (&hit, self.at) {
                    self.ground = Some(Ground { from: x, past: x, at: Instant::now(), speed: 0.0, turning: false });
                }
                self.pressed = hit;
            }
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
                    (Some(Hit::Wipe), Some(Hit::Wipe)) => self.wipe(shell),
                    _ => {}
                }
            }
            Input::Scroll { dy, fingers } => {
                // Two fingers go a row at a time, and what is left of their way is kept.
                let rows = if fingers {
                    self.rolled += dy * FINGER;
                    let rows = (self.rolled / STEP).trunc();
                    self.rolled -= rows * STEP;
                    rows as i32
                } else {
                    dy.signum() as i32
                };
                if rows != 0 {
                    self.step(rows * if self.grid { COLUMNS as i32 } else { 1 });
                }
            }
            _ => {}
        }
        true
    }

    pub fn emblem(shell: &Shell, paint: &mut Paint, rect: [f32; 4], found: &Found, ink: Color) {
        Self::emblem_as(shell, paint, rect, rect[2], found, ink);
    }

    /// The picture is as sharp as one with this side: one that grows has to be there at once.
    pub fn emblem_as(shell: &Shell, paint: &mut Paint, rect: [f32; 4], side: f32, found: &Found, ink: Color) {
        let px = (side * 2.0 * paint.scale).round() as u32;
        if !found.picture.is_empty() {
            if let Some(texture) = shell.icons.borrow_mut().get(&found.picture, px) {
                paint.image(texture, rect, 4.0, 1.0);
            }
            return;
        }
        if !found.image.is_empty() {
            if let Some(texture) = shell.icons.borrow_mut().get_or_any(&found.image, px) {
                phosphor(paint, &shell.theme, texture, rect, ink[3]);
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

    /// It is the search of a tablet, which lies under everything else of the shell.
    pub fn tablet(&self) -> bool {
        self.tablet
    }

    /// The search of a tablet, or a program that starts, covers the screen, or are on their way.
    pub fn covers(&self) -> bool {
        self.tablet && self.pad.seen()
    }

    /// The picture behind the search of a tablet.
    pub fn behind(&mut self, wallpaper: Option<TextureId>, screen: [f32; 2], insets: [f32; 3]) {
        self.pad.wallpaper = wallpaper;
        self.pad.whole = screen;
        self.pad.insets = insets;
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
            let route = crate::views::wire::path(from.seen_rect(), to.seen_rect(), style);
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
        let tab_name = TABS.iter().find(|t| t.0 == tab).map_or("", |t| t.1);
        let count = self.list.len();

        // The field.
        let wipes = self.wipes(&tab);
        let search_rect = self.search.rect();
        let sure = self.sure.is_some();
        let pressed = self.pressed == Some(Hit::Wipe);
        let pointer = self.at;
        let mut wipe_hit = None;
        let field = &mut self.field;
        let focused = self.open;
        self.search.draw(shell, paint, passes, |paint, _| {
            let kind = format!("{} {count}", tab_name).to_uppercase();
            let size = paint.measure(&kind, Font::mono(LETTERS));
            paint.label(&kind, Font::mono(LETTERS), WIDE - size[0] - 24.0, (72.0 - size[1]) / 2.0, theme.dull());
            let mut room = WIDE - 40.0 - size[0] - 16.0;
            if let Some(words) = wipes {
                let mut button = Button::words(words);
                // As wide with both of its words.
                let wide = Button::words("Clear all").width(paint);
                let rect = [WIDE - size[0] - 24.0 - 16.0 - wide, 18.0, wide, 36.0];
                let global = [search_rect[0] + rect[0], search_rect[1] + rect[1], rect[2], rect[3]];
                button.hovered = pointer.is_some_and(|p| inside(global, p));
                button.pressed = button.hovered && pressed;
                button.active = sure;
                button.tone = Some(theme.error);
                button.draw(paint, theme, rect);
                wipe_hit = Some((Hit::Wipe, global));
                room -= wide + 16.0;
            }
            field.draw(paint, theme, [20.0, 9.0, room, 54.0], 2.0, "Search", focused);
        });
        if self.open {
            self.hits.splice(0..0, wipe_hit);
        }

        // The kinds.
        let kinds_rect = self.kinds.rect();
        let place = self.leaf.value();
        let at = self.at;
        let mut tab_hits = Vec::new();
        self.kinds.draw(shell, paint, passes, |paint, _| {
            let w = 150.0;
            charge(paint, theme, shell.look.drift, [6.0, 6.0 + (place * KIND / 2.0).round() * 2.0, w - 12.0, KIND], RADIUS);
            for (i, (name, title, icon)) in TABS.iter().enumerate() {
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
        let beside = &self.beside;
        let leaf = self.leaf.value();
        let at_tab = TABS.iter().position(|t| t.0 == tab).unwrap_or(0) as f32;
        let tall = found_rect[3];
        let mut row_hits = Vec::new();
        self.found.draw(shell, paint, passes, |paint, _| {
            let mark = [(place_x / 2.0).round() * 2.0, (place / 2.0).round() * 2.0];
            let look = Page { items: list, grid: in_grid, first, current, mark, aside: (at_tab - leaf) * FOUND };
            paint.with_clip([0.0, 0.0, FOUND, tall], |paint| {
                look.draw(shell, paint, |i, rect| {
                    row_hits.push((Hit::Row(i), [found_rect[0] + rect[0], found_rect[1] + rect[1], rect[2], rect[3]]));
                });
                // The page that comes or goes beside this one.
                if let Some((way, grid, items)) = beside {
                    let aside = (at_tab + *way as f32 - leaf) * FOUND;
                    Page { items, grid: *grid, first: 0, current: 0, mark: [0.0; 2], aside }.draw(shell, paint, |_, _| {});
                }
            });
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
