//! The programs of a tablet, as on a phone: the search, the programs that come first and all the
//! others over the wallpaper. A swipe up brings the page, and a pull down from its beginning takes
//! it away. It shares the search with the launcher.

use std::time::{Duration, Instant};

use chili_gfx::TextureId;
use chili_ipc::{Request, Visibility};

use super::{Found, Launcher, found};
use crate::views::programs::{self, found_app};
use crate::{
    shell::Shell,
    ui::{
        flick::{Pace, glide},
        input::{Input, LEFT, inside},
        marks::Plate,
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS, alpha},
    },
};

/// The search, and the tabs under it where they do not fit beside it.
const FIELD: f32 = 64.0;
const TABS: f32 = 56.0;
const CARD: f32 = 72.0;
const CELL_HIGH: f32 = 132.0;
const EMOJI: f32 = 84.0;
const ROW: f32 = 64.0;
/// What was started has this long to show its window, and the picture of it stays at least so long.
const STARTS: Duration = Duration::from_secs(8);
const SHOWS: Duration = Duration::from_millis(700);
const DECIDES: f32 = 12.0;

#[derive(Clone)]
enum Hit {
    Field,
    Tab(&'static str),
    Item(Box<Found>),
    /// The list that scrolls.
    Page,
}

/// What the finger moves.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    Unknown,
    /// The whole page goes down with it.
    Away,
    Scroll(f32),
    Nothing,
}

struct Press {
    from: [f32; 2],
    since: Instant,
    hit: Option<Hit>,
    way: Way,
    pace: Pace,
}

#[derive(Default)]
pub(super) struct Pad {
    pub wallpaper: Option<TextureId>,
    /// The size of the screen, also under the keyboard.
    pub whole: [f32; 2],
    /// What the status takes at the left, at the top and at the right.
    pub insets: [f32; 3],
    fade: Option<Spring>,
    screen: String,
    high: f32,
    /// Where the page of the programs begins.
    top: f32,
    scroll: f32,
    thrown: f32,
    most: f32,
    focused: bool,
    hits: Vec<(Hit, [f32; 4])>,
    page: [f32; 4],
    press: Option<Press>,
    pressed_item: Option<String>,
    starting: Option<(Found, Instant)>,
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

fn app_of(item: &Found) -> Option<&str> {
    match &item.open {
        Some(super::Act::App(id)) => Some(id),
        _ => None,
    }
}

impl Pad {
    fn fade(&mut self) -> &mut Spring {
        self.fade.get_or_insert_with(|| Spring::new(0.0, 420.0, 40.0).precision(0.002))
    }

    pub fn reset(&mut self, screen: &str) {
        self.screen = screen.to_owned();
        self.scroll = 0.0;
        self.thrown = 0.0;
        self.focused = false;
        self.press = None;
    }

    /// It went away under the finger.
    pub fn let_go(&mut self) {
        self.press = None;
        self.pressed_item = None;
    }

    /// A program was started here and has not shown its window yet.
    pub fn starts(&mut self, shell: &Shell, screen: &str) -> bool {
        if shell.focused_screen() == screen
            && let Some(begun) = shell.panels.borrow_mut().begun.take()
        {
            self.starting = Some(begun);
        }
        if let Some((_, at)) = &self.starting
            && (at.elapsed() > STARTS || !shell.deserted(screen) && at.elapsed() > SHOWS)
        {
            self.starting = None;
        }
        self.starting.is_some()
    }

    /// `shown` tells that it is at its place, and `pulled` how far a hand has brought it.
    pub fn step(&mut self, shell: &Shell, shown: bool, pulled: Option<f32>, dt: f32) -> bool {
        let rooms = {
            let panels = shell.panels.borrow();
            if panels.open == "launcher" && panels.screen == self.screen {
                self.starting = None;
            }
            panels.open == "overview"
        };
        let fade = self.fade();
        fade.set(pulled.unwrap_or(if shown { 1.0 } else { 0.0 }));
        fade.hold(pulled.is_some());
        // The rooms are not seen through the programs for long.
        (fade.stiffness, fade.damping) = if rooms { (1100.0, 66.0) } else { (420.0, 40.0) };
        let mut busy = fade.step(dt);
        // A finger that rests on a program.
        if self.hold_at().is_some_and(|at| at <= Instant::now()) {
            self.call(shell);
        }
        // The list goes on after a throw, and comes back from beyond its ends.
        if self.press.is_none() {
            if self.thrown != 0.0 {
                self.scroll += glide(&mut self.thrown, dt);
            }
            let end = self.scroll.clamp(0.0, self.most);
            if self.scroll != end {
                self.thrown *= 0.6;
                self.scroll = end + (self.scroll - end) * (-14.0 * crate::ui::motion::frame(dt)).exp();
                if (self.scroll - end).abs() < 0.5 {
                    self.scroll = end;
                    self.thrown = 0.0;
                }
                busy = true;
            }
            busy |= self.thrown != 0.0;
        }
        busy
    }

    pub fn seen(&self) -> bool {
        self.fade.as_ref().is_some_and(|f| f.value > 0.002)
    }

    fn hold_at(&self) -> Option<Instant> {
        let press = self.press.as_ref()?;
        let app = matches!(&press.hit, Some(Hit::Item(item)) if app_of(item).is_some());
        (app && press.way == Way::Unknown).then(|| press.since + programs::HOLD)
    }

    pub fn deadline(&self) -> Option<Instant> {
        let started = self.starting.as_ref().map(|(_, at)| if at.elapsed() < SHOWS { *at + SHOWS } else { *at + STARTS });
        [self.hold_at(), started].into_iter().flatten().min()
    }

    /// The menu of the program under the finger.
    fn call(&mut self, shell: &Shell) {
        let Some(press) = self.press.as_mut() else { return };
        press.way = Way::Nothing;
        let Some(Hit::Item(item)) = &press.hit else { return };
        let Some(id) = app_of(item) else { return };
        shell.panels.borrow_mut().menu = Some((id.to_owned(), press.from));
        self.pressed_item = None;
    }

    fn hit(&self, p: [f32; 2]) -> Option<Hit> {
        self.hits.iter().rev().find(|(_, r)| inside(*r, p)).map(|(h, _)| h.clone())
    }
}

impl Launcher {
    fn searching(&self, shell: &Shell) -> bool {
        !self.field.text.trim().is_empty() || Self::tab(shell) != "all"
    }

    /// It leaves for the program, or shows what is on its way.
    fn pick(&mut self, shell: &Shell, item: &Found) {
        self.field.clear();
        programs::launch(shell, item);
    }

    pub(super) fn tablet_input(&mut self, shell: &Shell, input: Input) -> bool {
        let screen = self.pad.screen.clone();
        let high = self.pad.high.max(1.0);
        match input {
            Input::Move(p) => {
                self.at = Some(p);
                let (page, scroll) = (self.pad.page, self.pad.scroll);
                let Some(press) = self.pad.press.as_mut() else { return true };
                press.pace.go(p[1]);
                let far = [p[0] - press.from[0], p[1] - press.from[1]];
                if press.way == Way::Unknown && far[0].hypot(far[1]) >= DECIDES {
                    self.pad.pressed_item = None;
                    press.way = if far[0].abs() > far[1].abs() {
                        Way::Nothing
                    } else if far[1] > 0.0 && (scroll <= 0.5 || !inside(page, press.from)) {
                        Way::Away
                    } else {
                        Way::Scroll(scroll + far[1])
                    };
                }
                match press.way {
                    Way::Away => shell.panels.borrow_mut().push("launcher", &screen, 1.0 - far[1] / (high * 0.6)),
                    Way::Scroll(from) => {
                        let to = from - far[1];
                        let end = to.clamp(0.0, self.pad.most);
                        // Beyond its ends it follows the finger only a little.
                        self.pad.scroll = end + (to - end) * 0.35;
                    }
                    Way::Unknown | Way::Nothing => {}
                }
            }
            Input::Leave => self.at = None,
            Input::Press(LEFT) => {
                let p = self.at.unwrap_or_default();
                // A finger on a list that still goes only stops it.
                let stops = std::mem::take(&mut self.pad.thrown).abs() > 60.0;
                let hit = self.pad.hit(p).filter(|_| !stops);
                self.pad.pressed_item = match &hit {
                    Some(Hit::Item(item)) => Some(item.title.clone()),
                    _ => None,
                };
                self.pad.press = Some(Press { from: p, since: Instant::now(), hit, way: Way::Unknown, pace: Pace::new(p[1]) });
            }
            Input::Release(LEFT) => {
                let Some(press) = self.pad.press.take() else { return true };
                self.pad.pressed_item = None;
                let speed = press.pace.end();
                match press.way {
                    Way::Away => {
                        let mut panels = shell.panels.borrow_mut();
                        let part = panels.pulled("launcher", &screen).unwrap_or(1.0);
                        panels.release();
                        if speed > 400.0 || part < 0.6 && speed > -200.0 {
                            panels.close();
                        }
                    }
                    Way::Scroll(_) => self.pad.thrown = -speed,
                    Way::Nothing => {}
                    Way::Unknown => match press.hit {
                        Some(Hit::Field) => {
                            self.pad.focused = true;
                            shell.ask(Request::Keyboard { keyboard: Visibility::Show });
                        }
                        Some(Hit::Tab(name)) => {
                            shell.panels.borrow_mut().tab = name.into();
                            self.pad.scroll = 0.0;
                        }
                        Some(Hit::Item(item)) => self.pick(shell, &item),
                        Some(Hit::Page) | None => {}
                    },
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
        self.pad.thrown = 0.0;
    }

    pub(super) fn tablet_draw(&mut self, shell: &Shell, paint: &mut Paint, area: [f32; 2]) {
        let theme = &shell.theme;
        let [_, h] = area;
        self.pad.high = h;
        let fade = self.pad.fade.as_ref().map_or(0.0, |f| f.value).clamp(0.0, 1.0);
        // It is there before the finger has gone the whole way.
        let shown = (fade * 1.6).min(1.0);
        let full = [0.0, 0.0, self.pad.whole[0], self.pad.whole[1]];
        if let Some(wallpaper) = self.pad.wallpaper {
            // Right after a turn of the screen it is still cut for the other side.
            let (iw, ih) = paint.renderer.size(wallpaper);
            let wide = (iw as f32 / ih.max(1) as f32) / (full[2] / full[3].max(1.0));
            let part = [(1.0 / wide).min(1.0), wide.min(1.0)];
            let cut = [(1.0 - part[0]) / 2.0, (1.0 - part[1]) / 2.0, (1.0 + part[0]) / 2.0, (1.0 + part[1]) / 2.0];
            paint.image_part(wallpaper, full, cut, 0.0, shown);
            paint.rect(full, alpha(theme.surface, 0.86 * shown), 0.0);
        } else {
            paint.rect(full, alpha(theme.surface, 0.96 * shown), 0.0);
        }
        self.pad.hits.clear();
        if let Some((item, at)) = self.pad.starting.clone() {
            self.draw_start(shell, paint, area, &item, at, shown);
            return;
        }
        self.draw_page(shell, paint, area, shown, (1.0 - fade) * h * 0.3);
    }

    /// The program that is on its way, as the first picture of it.
    fn draw_start(&self, shell: &Shell, paint: &mut Paint, [w, h]: [f32; 2], item: &Found, at: Instant, fade: f32) {
        let theme = &shell.theme;
        paint.rect([0.0, 0.0, w, h], alpha(theme.surface, 0.8 * fade), 0.0);
        let grow = 1.0 - (-at.elapsed().as_secs_f32() * 9.0).exp();
        let side = (120.0 + 24.0 * grow).round();
        let rect = [((w - side) / 2.0).round(), ((h - side) / 2.0).round(), side, side];
        Plate { opacity: fade, corner: Some(32.0), ..Plate::default() }.draw(paint, theme, shell.look.drift, rect);
        // As large as in the list, so that it is there at once.
        let icon = [((w - 64.0) / 2.0).round(), ((h - 64.0) / 2.0).round(), 64.0, 64.0];
        Self::emblem(shell, paint, icon, item, alpha(theme.text, fade));
        paint.centered(&item.title, Font::mono(LETTERS), [0.0, rect[1] + side + 20.0, w, 24.0], alpha(theme.text_dim, fade));
    }

    fn draw_page(&mut self, shell: &Shell, paint: &mut Paint, area: [f32; 2], fade: f32, rise: f32) {
        let theme = &shell.theme;
        let [w, h] = area;
        let portrait = h > w;
        let margin = if portrait { 32.0 } else { 64.0 };
        let mut hits = Vec::new();
        let [aside, top, beyond] = self.pad.insets;
        let left = aside + margin;
        let wide = w - aside - beyond - 2.0 * margin;
        let text = alpha(theme.text, fade);
        // The search and the tabs, in one row if there is room.
        let font = Font::mono(LETTERS);
        let tabs: Vec<(&'static str, String, f32)> = tabs(shell)
            .into_iter()
            .map(|(name, title)| {
                let title = title.to_uppercase();
                let wide = paint.measure(&title, font)[0] + 36.0;
                (name, title, wide)
            })
            .collect();
        let tabs_w = tabs.iter().map(|t| t.2 + 4.0).sum::<f32>() + 8.0;
        let beside = wide - tabs_w > 360.0;
        let gap = if portrait { 24.0 } else { 12.0 };
        let mut y = top + gap + rise;
        let tall = if beside { FIELD } else { FIELD + TABS };
        Plate { opacity: fade, ..Plate::default() }.draw(paint, theme, shell.look.drift, [left, y, wide, tall]);
        let tab = Self::tab(shell);
        let field = [left, y, if beside { wide - tabs_w } else { wide }, FIELD];
        if fade > 0.6 {
            self.field.draw(paint, theme, [left + 16.0, y, field[2] - 32.0, FIELD], 2.0, "Search", self.pad.focused);
        }
        hits.push((Hit::Field, field));
        let (mut tx, ty, high) = if beside { (left + wide - tabs_w, y, FIELD) } else { (left + 8.0, y + FIELD, TABS) };
        let line = if beside { [tx - 6.0, y + 12.0, 1.0, FIELD - 24.0] } else { [left + 2.0, ty, wide - 4.0, 1.0] };
        paint.rect(line, alpha(theme.edge(), fade), 0.0);
        for (name, title, tw) in tabs {
            let rect = [tx, ty, tw, high];
            if name == tab {
                let lit = [rect[0], ty + (high - 40.0) / 2.0, tw, 40.0];
                crate::ui::marks::charge_with(paint, theme, alpha(theme.pick_color(), fade), shell.look.drift, lit, RADIUS);
            }
            let ink = if name == tab { theme.text } else { theme.dull() };
            paint.centered(&title, font, rect, alpha(ink, fade));
            hits.push((Hit::Tab(name), rect));
            tx += tw + 4.0;
        }
        y += tall + 16.0;
        self.pad.top = y - rise;
        let searching = self.searching(shell);
        let pressed = self.pad.pressed_item.clone();
        // The page: the projects and all apps, or what was found. The last row can be pulled up
        // over the end of the page.
        let page = [left, y, wide, (h - y + rise).max(80.0)];
        self.pad.page = page;
        hits.push((Hit::Page, page));
        let columns = (wide / 160.0).floor().max(3.0) as usize;
        let cell_w = wide / columns as f32;
        let scroll = self.pad.scroll;
        let tail = 24.0;
        let mut content = 0.0;
        let mut item_hits = Vec::new();
        let runs: Vec<String> = {
            let apps = shell.apps.borrow();
            shell.hypr.clients.iter().filter_map(|c| apps.owner(&c.class)).map(|e| e.id.clone()).collect()
        };
        paint.with_clip(page, |paint| {
            if !searching {
                // Those that come first.
                let first: Vec<Found> = programs::docked(shell).iter().filter_map(|id| found_app(shell, id)).collect();
                let mut over = 0.0;
                for (i, item) in first.iter().enumerate() {
                    let cell = [left + (i % columns) as f32 * cell_w, page[1] + (i / columns) as f32 * CELL_HIGH - scroll, cell_w, CELL_HIGH];
                    let on = app_of(item).is_some_and(|id| runs.iter().any(|r| r == id));
                    self.draw_app(shell, paint, cell, item, pressed.as_deref() == Some(&item.title), on, fade);
                    item_hits.push((Hit::Item(Box::new(item.clone())), cell));
                }
                if !first.is_empty() {
                    over = first.len().div_ceil(columns) as f32 * CELL_HIGH + 8.0;
                    paint.rect([left, page[1] + over - scroll, wide, 1.0], alpha(theme.edge(), fade), 0.0);
                    over += 16.0;
                }
                let across = if portrait { 2 } else { 3 };
                let projects: Vec<Found> = found::projects(shell, "").into_iter().take(if portrait { 4 } else { 3 }).collect();
                let card_w = ((wide - (across - 1) as f32 * 16.0) / across as f32 / 2.0).floor() * 2.0;
                for (i, item) in projects.iter().enumerate() {
                    let rect = [
                        left + (i % across) as f32 * (card_w + 16.0),
                        page[1] + over + (i / across) as f32 * (CARD + 16.0) - scroll,
                        card_w,
                        CARD,
                    ];
                    let down = pressed.as_deref() == Some(&item.title);
                    Plate { bright: down, opacity: fade, raised: false, ..Plate::default() }.draw(paint, theme, shell.look.drift, rect);
                    let sunk = if down { 2.0 } else { 0.0 };
                    let icon = [rect[0] + 14.0 + sunk, rect[1] + 14.0 + sunk, 44.0, 44.0];
                    paint.rect(icon, text, RADIUS);
                    paint.centered(&item.icon, Font::icons(24.0), icon, alpha(theme.surface, fade));
                    let line = paint.measure("A", Font::mono(LETTERS))[1];
                    let top = rect[1] + (CARD - 2.0 * line) / 2.0;
                    let room = rect[2] - 86.0;
                    let (title, detail) = (paint.elided(&item.title, Font::mono(LETTERS), room), paint.elided(&item.detail, Font::mono(LETTERS), room));
                    paint.label(&title, Font::mono(LETTERS), rect[0] + 72.0 + sunk, top, text);
                    paint.label(&detail, Font::mono(LETTERS), rect[0] + 72.0 + sunk, top + line, alpha(theme.text_dim, fade));
                    item_hits.push((Hit::Item(Box::new(item.clone())), rect));
                }
                let over = over + projects.len().div_ceil(across) as f32 * (CARD + 16.0);
                let apps = found::apps(shell, "", usize::MAX);
                for (i, item) in apps.iter().enumerate() {
                    let cell = [left + (i % columns) as f32 * cell_w, page[1] + over + (i / columns) as f32 * CELL_HIGH - scroll, cell_w, CELL_HIGH];
                    if cell[1] + cell[3] >= page[1] && cell[1] <= page[1] + page[3] {
                        let on = app_of(item).is_some_and(|id| runs.iter().any(|r| r == id));
                        self.draw_app(shell, paint, cell, item, pressed.as_deref() == Some(&item.title), on, fade);
                        item_hits.push((Hit::Item(Box::new(item.clone())), cell));
                    }
                }
                content = over + apps.len().div_ceil(columns) as f32 * CELL_HIGH + tail;
            } else if tab == "emoji" {
                let per = ((page[2] / EMOJI).floor() as usize).max(1);
                let size = page[2] / per as f32;
                for (i, item) in self.list.iter().enumerate() {
                    let cell = [page[0] + (i % per) as f32 * size, page[1] + (i / per) as f32 * EMOJI - scroll, size, EMOJI];
                    if cell[1] + cell[3] >= page[1] && cell[1] <= page[1] + page[3] {
                        paint.centered(&item.title, Font::mono(EMOJI * 0.55), cell, text);
                        item_hits.push((Hit::Item(Box::new(item.clone())), cell));
                    }
                }
                content = self.list.len().div_ceil(per) as f32 * EMOJI + tail;
            } else if self.list.is_empty() {
                paint.label("Nothing found", Font::mono(LETTERS), page[0] + 18.0, page[1] + 16.0, alpha(theme.text_dim, fade));
            } else {
                for (i, item) in self.list.iter().enumerate() {
                    let row = [page[0], page[1] + i as f32 * ROW - scroll, page[2], ROW];
                    if row[1] + ROW < page[1] || row[1] > page[1] + page[3] {
                        continue;
                    }
                    if pressed.as_deref() == Some(&item.title) {
                        paint.rect(row, theme.hover(), RADIUS);
                    }
                    Self::emblem(shell, paint, [row[0] + 14.0, row[1] + 14.0, 36.0, 36.0], item, text);
                    let line = paint.measure("A", Font::mono(LETTERS))[1];
                    let two = !item.detail.is_empty();
                    let top = row[1] + (ROW - if two { 2.0 * line } else { line }) / 2.0;
                    let title = paint.elided(&item.title, Font::mono(LETTERS), row[2] - 76.0);
                    paint.label(&title, Font::mono(LETTERS), row[0] + 64.0, top, text);
                    if two {
                        let detail = paint.elided(&item.detail, Font::mono(LETTERS), row[2] - 76.0);
                        paint.label(&detail, Font::mono(LETTERS), row[0] + 64.0, top + line, alpha(theme.dull(), fade));
                    }
                    item_hits.push((Hit::Item(Box::new(item.clone())), row));
                }
                content = self.list.len() as f32 * ROW + tail;
            }
        });
        self.pad.most = (content - (h - self.pad.top)).max(0.0);
        // Only what is in sight of the page can be touched.
        hits.extend(item_hits.into_iter().filter_map(|(hit, r)| {
            let top = r[1].max(page[1]);
            let bottom = (r[1] + r[3]).min(page[1] + page[3]);
            (bottom > top).then_some((hit, [r[0], top, r[2], bottom - top]))
        }));
        if fade > 0.9 {
            self.pad.hits.extend(hits);
        }
    }

    /// `on` tells that it has a window.
    #[allow(clippy::too_many_arguments)]
    fn draw_app(&self, shell: &Shell, paint: &mut Paint, cell: [f32; 4], item: &Found, down: bool, on: bool, fade: f32) {
        let theme = &shell.theme;
        if down {
            paint.rect([cell[0] + 4.0, cell[1] + 4.0, cell[2] - 8.0, cell[3] - 8.0], alpha(theme.low, fade), RADIUS);
        }
        let sunk = if down { 6.0 } else { 0.0 };
        let ink = alpha(theme.text, fade);
        Self::emblem(shell, paint, [cell[0] + ((cell[2] - 64.0) / 2.0).round(), cell[1] + 14.0 + sunk, 64.0, 64.0], item, ink);
        let title = paint.elided(&item.title, Font::mono(LETTERS), cell[2] - 12.0);
        paint.centered(&title, Font::mono(LETTERS), [cell[0] + 6.0, cell[1] + 92.0, cell[2] - 12.0, 24.0], ink);
        if on {
            paint.rect([cell[0] + ((cell[2] - 16.0) / 2.0).round(), cell[1] + 118.0, 16.0, 4.0], alpha(theme.accent, fade), 2.0);
        }
    }
}
