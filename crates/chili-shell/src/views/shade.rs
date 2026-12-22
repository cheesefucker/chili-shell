//! The shade of a tablet: everything of the drawer and the dashboard in one sheet pulled down
//! from the top. The quick things on the left, the news or a theme of the dashboard on the right.

use chili_gfx::{Pass, renderer::Renderer};
use chili_ipc::Request;

use crate::{
    parts::{self, Part},
    shell::Shell,
    system::{audio::Ask, time},
    ui::{
        button::Button,
        input::{Input, LEFT, inside, offset},
        marks::Plate,
        motion::Spring,
        paint::Paint,
        slider::{Slid, Slider},
        text::Font,
        theme::{LETTERS, STATUS_HEIGHT, alpha},
    },
};

const MARGIN: f32 = 24.0;
const GAP: f32 = 16.0;
const HEADER: f32 = 92.0;
const TABS: f32 = 60.0;
const LEVEL: f32 = 56.0;

#[derive(Debug, Clone, PartialEq)]
enum Hit {
    Header(&'static str),
    Tab(String),
    Level(usize),
}

struct Held {
    name: String,
    part: Box<dyn Part>,
    rect: [f32; 4],
}

pub struct Shade {
    open: bool,
    /// Open, or on its way with a finger.
    shown: bool,
    slide: Spring,
    tab: String,
    held: Vec<Held>,
    dropped: Vec<Box<dyn Part>>,
    scroll: f32,
    tall: f32,
    pointer: Option<[f32; 2]>,
    /// The part that took the press.
    grabbed: Option<usize>,
    under: Option<usize>,
    hits: Vec<(Hit, [f32; 4])>,
    pressed: Option<Hit>,
    sliders: [Slider; 2],
    asked: [Option<f32>; 2],
    size: [f32; 2],
}

impl Shade {
    pub fn new() -> Self {
        Self {
            open: false,
            shown: false,
            slide: Spring::new(0.0, 260.0, 30.0).precision(0.002),
            tab: "news".into(),
            held: Vec::new(),
            dropped: Vec::new(),
            scroll: 0.0,
            tall: 0.0,
            pointer: None,
            grabbed: None,
            under: None,
            hits: Vec::new(),
            pressed: None,
            sliders: [Slider::new(), Slider::new()],
            asked: [None; 2],
            size: [0.0; 2],
        }
    }

    pub fn open(&self) -> bool {
        self.open
    }

    pub fn seen(&self) -> bool {
        self.open || self.slide.value > 0.001
    }

    fn two(&self) -> bool {
        let [w, h] = self.size;
        w > h && w - 2.0 * MARGIN > 530.0 + GAP + 500.0
    }

    fn quick_width(&self) -> f32 {
        if self.two() { 530.0 } else { self.size[0] - 2.0 * MARGIN }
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

    /// The parts it shows now.
    fn wanted(&self, shell: &Shell) -> Vec<String> {
        let mut all = vec!["modes".to_owned()];
        if self.two() && shell.players.borrow().active().is_some() {
            all.push("player".into());
        }
        let panels = shell.panels.borrow();
        if let Some(page) = &panels.shade_page {
            all.push(page.clone());
            return all;
        }
        match panels.themes().find(|t| t.name == self.tab) {
            Some(theme) => all.extend(
                theme.left.iter().chain(theme.right).chain(theme.wide).filter(|n| panels.exists(n)).map(|n| (*n).to_owned()),
            ),
            None => all.push("news".into()),
        }
        all
    }

    pub fn update(&mut self, shell: &Shell, screen: &str, size: [f32; 2], dt: f32) -> bool {
        self.size = size;
        let (open, pulled) = {
            let panels = shell.panels.borrow();
            (
                panels.open == "shade" && panels.screen == screen && shell.tablet(),
                panels.pulled("shade", screen).filter(|_| shell.tablet()),
            )
        };
        self.open = open;
        let shown = open || pulled.is_some();
        if shown != self.shown {
            self.shown = shown;
            if !shown {
                for held in &mut self.held {
                    held.part.close(shell);
                }
            }
        }
        self.slide.set(pulled.unwrap_or(if open { 1.0 } else { 0.0 }));
        self.slide.hold(pulled.is_some());
        let mut busy = self.slide.step(dt);
        if !shown {
            if self.slide.value <= 0.001 {
                self.dropped.extend(self.held.drain(..).map(|h| h.part));
            }
            return busy;
        }
        let wanted = self.wanted(shell);
        if wanted.iter().ne(self.held.iter().map(|h| &h.name)) {
            let mut old: Vec<Held> = std::mem::take(&mut self.held);
            for name in wanted {
                if let Some(at) = old.iter().position(|h| h.name == name) {
                    self.held.push(old.remove(at));
                } else if let Some((part, part_size)) = parts::make(shell, &name, self.quick_width(), size[1]) {
                    self.held.push(Held { name, part, rect: [0.0, 0.0, part_size[0], part_size[1]] });
                }
            }
            for mut gone in old {
                gone.part.close(shell);
                self.dropped.push(gone.part);
            }
            self.grabbed = None;
            self.under = None;
        }
        for held in &mut self.held {
            busy |= held.part.update(shell, dt);
        }
        for slider in &mut self.sliders {
            busy |= slider.step(dt);
        }
        busy
    }

    pub fn deadline(&self) -> Option<std::time::Instant> {
        self.held.iter().filter_map(|h| h.part.deadline()).min()
    }

    fn part_at(&self, p: [f32; 2]) -> Option<usize> {
        self.held.iter().position(|h| inside(h.rect, p))
    }

    pub fn input(&mut self, shell: &Shell, input: Input) -> bool {
        if !self.open {
            return false;
        }
        match input {
            Input::Move(p) => self.pointer = Some(p),
            Input::Leave => self.pointer = None,
            _ => {}
        }
        // The levels.
        for (row, slider) in self.sliders.iter_mut().enumerate() {
            match slider.input(input) {
                Some(Slid::Moved(part)) => {
                    let part = part.clamp(0.0, 1.0);
                    self.asked[row] = Some(part);
                    if row == 0 {
                        shell.ask(Request::Brightness { percent: (part * 100.0).round().max(1.0) as u8 });
                    } else {
                        parts::sound::set_volume(shell, part);
                    }
                    return true;
                }
                Some(Slid::Turned(step)) => {
                    let now = if row == 0 {
                        shell.state.brightness.unwrap_or(0) as f32 / 100.0
                    } else {
                        shell.audio.sink.as_ref().map_or(0.0, |s| s.volume)
                    };
                    let part = (now + step as f32 * 0.05).clamp(0.0, 1.0);
                    if row == 0 {
                        shell.ask(Request::Brightness { percent: (part * 100.0).round().max(1.0) as u8 });
                    } else {
                        parts::sound::set_volume(shell, part);
                    }
                    return true;
                }
                Some(Slid::Dropped) => {
                    self.asked[row] = None;
                    return true;
                }
                None => {}
            }
        }
        // The part under the pointer, or the one that holds the press.
        let at = self.pointer.and_then(|p| self.part_at(p));
        let target = self.grabbed.or(at);
        if self.under != target && self.grabbed.is_none() {
            if let Some(before) = self.under.and_then(|i| self.held.get_mut(i)) {
                before.part.input(shell, Input::Leave);
            }
            self.under = target;
        }
        match input {
            Input::Press(LEFT) => self.grabbed = at,
            Input::Release(LEFT) => {
                if let Some(i) = self.grabbed.take() {
                    let held = &mut self.held[i];
                    held.part.input(shell, offset(input, held.rect[0], held.rect[1]));
                    return true;
                }
            }
            _ => {}
        }
        if let Some(held) = target.and_then(|i| self.held.get_mut(i)) {
            let taken = held.part.input(shell, offset(input, held.rect[0], held.rect[1]));
            if taken || !matches!(input, Input::Scroll { .. }) {
                return true;
            }
        }
        if let Input::Scroll { dy, fingers } = input {
            let room = self.size[1] - MARGIN - (STATUS_HEIGHT + MARGIN + TABS + GAP);
            self.scroll = (self.scroll + crate::ui::input::scrolled(dy, fingers, 60.0)).clamp(0.0, (self.tall - room).max(0.0));
            return true;
        }
        let over = self.pointer.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(h, _)| h.clone());
        match input {
            Input::Press(LEFT) => self.pressed = over,
            Input::Release(LEFT) => {
                if self.pressed.take().is_some_and(|p| Some(&p) == over.as_ref()) {
                    match over {
                        Some(Hit::Header(what)) => match what {
                            "lock" => shell.ask(Request::Lock),
                            other => {
                                let screen = shell.panels.borrow().screen.clone();
                                shell.panels.borrow_mut().show(other, &screen, true);
                            }
                        },
                        Some(Hit::Tab(name)) => {
                            shell.panels.borrow_mut().shade_page = None;
                            self.tab = name;
                            self.scroll = 0.0;
                        }
                        Some(Hit::Level(row)) => {
                            if row == 1
                                && let Some(sink) = &shell.audio.sink
                            {
                                let _ = shell.sound.send(Ask::Mute { sink: true, name: sink.name.clone(), muted: !sink.muted });
                            } else if row == 0 {
                                let mut tools = shell.tools.borrow_mut();
                                if tools.has_night {
                                    let on = tools.night();
                                    tools.set_night(!on);
                                }
                            }
                        }
                        None => {}
                    }
                }
            }
            _ => {}
        }
        true
    }

    /// Lays out the parts: the quick ones in a column, the rest beside them or under them.
    /// Returns where the header, the levels and the tabs are.
    fn place(&mut self, shell: &Shell, top: f32) -> ([f32; 4], [f32; 4], [f32; 4]) {
        let [w, h] = self.size;
        let two = self.two();
        let quick_w = self.quick_width();
        let mut y = top + MARGIN;
        let header = [MARGIN, y, quick_w, HEADER];
        y += HEADER + GAP;
        let rows = Self::levels(shell).len() as f32;
        let mut levels = [0.0; 4];
        // The modes first, then the levels, then the player if it fits.
        for held in &mut self.held {
            if held.name == "modes" {
                held.rect = [MARGIN, y, quick_w, held.rect[3]];
                y += held.rect[3] + GAP;
                levels = [MARGIN, y, quick_w, rows * LEVEL + (rows - 1.0).max(0.0) * 6.0 + 24.0];
                y += levels[3] + GAP;
            }
        }
        for held in &mut self.held {
            if held.name == "player" {
                let fits = y + held.rect[3] <= h - MARGIN;
                held.rect = if fits { [MARGIN, y, 530.0, held.rect[3]] } else { [-10000.0, 0.0, 0.0, 0.0] };
            }
        }
        let (rest_x, rest_y) = if two { (MARGIN + quick_w + GAP, top + MARGIN) } else { (MARGIN, y) };
        let rest_w = w - MARGIN - rest_x;
        let tabs = [rest_x, rest_y, rest_w, TABS];
        let content_y = rest_y + TABS + GAP;
        let content_h = h - MARGIN - content_y;
        let left = rest_x + ((rest_w - 929.0) / 2.0).max(0.0);
        let panels = shell.panels.borrow();
        let theme = panels.themes().find(|t| t.name == self.tab);
        let page = panels.shade_page.clone();
        let mut columns = [content_y - self.scroll; 2];
        let mut tall: f32 = 0.0;
        for held in &mut self.held {
            match held.name.as_str() {
                "modes" | "player" => {}
                "news" => held.rect = [rest_x, content_y, rest_w, content_h],
                name if page.as_deref() == Some(name) => held.rect = [rest_x, content_y, rest_w, content_h],
                name => {
                    let Some(theme) = theme else { continue };
                    let column = if theme.left.contains(&name) {
                        Some(0)
                    } else if theme.right.contains(&name) {
                        Some(1)
                    } else {
                        None
                    };
                    let (x, at) = match column {
                        Some(c) => (left + c as f32 * 554.0, columns[c]),
                        None => (left, columns[0].max(columns[1])),
                    };
                    held.rect = [x, at, held.rect[2], held.rect[3]];
                    let below = at + held.rect[3] + 24.0;
                    match column {
                        Some(c) => columns[c] = below,
                        None => columns = [below; 2],
                    }
                    tall = tall.max(below - (content_y - self.scroll));
                }
            }
        }
        self.tall = tall;
        let _ = content_h;
        (header, levels, tabs)
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>) {
        for mut part in self.dropped.drain(..) {
            part.free(paint.renderer);
        }
        if !self.seen() {
            return;
        }
        let theme = &shell.theme;
        let [w, h] = self.size;
        let shift = -(1.0 - self.slide.value) * h;
        let top = STATUS_HEIGHT + shift;
        paint.rect([0.0, shift, w, h], alpha(theme.surface, 0.94 * self.slide.value.clamp(0.0, 1.0)), 0.0);
        let (header, levels, tabs) = self.place(shell, top);
        let mut hits = Vec::new();
        let plate = |paint: &mut Paint, rect: [f32; 4]| {
            Plate::default().draw(paint, theme, shell.look.drift, rect);
        };
        // The clock and the buttons.
        plate(paint, header);
        let now = time::now();
        let clock = format!("{}:{}", now.hours(), now.minutes());
        let big = Font::mono(52.0);
        let s = paint.measure(&clock, big);
        paint.label(&clock, big, header[0] + 20.0, header[1] + (HEADER - s[1]) / 2.0, theme.text);
        let x = header[0] + 20.0 + s[0] + 20.0;
        let font = Font::mono(LETTERS);
        paint.label(&now.weekday_name().to_uppercase(), font, x, header[1] + 20.0, theme.text);
        paint.label(&format!("{} {}", now.day, now.month_name()).to_uppercase(), font, x, header[1] + 48.0, theme.text_dim);
        let over = self.pointer.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(h, _)| h.clone());
        for (i, (icon, what)) in [("settings", "settings"), ("lock", "lock"), ("power_settings_new", "power")].into_iter().enumerate() {
            let rect = [header[0] + header[2] - 14.0 - (3 - i) as f32 * 64.0 + 8.0, header[1] + 18.0, 56.0, 56.0];
            let hit = Hit::Header(what);
            let mut button = Button::icon(icon);
            button.hovered = over.as_ref() == Some(&hit);
            button.pressed = button.hovered && self.pressed.as_ref() == Some(&hit);
            button.draw(paint, theme, rect);
            hits.push((hit, rect));
        }
        // The levels.
        if levels[3] > 24.0 {
            plate(paint, levels);
            for (n, row) in Self::levels(shell).into_iter().enumerate() {
                let y = levels[1] + 12.0 + n as f32 * (LEVEL + 6.0);
                let (level, off, icon) = if row == 0 {
                    let night = shell.tools.borrow_mut().night();
                    (shell.state.brightness.unwrap_or(0) as f32 / 100.0, false, if night { "bedtime" } else { "light_mode" })
                } else {
                    let sink = shell.audio.sink.as_ref();
                    let volume = sink.map_or(0.0, |s| s.volume);
                    let muted = sink.is_some_and(|s| s.muted);
                    (volume, muted, crate::views::levels::volume_icon(volume, muted))
                };
                let level = self.asked[row].unwrap_or(level);
                let icon_rect = [levels[0] + 14.0, y, 56.0, 56.0];
                let mut button = Button::icon(icon);
                button.hovered = over.as_ref() == Some(&Hit::Level(row));
                button.draw(paint, theme, icon_rect);
                hits.push((Hit::Level(row), icon_rect));
                let slider = [levels[0] + 14.0 + 68.0, y + 6.0, levels[2] - 28.0 - 68.0 - 62.0, 44.0];
                let fill = if off { theme.text_dim } else { theme.text };
                self.sliders[row].draw(paint, theme, slider, level, fill, shell.look.time);
                let words = format!("{}", (level.clamp(0.0, 1.0) * 100.0).round());
                let size = paint.measure(&words, Font::mono(22.0));
                paint.label(&words, Font::mono(22.0), levels[0] + levels[2] - 14.0 - 6.0 - size[0], y + (LEVEL - size[1]) / 2.0, theme.text);
            }
        }
        // The tabs: the news and the themes of the dashboard.
        plate(paint, tabs);
        let news = shell.notes.borrow().list.len();
        let mut names = vec![("news".to_owned(), if news > 0 { format!("News {news}") } else { "News".into() })];
        names.extend(shell.panels.borrow().themes().map(|t| (t.name.to_owned(), t.name.to_owned())));
        let mut x = tabs[0] + 6.0;
        for (name, title) in names {
            let words = title.to_uppercase();
            let width = paint.measure(&words, font)[0] + 2.0 * 26.0_f32.min(tabs[2] / 30.0);
            let rect = [x, tabs[1] + 6.0, width, 48.0];
            let mut button = Button::words(&words);
            button.active = self.tab == name && shell.panels.borrow().shade_page.is_none();
            let hit = Hit::Tab(name);
            button.hovered = over.as_ref() == Some(&hit);
            button.draw(paint, theme, rect);
            hits.push((hit, rect));
            x += width + 6.0;
        }
        self.hits = hits;
        // The parts on their plates.
        let content_top = tabs[1] + TABS + GAP;
        for held in &mut self.held {
            let r = held.rect;
            if r[2] <= 0.0 {
                continue;
            }
            let page = shell.panels.borrow().shade_page.clone();
            let scrolled = !matches!(held.name.as_str(), "modes" | "player" | "news") && page.as_deref() != Some(held.name.as_str());
            let clip = if scrolled { [r[0] - 4.0, content_top, r[2] + 8.0, h - content_top] } else { [0.0, 0.0, w, h] };
            paint.with_clip(clip, |paint| {
                if held.name != "modes" {
                    Plate::default().draw(paint, theme, shell.look.drift, r);
                }
                let part = &mut held.part;
                paint.with_origin([r[0], r[1]], |paint| part.draw(shell, paint, passes, [r[2], r[3]]));
            });
        }
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        for held in &mut self.held {
            held.part.free(renderer);
        }
        for part in &mut self.dropped {
            part.free(renderer);
        }
    }
}
