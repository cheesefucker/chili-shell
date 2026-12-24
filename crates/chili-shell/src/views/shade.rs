//! What comes from behind the status of a tablet, from the top or from a side: the notifications on the left, the
//! dashboard in the middle and the controls on the right. Each is a card as tall as what is in it, and its far edge goes with
//! the finger.

use std::time::Instant;

use chili_gfx::{Pass, renderer::Renderer};
use chili_ipc::Request;

use super::{
    board::{self, Board},
    tablet::Rail,
    traymenu,
};
use crate::{
    parts::{self, Part, modes},
    shell::Shell,
    system::{audio::Ask, mpris, tray},
    ui::{
        input::{Input, LEFT, inside, offset},
        marks::{Plate, charge},
        motion::{Spring, crisp},
        paint::Paint,
        slider::{Slid, Slider},
        still::Still,
        text::Font,
        theme::{LETTERS, RADIUS, Theme, alpha},
    },
};

const WIDE: f32 = 460.0;
const PAD: f32 = 16.0;
const GAP: f32 = 10.0;
const HEAD: f32 = 64.0;
const KEY: f32 = 48.0;
const BIG: f32 = 72.0;
const SMALL: f32 = 72.0;
const LEVEL: f32 = 56.0;
const MUSIC: f32 = 84.0;
/// The icons of the tray, so many in a row.
const TRAY: f32 = 52.0;
const ACROSS: usize = 7;
const PAGE: f32 = 620.0;
/// From the status line to the card.
const DROP: f32 = 8.0;
/// The finger has gone so far when it is clear where to.
const SURE: f32 = 10.0;

#[derive(Debug, Clone, PartialEq)]
enum Hit {
    /// Buttons of the head of the controls.
    Panel(&'static str),
    Lock,
    /// The switch of a mode.
    Mode(&'static str),
    /// What is behind a mode: networks, devices.
    Page(&'static str),
    Back,
    Level(usize),
    Music(usize),
    /// An item of the tray, by its key.
    Tray(String),
    /// What a click on the item does, from the page with its menu.
    Raise,
    Silent,
    Clear,
}

/// How far the shadow of a card goes.
const SHADOW: f32 = 48.0;

/// One card: how far it is out, how tall it is, and what is in it.
struct Card {
    name: &'static str,
    open: bool,
    shown: bool,
    slide: Spring,
    tall: Spring,
    /// Where it was drawn.
    rect: [f32; 4],
    hits: Vec<(Hit, [f32; 4])>,
    /// Its picture while it slides.
    still: Still,
}

impl Card {
    fn new(name: &'static str) -> Self {
        Self {
            name,
            open: false,
            shown: false,
            slide: Spring::new(0.0, 340.0, 34.0).precision(0.0015),
            tall: Spring::new(200.0, 420.0, 38.0).precision(0.2),
            rect: [0.0; 4],
            hits: Vec::new(),
            still: Still::default(),
        }
    }

    fn seen(&self) -> bool {
        self.open || self.shown || self.slide.value > 0.001
    }

    /// Follows the panels; returns whether it moves.
    fn step(&mut self, shell: &Shell, screen: &str, dt: f32) -> bool {
        let panels = shell.panels.borrow();
        let here = shell.tablet() && panels.screen == screen;
        let pulled = panels.pulled(self.name, screen).filter(|_| shell.tablet());
        self.open = here && panels.open == self.name;
        self.shown = self.open || pulled.is_some();
        // It leaves a little faster than it comes.
        (self.slide.stiffness, self.slide.damping) = if self.open { (340.0, 34.0) } else { (460.0, 43.0) };
        self.slide.set(pulled.unwrap_or(if self.open { 1.0 } else { 0.0 }));
        self.slide.hold(pulled.is_some());
        self.slide.step(dt)
    }

    /// A card that is not seen yet has its height at once.
    fn stretch(&mut self, tall: f32, dt: f32) -> bool {
        if self.slide.value < 0.05 {
            self.tall.jump(tall);
        }
        self.tall.set(tall);
        self.tall.step(dt)
    }

    /// `at` is its place along the status, from 0 to 1.
    fn place(&mut self, rail: Rail, [w, h]: [f32; 2], wide: f32, at: f32) {
        let tall = self.tall.value;
        let out = self.slide.value;
        let [left, top, right] = rail.insets();
        let moves = self.slide.moving() || self.tall.moving();
        let x = (DROP + (w - 2.0 * DROP - wide) * at).round();
        let y = crisp(DROP + (h - 2.0 * DROP - tall) * at, self.tall.moving());
        // Pulled too far it only gives way a little.
        let [x, y] = match rail {
            Rail::Top => [x, crisp(top - tall + (tall + DROP) * out, moves)],
            Rail::Left => [crisp(left - wide + (wide + DROP) * out, moves), y],
            Rail::Right => [crisp(w - right - (wide + DROP) * out, moves), y],
        };
        self.rect = [x, y, wide, tall];
    }

    /// It is on its way, or in the hand.
    fn slides(&self) -> bool {
        self.slide.moving() || self.slide.held
    }

    fn hit(&self, p: Option<[f32; 2]>) -> Option<Hit> {
        let p = p?;
        let p = [p[0] - self.rect[0], p[1] - self.rect[1]];
        self.hits.iter().find(|(_, r)| inside(*r, p)).map(|(h, _)| h.clone())
    }
}

struct Leaf {
    name: String,
    part: Box<dyn Part>,
    rect: [f32; 4],
}

pub struct Shade {
    notes: Card,
    middle: Card,
    control: Card,
    board: Board,
    news: Option<Box<dyn Part>>,
    /// The page behind a mode, and how far it has come in from the side.
    leaf: Option<Leaf>,
    turn: Spring,
    dropped: Vec<Box<dyn Part>>,
    pointer: Option<[f32; 2]>,
    pressed: Option<Hit>,
    /// The press belongs to the part, up to the release.
    grabbed: bool,
    /// The press was beside the cards.
    beside: bool,
    sliders: [Slider; 2],
    asked: [Option<f32>; 2],
    /// A finger went down on a level here: it may still be on its way up with the card.
    waiting: Option<[f32; 2]>,
    size: [f32; 2],
    floor: f32,
    rail: Rail,
}

impl Shade {
    pub fn new() -> Self {
        Self {
            notes: Card::new("notes"),
            middle: Card::new("board"),
            control: Card::new("shade"),
            board: Board::new(),
            news: None,
            leaf: None,
            turn: Spring::new(0.0, 380.0, 37.0).precision(0.002),
            dropped: Vec::new(),
            pointer: None,
            pressed: None,
            grabbed: false,
            beside: false,
            sliders: [Slider::new(), Slider::new()],
            asked: [None; 2],
            waiting: None,
            size: [0.0; 2],
            floor: 0.0,
            rail: Rail::Top,
        }
    }

    pub fn open(&self) -> bool {
        self.notes.open || self.middle.open || self.control.open
    }

    pub fn seen(&self) -> bool {
        self.notes.seen() || self.middle.seen() || self.control.seen()
    }

    /// Which card is open.
    pub fn which(&self) -> &'static str {
        if self.notes.open {
            "notes"
        } else if self.middle.open {
            "board"
        } else {
            "shade"
        }
    }

    /// How far a finger goes from the status line until this card is out.
    pub fn reach(&self, name: &str) -> f32 {
        let card = match name {
            "notes" => &self.notes,
            "board" => &self.middle,
            _ => &self.control,
        };
        DROP + if self.rail == Rail::Top { card.tall.target } else { card.rect[2] }
    }

    /// Where a finger takes a card to put it away.
    pub fn away(&self) -> [f32; 2] {
        self.rail.inward().map(|v| -v)
    }

    /// Whether a finger from here may take the card with it. To the side it is also for the pages,
    /// the levels and the notifications: there the card is taken by its head.
    pub fn pushes(&self, p: [f32; 2]) -> bool {
        if self.rail == Rail::Top {
            return true;
        }
        let rect = match self.which() {
            "notes" => self.notes.rect,
            "board" => self.middle.rect,
            _ => self.control.rect,
        };
        if !inside(rect, p) || p[1] < rect[1] + HEAD {
            return true;
        }
        let at = [p[0] - rect[0], p[1] - rect[1]];
        self.control.open && self.turn.target < 0.5 && !self.sliders.iter().any(|s| s.over(at))
    }

    fn levels(shell: &Shell) -> Vec<usize> {
        let mut rows = Vec::new();
        if shell.state.brightness.is_some() {
            rows.push(0);
        }
        if shell.audio.sink.is_some() {
            rows.push(1);
        }
        rows
    }

    /// The modes with something behind them, and the ones that are only switches.
    fn modes(shell: &Shell) -> (Vec<&'static str>, Vec<&'static str>) {
        modes::names(shell)
            .into_iter()
            .filter(|n| !matches!(*n, "keyboard" | "effects"))
            .partition(|n| matches!(*n, "wifi" | "bluetooth" | "models" | "phosphor"))
    }

    fn control_tall(shell: &Shell) -> f32 {
        let (big, small) = Self::modes(shell);
        let rows = |n: usize, tall: f32| n as f32 * (tall + GAP);
        let music = shell.players.borrow().active().is_some();
        HEAD + rows(big.len().div_ceil(2), BIG)
            + rows(small.len().div_ceil(4), SMALL)
            + rows(Self::levels(shell).len(), LEVEL)
            + rows(traymenu::items(shell).len().div_ceil(ACROSS), TRAY)
            + if music { MUSIC + GAP } else { 0.0 }
            + PAD
            - GAP
    }

    pub fn update(&mut self, shell: &Shell, screen: &str, size: [f32; 2], floor: f32, dt: f32) -> bool {
        self.size = size;
        self.floor = floor;
        self.rail = Rail::of(shell, size);
        let [left, top, right] = self.rail.insets();
        let room = size[1] - floor - top - 2.0 * DROP;
        let across = size[0] - left - right - 2.0 * DROP;
        let mut busy = self.notes.step(shell, screen, dt) | self.middle.step(shell, screen, dt) | self.control.step(shell, screen, dt);
        // The notifications.
        if self.notes.shown && self.news.is_none() {
            self.news = parts::make(shell, "news", WIDE, room).map(|(mut part, _)| {
                part.bare();
                part
            });
        }
        if !self.notes.seen()
            && let Some(mut news) = self.news.take()
        {
            news.close(shell);
            self.dropped.push(news);
        }
        if let Some(news) = &mut self.news {
            busy |= news.update(shell, dt);
            let empty = shell.notes.borrow().list.is_empty();
            let tall = if empty { HEAD + 128.0 } else { HEAD + news.natural().unwrap_or(200.0) };
            busy |= self.notes.stretch(tall.min(room), dt);
        }
        // The dashboard.
        let broad = board::WIDE.min(across);
        if self.middle.seen() {
            let (moves, tall) = self.board.update(shell, broad, &mut self.dropped, dt);
            busy |= moves | self.middle.stretch(tall.min(room), dt);
        } else {
            self.board.clear(shell, &mut self.dropped);
        }
        // The controls, or a page of them.
        let page = shell.panels.borrow().shade_page.clone().filter(|_| self.control.shown);
        if let Some(page) = &page
            && self.leaf.as_ref().is_none_or(|l| l.name != *page)
        {
            self.drop_leaf(shell);
            self.leaf = parts::make(shell, page, WIDE + 60.0, room).map(|(mut part, _)| {
                part.bare();
                Leaf { name: page.clone(), part, rect: [0.0; 4] }
            });
        }
        self.turn.set(if page.is_some() && self.leaf.is_some() { 1.0 } else { 0.0 });
        busy |= self.turn.step(dt);
        if page.is_none() && self.turn.value <= 0.002 || !self.control.seen() {
            self.drop_leaf(shell);
            self.turn.jump(0.0);
        }
        if let Some(leaf) = &mut self.leaf {
            busy |= leaf.part.update(shell, dt);
        }
        if self.control.seen() {
            let tall = match (&page, &self.leaf) {
                // A menu is as tall as its entries.
                (Some(page), Some(leaf)) if page == "tray" => (HEAD + leaf.part.natural().unwrap_or(PAGE)).min(PAGE),
                (Some(_), _) => PAGE,
                _ => Self::control_tall(shell),
            };
            busy |= self.control.stretch(tall.min(room), dt);
        }
        for slider in &mut self.sliders {
            busy |= slider.step(dt);
        }
        let wide = WIDE.min(across);
        let area = [size[0], size[1] - floor];
        self.notes.place(self.rail, area, wide, 0.0);
        self.middle.place(self.rail, area, broad, 0.5);
        self.control.place(self.rail, area, wide, 1.0);
        busy
    }

    fn drop_leaf(&mut self, shell: &Shell) {
        if let Some(mut leaf) = self.leaf.take() {
            leaf.part.close(shell);
            self.dropped.push(leaf.part);
            self.grabbed = false;
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        let news = self.news.as_ref().and_then(|p| p.deadline());
        let leaf = self.leaf.as_ref().and_then(|l| l.part.deadline());
        [news, leaf, self.board.deadline()].into_iter().flatten().min()
    }

    /// The part that lives in the open card, and its place on the screen.
    fn inner(&mut self) -> Option<(&mut Box<dyn Part>, [f32; 4])> {
        if self.notes.open {
            let [x, y, w, h] = self.notes.rect;
            return self.news.as_mut().map(|n| (n, [x, y + HEAD, w, h - HEAD]));
        }
        let [x, y, ..] = self.control.rect;
        let leaf = self.leaf.as_mut().filter(|_| self.turn.target > 0.5)?;
        let r = leaf.rect;
        Some((&mut leaf.part, [x + r[0], y + r[1], r[2], r[3]]))
    }

    /// Whether there is something to scroll at this point.
    pub fn scrolls(&mut self, shell: &Shell, p: [f32; 2]) -> bool {
        if self.middle.open {
            let [x, y, ..] = self.middle.rect;
            return inside(self.middle.rect, p) && self.board.scrolls(shell, [p[0] - x, p[1] - y]);
        }
        self.inner().is_some_and(|(part, rect)| inside(rect, p) && part.scrolls())
    }

    pub fn key(&mut self, shell: &Shell, key: &crate::ui::input::Key) -> bool {
        if self.middle.open {
            return self.board.key(shell, key);
        }
        self.inner().is_some_and(|(part, _)| part.key(shell, key))
    }

    /// A page may ask for something to be typed.
    pub fn typing(&self, shell: &Shell) -> bool {
        self.middle.open && self.board.typing(shell) || self.control.open && self.leaf.as_ref().is_some_and(|l| l.part.typing())
    }

    fn set_level(shell: &Shell, row: usize, part: f32) {
        if row == 0 {
            shell.ask(Request::Brightness { percent: (part * 100.0).round().max(1.0) as u8 });
        } else {
            parts::sound::set_volume(shell, part);
        }
    }

    pub fn input(&mut self, shell: &Shell, input: Input) -> bool {
        if !self.open() {
            return false;
        }
        match input {
            Input::Move(p) => self.pointer = Some(p),
            Input::Leave => self.pointer = None,
            _ => {}
        }
        if self.middle.open {
            self.middle_input(shell, input);
            return true;
        }
        let card = if self.notes.open { &self.notes } else { &self.control };
        let (rect, hit) = (card.rect, card.hit(self.pointer));
        // The levels, unless a page is over them.
        if self.control.open && self.turn.target < 0.5 {
            let mut told = vec![input];
            match (input, self.waiting, self.pointer) {
                (Input::Press(LEFT), _, Some(p)) => {
                    self.waiting = Some(p);
                    told.clear();
                }
                // To the side it is for the level.
                (Input::Move(p), Some(from), _) if (p[0] - from[0]).abs() > SURE && (p[0] - from[0]).abs() > (p[1] - from[1]).abs() => {
                    self.waiting = None;
                    told = vec![Input::Move(from), Input::Press(LEFT), input];
                }
                (Input::Release(LEFT), Some(from), at) => {
                    self.waiting = None;
                    if at.is_some_and(|p| (p[0] - from[0]).hypot(p[1] - from[1]) < SURE) {
                        told = vec![Input::Press(LEFT), input];
                    }
                }
                _ => {}
            }
            let mut held = false;
            for (told, row) in told.into_iter().flat_map(|t| [(t, 0), (t, 1)]) {
                match self.sliders[row].input(offset(told, rect[0], rect[1])) {
                    Some(Slid::Moved(part)) => {
                        self.asked[row] = Some(part);
                        Self::set_level(shell, row, part);
                        held = true;
                    }
                    Some(Slid::Turned(step)) => {
                        let now = Self::level(shell, row).0;
                        Self::set_level(shell, row, (now + step as f32 * 0.05).clamp(0.0, 1.0));
                        held = true;
                    }
                    Some(Slid::Dropped) => {
                        self.asked[row] = None;
                        held = true;
                    }
                    None => {}
                }
            }
            if held {
                return true;
            }
        }
        let (pointer, grabbed) = (self.pointer, self.grabbed);
        let mut taken = false;
        if hit.is_none() || grabbed {
            if let Some((part, r)) = self.inner() {
                let over = pointer.is_some_and(|p| inside(r, p));
                if over || grabbed || input == Input::Leave {
                    part.input(shell, offset(input, r[0], r[1]));
                    taken = over || grabbed;
                }
            }
        }
        match input {
            Input::Press(LEFT) => {
                self.grabbed = taken;
                self.beside = !pointer.is_some_and(|p| inside(rect, p));
                self.pressed = hit;
            }
            Input::Release(LEFT) => {
                let pressed = self.pressed.take();
                if std::mem::take(&mut self.beside) && !pointer.is_some_and(|p| inside(rect, p)) && pointer.is_some() {
                    shell.panels.borrow_mut().close();
                } else if !std::mem::take(&mut self.grabbed) && pressed.is_some() && pressed == hit {
                    self.run(shell, hit);
                }
            }
            _ => {}
        }
        true
    }

    /// A tap beside the dashboard puts it away, everything else is for what is in it.
    fn middle_input(&mut self, shell: &Shell, input: Input) {
        let rect = self.middle.rect;
        let outside = self.pointer.is_some_and(|p| !inside(rect, p));
        if input == Input::Press(LEFT) {
            self.beside = outside;
        }
        if !self.beside {
            self.board.input(shell, offset(input, rect[0], rect[1]));
        } else if input == Input::Release(LEFT) {
            self.beside = false;
            if outside {
                shell.panels.borrow_mut().close();
            }
        }
    }

    fn run(&mut self, shell: &Shell, hit: Option<Hit>) {
        match hit {
            Some(Hit::Panel(name)) => {
                let screen = shell.panels.borrow().screen.clone();
                shell.panels.borrow_mut().show(name, &screen, true);
            }
            Some(Hit::Lock) => {
                shell.panels.borrow_mut().close();
                shell.ask(Request::Lock);
            }
            Some(Hit::Mode("models")) => shell.llama.borrow().toggle_service(),
            Some(Hit::Mode(name)) => modes::run(shell, name),
            Some(Hit::Page(name)) => {
                let mut panels = shell.panels.borrow_mut();
                panels.shade_page = Some(name.to_owned());
                panels.changed = true;
            }
            Some(Hit::Back) => {
                let mut panels = shell.panels.borrow_mut();
                panels.shade_page = None;
                panels.changed = true;
            }
            Some(Hit::Level(1)) => {
                if let Some(sink) = &shell.audio.sink {
                    let _ = shell.sound.send(Ask::Mute { sink: true, name: sink.name.clone(), muted: !sink.muted });
                }
            }
            Some(Hit::Level(_)) => {
                let mut tools = shell.tools.borrow_mut();
                if tools.has_night {
                    let on = tools.night();
                    tools.set_night(!on);
                }
            }
            Some(Hit::Music(key)) => {
                let players = shell.players.borrow();
                let Some(player) = players.active() else { return };
                let bus = player.bus.clone();
                let _ = shell.music.send(match key {
                    0 => mpris::Ask::Previous(bus),
                    1 => mpris::Ask::Toggle(bus),
                    2 => mpris::Ask::Next(bus),
                    _ => mpris::Ask::Raise(bus),
                });
                drop(players);
                if key > 2 {
                    shell.panels.borrow_mut().clear();
                }
            }
            Some(Hit::Tray(key)) => {
                let Some(item) = shell.tray.iter().find(|i| i.key == key) else { return };
                if item.menu.is_some() {
                    shell.tray_menu.borrow_mut().page = key;
                    let mut panels = shell.panels.borrow_mut();
                    panels.shade_page = Some("tray".to_owned());
                    panels.changed = true;
                } else {
                    let _ = shell.trays.send(tray::Ask::Activate(key, 0, 0));
                    shell.panels.borrow_mut().clear();
                }
            }
            Some(Hit::Raise) => {
                let key = shell.tray_menu.borrow().page.clone();
                let _ = shell.trays.send(tray::Ask::Activate(key, 0, 0));
                shell.panels.borrow_mut().clear();
            }
            Some(Hit::Silent) => modes::run(shell, "silent"),
            Some(Hit::Clear) => shell.notes.borrow_mut().dismiss_all(),
            None => {}
        }
    }

    fn level(shell: &Shell, row: usize) -> (f32, bool) {
        if row == 0 {
            (shell.state.brightness.unwrap_or(0) as f32 / 100.0, false)
        } else {
            shell.audio.sink.as_ref().map_or((0.0, false), |s| (s.volume, s.muted))
        }
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>) {
        for mut part in self.dropped.drain(..) {
            part.free(paint.renderer);
        }
        self.board.sweep(paint.renderer);
        for card in [&mut self.notes, &mut self.middle, &mut self.control] {
            if !card.seen() {
                card.still.free(paint.renderer);
            }
        }
        if !self.seen() {
            return;
        }
        let theme = &shell.theme;
        let [w, h] = self.size;
        let veil = self.notes.slide.value.max(self.middle.slide.value).max(self.control.slide.value).clamp(0.0, 1.0);
        let [left, top, right] = self.rail.insets();
        let under = [left, top, w - left - right, h - top - self.floor];
        paint.rect(under, alpha(theme.surface, 0.6 * veil), 0.0);
        // The cards come from behind the status.
        paint.with_clip(under, |paint| {
            if self.notes.slide.value > 0.001 {
                let slides = self.notes.slides();
                let rect = self.notes.rect;
                let mut still = std::mem::take(&mut self.notes.still);
                sliding(&mut still, slides, paint, passes, rect, |paint, passes, rect| self.draw_notes(shell, paint, passes, rect));
                self.notes.still = still;
            }
            if self.middle.slide.value > 0.001 {
                let (slides, rect) = (self.middle.slides(), self.middle.rect);
                sliding(&mut self.middle.still, slides, paint, passes, rect, |paint, passes, rect| {
                    Plate::default().draw(paint, theme, shell.look.drift, rect);
                    paint.with_origin([rect[0], rect[1]], |paint| self.board.draw(shell, paint, passes, [rect[2], rect[3]]));
                });
            }
            if self.control.slide.value > 0.001 {
                let slides = self.control.slides();
                let rect = self.control.rect;
                let mut still = std::mem::take(&mut self.control.still);
                sliding(&mut still, slides, paint, passes, rect, |paint, passes, rect| self.draw_control(shell, paint, passes, rect));
                self.control.still = still;
            }
        });
    }

    fn draw_notes(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, rect: [f32; 4]) {
        let theme = &shell.theme;
        let [_, _, w, h] = rect;
        Plate::default().draw(paint, theme, shell.look.drift, rect);
        let (silent, count) = {
            let notes = shell.notes.borrow();
            (notes.silent, notes.list.len())
        };
        let pressed = self.pressed.clone();
        let mut hits = Vec::new();
        paint.with_origin([rect[0], rect[1]], |paint| {
            heading(paint, theme, if count > 0 { format!("Notifications {count}") } else { "Notifications".into() }, PAD + 4.0);
            let mut x = w - PAD - KEY + 4.0;
            if count > 0 {
                let words = "Clear all";
                let wide = paint.measure(words, Font::mono(LETTERS))[0] + 32.0;
                x = w - PAD - wide + 4.0;
                let r = [x, 8.0, wide, KEY];
                key(paint, theme, r, words, false, false, pressed == Some(Hit::Clear));
                hits.push((Hit::Clear, r));
                x -= KEY + 8.0;
            }
            let r = [x, 8.0, KEY, KEY];
            key(paint, theme, r, if silent { "notifications_off" } else { "notifications" }, true, silent, pressed == Some(Hit::Silent));
            hits.push((Hit::Silent, r));
            if count == 0 {
                paint.centered(
                    if silent { "Silent: nothing will pop up" } else { "Nothing new" },
                    Font::mono(LETTERS),
                    [0.0, HEAD, w, 112.0],
                    theme.text_dim,
                );
            }
            if let Some(news) = &mut self.news {
                let inner = [w, h - HEAD];
                paint.with_clip([2.0, HEAD, w - 4.0, inner[1] - 2.0], |paint| {
                    paint.with_origin([0.0, HEAD], |paint| news.draw(shell, paint, passes, inner));
                });
            }
        });
        self.notes.hits = hits;
    }

    fn draw_control(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, rect: [f32; 4]) {
        let theme = &shell.theme;
        let [_, _, w, h] = rect;
        Plate::default().draw(paint, theme, shell.look.drift, rect);
        let turn = self.turn.value.clamp(0.0, 1.0);
        let mut hits = Vec::new();
        paint.with_origin([rect[0], rect[1]], |paint| {
            paint.with_clip([2.0, 2.0, w - 4.0, h - 4.0], |paint| {
                // The page pushes the controls out to the side.
                if turn < 0.998 {
                    let mut found = Vec::new();
                    paint.with_origin([-turn * w, 0.0], |paint| self.draw_modes(shell, paint, w, &mut found));
                    if self.turn.target < 0.5 {
                        hits = found;
                    }
                }
                if turn > 0.002 && self.leaf.is_some() {
                    let mut found = Vec::new();
                    paint.with_origin([(1.0 - turn) * w, 0.0], |paint| self.draw_leaf(shell, paint, passes, [w, h], &mut found));
                    if self.turn.target > 0.5 {
                        hits = found;
                    }
                }
            });
        });
        self.control.hits = hits;
    }

    fn draw_leaf(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, [w, h]: [f32; 2], hits: &mut Vec<(Hit, [f32; 4])>) {
        let theme = &shell.theme;
        let Some(leaf) = &mut self.leaf else { return };
        let back = [8.0, 8.0, KEY, KEY];
        key(paint, theme, back, "arrow_back", true, false, self.pressed == Some(Hit::Back));
        hits.push((Hit::Back, back));
        let item = shell.tray.iter().find(|i| leaf.name == "tray" && i.key == shell.tray_menu.borrow().page);
        let (title, switch): (&str, Option<(&'static str, bool)>) = match leaf.name.as_str() {
            "wifi" => ("Wi-Fi", Some(("wifi", shell.system.network.wifi_enabled))),
            "bluetooth" => ("Bluetooth", Some(("bluetooth", shell.system.bluetooth.as_ref().is_some_and(|b| b.enabled)))),
            "models" => ("Models", Some(("models", shell.llama.borrow().running()))),
            "tray" => (item.map_or("", |i| i.name()), None),
            _ => ("Appearance", None),
        };
        let left = 8.0 + KEY + 16.0;
        let title = paint.elided(title, Font::mono(20.0), w - left - PAD - KEY - 8.0);
        heading(paint, theme, title, left);
        if item.is_some_and(|i| !i.only_menu) {
            let r = [w - PAD - KEY + 4.0, 8.0, KEY, KEY];
            key(paint, theme, r, "open_in_new", true, false, self.pressed == Some(Hit::Raise));
            hits.push((Hit::Raise, r));
        }
        if let Some((name, on)) = switch {
            let r = [w - PAD - 64.0, 14.0, 64.0, 36.0];
            paint.outline(r, if on { theme.text } else { theme.low }, if on { theme.text } else { theme.text_dim }, 1.0, 18.0);
            let x = if on { r[0] + r[2] - 32.0 } else { r[0] + 4.0 };
            paint.rect([x, r[1] + 4.0, 28.0, 28.0], if on { theme.surface } else { theme.text_dim }, 14.0);
            hits.push((Hit::Mode(name), [r[0] - 8.0, 4.0, r[2] + 16.0, 56.0]));
        }
        leaf.rect = [0.0, HEAD, w, h - HEAD];
        let part = &mut leaf.part;
        paint.with_origin([0.0, HEAD], |paint| part.draw(shell, paint, passes, [w, h - HEAD]));
    }

    fn draw_modes(&mut self, shell: &Shell, paint: &mut Paint, w: f32, hits: &mut Vec<(Hit, [f32; 4])>) {
        let theme = &shell.theme;
        let system = &shell.system;
        let pressed = self.pressed.clone();
        let is = |hit: &Hit| pressed.as_ref() == Some(hit);
        let line = paint.measure("A", Font::mono(LETTERS))[1];
        // The battery, and where to go from here.
        if let Some(battery) = &system.battery {
            let tone = if system.battery_low() { theme.error } else { theme.text };
            paint.centered(&system.battery_icon(), Font::icons(20.0), [PAD, 8.0, 24.0, KEY], tone);
            let words = format!("{}%{}", battery.percent, if system.on_battery { "" } else { " charging" });
            paint.label(&words, Font::mono(LETTERS), PAD + 32.0, 8.0 + (KEY - line) / 2.0, tone);
        }
        let mut x = w - PAD - KEY + 4.0;
        let mut keys = vec![(Hit::Panel("power"), "power_settings_new"), (Hit::Lock, "lock"), (Hit::Panel("settings"), "settings")];
        // Its tools are here while a pen is in use.
        if shell.state.pen {
            keys.push((Hit::Panel("pen"), "stylus"));
        }
        for (hit, icon) in keys {
            let r = [x, 8.0, KEY, KEY];
            key(paint, theme, r, icon, true, false, is(&hit));
            hits.push((hit, r));
            x -= KEY + 8.0;
        }
        let mut y = HEAD;
        let inner = w - 2.0 * PAD;
        let (big, small) = Self::modes(shell);
        // The icon is the switch, and the words open what is behind it.
        for (i, name) in big.iter().enumerate() {
            let alone = i + 1 == big.len() && i % 2 == 0;
            let wide = if alone { inner } else { (inner - GAP) / 2.0 };
            let r = [PAD + (i % 2) as f32 * (wide + GAP), y + (i / 2) as f32 * (BIG + GAP), wide, BIG];
            let mode = modes::tile(shell, name);
            let (title, detail, icon, on) = match *name {
                "models" => {
                    let on = shell.llama.borrow().running();
                    ("Models", if on { "On".to_owned() } else { "Off".to_owned() }, mode.icon, on)
                }
                "phosphor" => ("Look", mode.title, mode.icon, false),
                "wifi" => ("Wi-Fi", mode.detail, mode.icon, mode.active),
                _ => ("Bluetooth", mode.detail, mode.icon, mode.active),
            };
            let page: &'static str = if *name == "phosphor" { "wallpapers" } else { name };
            let (switch, open) = (Hit::Mode(name), Hit::Page(page));
            paint.outline(r, if is(&open) { theme.hover() } else { theme.low }, theme.edge(), 1.0, RADIUS + 4.0);
            let knob = [r[0] + 8.0, r[1] + 8.0, BIG - 16.0, BIG - 16.0];
            paint.outline(knob, if is(&switch) { theme.hover() } else { theme.surface }, theme.edge(), 1.0, RADIUS);
            if on {
                charge(paint, theme, shell.look.drift, knob, RADIUS);
            }
            paint.centered(&icon, Font::icons(20.0), knob, if on { theme.text } else { theme.dull() });
            let left = knob[0] + knob[2] + 12.0;
            let room = r[0] + r[2] - left - 26.0;
            let title = paint.elided(title, Font::mono(LETTERS), room);
            let detail = paint.elided(&detail, Font::mono(14.0), room);
            paint.label(&title, Font::mono(LETTERS), left, r[1] + BIG / 2.0 - line, theme.text);
            paint.label(&detail, Font::mono(14.0), left, r[1] + BIG / 2.0 + 2.0, theme.text_dim);
            paint.centered("chevron_right", Font::icons(20.0), [r[0] + r[2] - 26.0, r[1], 20.0, BIG], theme.text_dim);
            // The look has nothing to switch.
            if *name != "phosphor" {
                hits.push((switch, [r[0], r[1], BIG, BIG]));
            }
            hits.push((open, r));
        }
        y += big.len().div_ceil(2) as f32 * (BIG + GAP);
        let wide = (inner - 3.0 * GAP) / 4.0;
        for (i, name) in small.iter().enumerate() {
            let r = [PAD + (i % 4) as f32 * (wide + GAP), y + (i / 4) as f32 * (SMALL + GAP), wide, SMALL];
            let mode = modes::tile(shell, name);
            let hit = Hit::Mode(name);
            crate::ui::tile::Tile {
                icon: &mode.icon,
                title: &mode.title,
                active: mode.active,
                hovered: is(&hit),
                paged: false,
                tone: None,
            }
            .draw(paint, theme, shell.look.drift, r);
            hits.push((hit, r));
        }
        y += small.len().div_ceil(4) as f32 * (SMALL + GAP);
        for row in Self::levels(shell) {
            let (level, off) = Self::level(shell, row);
            let icon = if row == 0 {
                if shell.tools.borrow_mut().night() { "bedtime" } else { "light_mode" }
            } else {
                super::levels::volume_icon(level, off)
            };
            let level = self.asked[row].unwrap_or(level);
            let r = [PAD, y, LEVEL, LEVEL];
            key(paint, theme, r, icon, true, false, is(&Hit::Level(row)));
            hits.push((Hit::Level(row), r));
            let slider = [PAD + LEVEL + 14.0, y + 4.0, inner - LEVEL - 14.0 - 58.0, LEVEL - 8.0];
            self.sliders[row].draw(paint, theme, slider, level, if off { theme.text_dim } else { theme.text }, shell.look.time);
            let words = format!("{}", (level.clamp(0.0, 1.0) * 100.0).round());
            let wide = paint.measure(&words, Font::mono(20.0));
            paint.label(&words, Font::mono(20.0), w - PAD - wide[0], y + (LEVEL - wide[1]) / 2.0, theme.text);
            y += LEVEL + GAP;
        }
        // The tray.
        let items = traymenu::items(shell);
        let wide = (inner - (ACROSS - 1) as f32 * GAP) / ACROSS as f32;
        for (i, item) in items.iter().enumerate() {
            let r = [PAD + (i % ACROSS) as f32 * (wide + GAP), y + (i / ACROSS) as f32 * (TRAY + GAP), wide, TRAY];
            let hit = Hit::Tray(item.key.clone());
            let over = is(&hit);
            paint.outline(r, if over { theme.hover() } else { theme.low }, if over { theme.text } else { theme.edge() }, 1.0, RADIUS);
            traymenu::emblem(shell, paint, item, [(r[0] + (wide - 28.0) / 2.0).round(), r[1] + (TRAY - 28.0) / 2.0, 28.0, 28.0]);
            hits.push((hit, r));
        }
        y += items.len().div_ceil(ACROSS) as f32 * (TRAY + GAP);
        // What plays.
        let players = shell.players.borrow();
        let Some(player) = players.active() else { return };
        let r = [PAD, y, inner, MUSIC];
        paint.outline(r, theme.low, theme.edge(), 1.0, RADIUS + 4.0);
        let cover = [r[0] + 10.0, r[1] + 10.0, MUSIC - 20.0, MUSIC - 20.0];
        match shell.art(&player.art) {
            Some(texture) => paint.image(texture, cover, RADIUS, 1.0),
            None => {
                paint.rect(cover, theme.surface, RADIUS);
                paint.centered("music_note", Font::icons(20.0), cover, theme.text_dim);
            }
        }
        let mut x = r[0] + r[2] - 8.0 - 3.0 * KEY;
        let left = cover[0] + cover[2] + 12.0;
        let room = x - left - 8.0;
        for (i, icon) in ["skip_previous", if player.playing { "pause" } else { "play_arrow" }, "skip_next"].into_iter().enumerate() {
            let k = [x, r[1] + (MUSIC - KEY) / 2.0, KEY, KEY];
            if is(&Hit::Music(i)) {
                paint.rect(k, theme.hover(), KEY / 2.0);
            }
            paint.centered(icon, Font::icons(20.0), k, theme.text);
            hits.push((Hit::Music(i), k));
            x += KEY;
        }
        let title = if player.title.is_empty() { &player.identity } else { &player.title };
        let title = paint.elided(title, Font::mono(LETTERS), room);
        let artist = paint.elided(&player.artist, Font::mono(14.0), room);
        paint.label(&title, Font::mono(LETTERS), left, r[1] + MUSIC / 2.0 - line, theme.text);
        paint.label(&artist, Font::mono(14.0), left, r[1] + MUSIC / 2.0 + 2.0, theme.text_dim);
        if player.can_raise {
            hits.push((Hit::Music(3), r));
        }
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        self.board.free(renderer);
        for card in [&mut self.notes, &mut self.middle, &mut self.control] {
            card.still.free(renderer);
        }
        let leaf = self.leaf.as_mut().map(|l| &mut l.part);
        for part in self.news.iter_mut().chain(leaf).chain(&mut self.dropped) {
            part.free(renderer);
        }
    }
}

/// Draws a card, through a picture of it while it slides. `content` is told where to draw it.
fn sliding(
    still: &mut Still,
    slides: bool,
    paint: &mut Paint,
    passes: &mut Vec<Pass>,
    rect: [f32; 4],
    content: impl FnOnce(&mut Paint, &mut Vec<Pass>, [f32; 4]),
) {
    if slides {
        still.draw(paint, passes, rect, SHADOW, |paint, passes| content(paint, passes, [0.0, 0.0, rect[2], rect[3]]));
    } else {
        still.rest();
        content(paint, passes, rect);
    }
}

fn heading(paint: &mut Paint, theme: &Theme, words: String, x: f32) {
    let tall = paint.measure("A", Font::mono(20.0))[1];
    paint.label(&words, Font::mono(20.0), x, 8.0 + (KEY - tall) / 2.0, theme.text);
}

/// A round button for a finger.
fn key(paint: &mut Paint, theme: &Theme, rect: [f32; 4], words: &str, icon: bool, on: bool, pressed: bool) {
    let fill = if on { theme.text } else if pressed { theme.hover() } else { theme.low };
    paint.outline(rect, fill, if pressed || on { theme.text } else { theme.edge() }, 1.0, rect[3] / 2.0);
    let font = if icon { Font::icons(20.0) } else { Font::mono(LETTERS) };
    paint.centered(words, font, rect, if on { theme.surface } else { theme.text });
}
