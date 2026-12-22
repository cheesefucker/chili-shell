//! The home of a tablet, as on a phone: the clock, the search, the programs used most and the dock
//! over the wallpaper. A finger pulls all the programs up over it. It shares the search with the
//! launcher, and lies on every empty workspace by itself.

use std::time::{Duration, Instant};

use chili_gfx::TextureId;
use chili_ipc::{Request, Visibility};

use super::{Found, Launcher, found};
use crate::views::taskbar::{self, found_app};
use crate::{
    shell::Shell,
    system::time,
    ui::{
        flick::{Pace, glide},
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
    /// All the programs over the home, from this part of the way.
    Drawer(f32),
    Shade,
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
    fade: Option<Spring>,
    /// 0 at home, 1 when all the programs are out.
    drawer: Option<Spring>,
    screen: String,
    high: f32,
    wide: f32,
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

    fn drawer(&mut self) -> &mut Spring {
        self.drawer.get_or_insert_with(|| Spring::new(0.0, 300.0, 33.0).precision(0.002))
    }

    fn out(&self) -> f32 {
        self.drawer.as_ref().map_or(0.0, |d| d.value)
    }

    pub fn reset(&mut self, screen: &str) {
        self.screen = screen.to_owned();
        self.scroll = 0.0;
        self.thrown = 0.0;
        self.focused = false;
        self.press = None;
        self.drawer().jump(0.0);
    }

    /// It went away under the finger.
    pub fn let_go(&mut self) {
        self.press = None;
        self.pressed_item = None;
    }

    /// Something was started and has not shown its window yet.
    pub fn starting(&self) -> bool {
        self.starting.as_ref().is_some_and(|(_, at)| at.elapsed() < SHOWS)
    }

    /// `open` tells that the hand is for it, `stays` that it is at its place.
    pub fn step(&mut self, shell: &Shell, open: bool, stays: bool, pulled: Option<f32>, dt: f32) -> bool {
        let screen = self.screen.clone();
        let (out, drawn) = {
            let mut panels = shell.panels.borrow_mut();
            if shell.focused_screen() == screen {
                panels.at_home = open;
            }
            (panels.drawer, panels.pulled("drawer", &screen))
        };
        let rooms = shell.panels.borrow().open == "overview";
        if stays && let Some(begun) = shell.panels.borrow_mut().begun.take() {
            self.starting = Some(begun);
        }
        if let Some((_, at)) = &self.starting
            && (at.elapsed() > STARTS || !shell.deserted(&screen) && at.elapsed() > SHOWS)
        {
            self.starting = None;
        }
        let fade = self.fade();
        fade.set(pulled.unwrap_or(if stays { 1.0 } else { 0.0 }));
        fade.hold(pulled.is_some());
        // The rooms are not seen through the home for long.
        (fade.stiffness, fade.damping) = if rooms { (1100.0, 66.0) } else { (420.0, 40.0) };
        let mut busy = fade.step(dt);
        let drawer = self.drawer();
        drawer.set(drawn.unwrap_or(if out { 1.0 } else { 0.0 }));
        drawer.hold(drawn.is_some());
        busy |= drawer.step(dt);
        if !out && drawn.is_none() && self.out() < 0.01 {
            self.scroll = 0.0;
            self.focused = false;
        }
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
        (app && press.way == Way::Unknown).then(|| press.since + taskbar::HOLD)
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
        taskbar::launch(shell, item);
    }

    pub(super) fn tablet_input(&mut self, shell: &Shell, input: Input) -> bool {
        let screen = self.pad.screen.clone();
        let high = self.pad.high.max(1.0);
        match input {
            Input::Move(p) => {
                self.at = Some(p);
                let out = shell.panels.borrow().drawer;
                let (page, scroll) = (self.pad.page, self.pad.scroll);
                let Some(press) = self.pad.press.as_mut() else { return true };
                press.pace.go(p[1]);
                let far = [p[0] - press.from[0], p[1] - press.from[1]];
                if press.way == Way::Unknown && far[0].hypot(far[1]) >= DECIDES {
                    self.pad.pressed_item = None;
                    press.way = if far[0].abs() > far[1].abs() {
                        Way::Nothing
                    } else if !out {
                        if far[1] < 0.0 { Way::Drawer(0.0) } else { Way::Shade }
                    } else if far[1] > 0.0 && (scroll <= 0.5 || !inside(page, press.from)) {
                        Way::Drawer(1.0)
                    } else {
                        Way::Scroll(scroll + far[1])
                    };
                }
                match press.way {
                    Way::Drawer(from) => shell.panels.borrow_mut().drag("drawer", &screen, from - far[1] / (high * 0.6)),
                    Way::Shade => {
                        let name = crate::panels::card_at(press.from[0], self.pad.wide);
                        let mut panels = shell.panels.borrow_mut();
                        let reach = panels.reach_of(name);
                        panels.drag(name, &screen, far[1].max(0.0) / reach);
                    }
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
                    Way::Drawer(from) => {
                        let mut panels = shell.panels.borrow_mut();
                        let part = panels.pulled("drawer", &screen).unwrap_or(from);
                        panels.release();
                        panels.drawer = if speed.abs() > 400.0 { speed < 0.0 } else { part > 0.5 };
                        let closes = !panels.drawer && from > 0.5;
                        drop(panels);
                        if closes {
                            self.leave_drawer(shell);
                        }
                    }
                    Way::Shade => {
                        let name = crate::panels::card_at(press.from[0], self.pad.wide);
                        let mut panels = shell.panels.borrow_mut();
                        let part = panels.pulled(name, &screen).unwrap_or(0.0);
                        panels.release();
                        if speed > 500.0 || part > 0.2 && speed > -200.0 {
                            panels.show(name, &screen, true);
                        }
                    }
                    Way::Scroll(_) => self.pad.thrown = -speed,
                    Way::Nothing => {}
                    Way::Unknown => match press.hit {
                        Some(Hit::Field) => {
                            self.pad.focused = true;
                            shell.panels.borrow_mut().drawer = true;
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
                if shell.panels.borrow().drawer {
                    self.pad.scroll = (self.pad.scroll + step).clamp(0.0, self.pad.most);
                } else if step > 0.0 {
                    shell.panels.borrow_mut().drawer = true;
                }
            }
            _ => return false,
        }
        true
    }

    /// Back at home the search is over.
    fn leave_drawer(&mut self, shell: &Shell) {
        self.field.clear();
        shell.panels.borrow_mut().tab = "all".into();
        if self.pad.focused && shell.state.keyboard_visible {
            shell.ask(Request::Keyboard { keyboard: Visibility::Hide });
        }
        self.pad.focused = false;
    }

    /// Typing goes to the search.
    pub(super) fn tablet_typed(&mut self, shell: &Shell) {
        shell.panels.borrow_mut().drawer = true;
        self.pad.focused = true;
        self.pad.scroll = 0.0;
        self.pad.thrown = 0.0;
    }

    pub(super) fn tablet_draw(&mut self, shell: &Shell, paint: &mut Paint, area: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = area;
        self.pad.high = h;
        self.pad.wide = w;
        let fade = self.pad.fade.as_ref().map_or(0.0, |f| f.value).clamp(0.0, 1.0);
        let out = self.pad.out().clamp(0.0, 1.0);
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
            paint.rect(full, alpha(theme.surface, (0.42 + 0.46 * out) * shown), 0.0);
        } else {
            paint.rect(full, alpha(theme.surface, 0.96 * shown), 0.0);
        }
        self.pad.hits.clear();
        if let Some((item, at)) = self.pad.starting.clone() {
            self.draw_start(shell, paint, area, &item, at, shown);
            return;
        }
        let rise = (1.0 - fade) * 60.0;
        if out < 0.98 {
            self.draw_home(shell, paint, area, shown * (1.0 - out * 1.8).max(0.0), rise - out * h * 0.25);
        }
        if out > 0.02 {
            self.draw_drawer(shell, paint, area, shown * (out * 1.6 - 0.2).clamp(0.0, 1.0), rise + (1.0 - out) * h * 0.35);
        }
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

    fn draw_home(&mut self, shell: &Shell, paint: &mut Paint, area: [f32; 2], fade: f32, rise: f32) {
        let theme = &shell.theme;
        let [w, h] = area;
        let portrait = h > w;
        let live = fade > 0.9;
        let mut hits = Vec::new();
        let ink = alpha(theme.text, fade);
        let pressed = self.pad.pressed_item.clone();
        // The clock.
        let now = time::now();
        let clock = format!("{}:{}", now.hours(), now.minutes());
        let big = Font::mono(if portrait { 132.0 } else { 116.0 });
        let top = STATUS_HEIGHT + rise + h * if portrait { 0.09 } else { 0.06 };
        let size = paint.measure(&clock, big);
        paint.label(&clock, big, ((w - size[0]) / 2.0).round(), top, ink);
        let date = format!("{}, {} {}", now.weekday_name(), now.day, now.month_name());
        paint.centered(&date, Font::mono(20.0), [0.0, top + size[1] + 2.0, w, 28.0], ink);
        let mut y = top + size[1] + 30.0 + if portrait { 56.0 } else { 34.0 };
        // The search.
        let field = [((w - (w * 0.6).min(620.0)) / 2.0).round(), y, (w * 0.6).min(620.0).round(), 60.0];
        Plate { opacity: fade, corner: Some(30.0), ..Plate::default() }.draw(paint, theme, shell.look.drift, field);
        paint.centered("search", Font::icons(20.0), [field[0] + 12.0, y, 44.0, 60.0], alpha(theme.text_dim, fade));
        let line = paint.measure("A", Font::mono(18.0))[1];
        paint.label("Search", Font::mono(18.0), field[0] + 60.0, y + (60.0 - line) / 2.0, alpha(theme.text_dim, fade));
        hits.push((Hit::Field, field));
        y += 60.0 + if portrait { 56.0 } else { 34.0 };
        // The programs used most, those of the bar aside.
        let dock = taskbar::docked(shell);
        let columns = if portrait { 5 } else { 8 };
        let cell_w = ((w - 2.0 * if portrait { 48.0 } else { 140.0 }) / columns as f32).min(190.0);
        let left = (w - cell_w * columns as f32) / 2.0;
        let rows = (((h - 16.0 - y) / CELL_HIGH).floor().max(0.0) as usize).min(if portrait { 4 } else { 3 });
        let usual: Vec<String> = {
            let apps = shell.apps.borrow();
            let mut all: Vec<String> = apps.usual().into_iter().map(|e| e.id.clone()).filter(|id| !dock.contains(id)).collect();
            all.truncate(rows * columns);
            all
        };
        for (i, item) in usual.iter().filter_map(|id| found_app(shell, id)).enumerate() {
            let cell = [left + (i % columns) as f32 * cell_w, y + (i / columns) as f32 * CELL_HIGH, cell_w, CELL_HIGH];
            self.draw_app(shell, paint, cell, &item, pressed.as_deref() == Some(&item.title), fade);
            hits.push((Hit::Item(Box::new(item)), cell));
        }
        if live {
            self.pad.hits.extend(hits);
        }
    }

    fn draw_drawer(&mut self, shell: &Shell, paint: &mut Paint, area: [f32; 2], fade: f32, rise: f32) {
        let theme = &shell.theme;
        let [w, h] = area;
        let portrait = h > w;
        let margin = if portrait { 32.0 } else { 64.0 };
        let mut hits = Vec::new();
        let left = margin;
        let wide = w - 2.0 * margin;
        let mut y = STATUS_HEIGHT + 24.0 + rise;
        let text = alpha(theme.text, fade);
        // The search and the tabs.
        let head = [left, y, wide, HEAD];
        Plate { opacity: fade, ..Plate::default() }.draw(paint, theme, shell.look.drift, head);
        let tab = Self::tab(shell);
        if fade > 0.6 {
            self.field.draw(paint, theme, [left + 16.0, y + 2.0, wide - 32.0, 66.0], 2.0, "Search", self.pad.focused);
        }
        hits.push((Hit::Field, [left, y, wide, 68.0]));
        paint.rect([left + 2.0, y + 68.0, wide - 4.0, 1.0], alpha(theme.edge(), fade), 0.0);
        let mut tx = left + 8.0;
        for (name, title) in tabs(shell) {
            let font = Font::mono(LETTERS);
            let tw = paint.measure(&title.to_uppercase(), font)[0] + 36.0;
            let rect = [tx, y + 70.0, tw, 48.0];
            if name == tab {
                crate::ui::marks::charge_with(
                    paint,
                    theme,
                    alpha(theme.pick_color(), fade),
                    shell.look.drift,
                    [rect[0], rect[1] + 6.0, rect[2], rect[3] - 12.0],
                    RADIUS,
                );
            }
            let ink = if name == tab { theme.text } else { theme.dull() };
            paint.centered(&title.to_uppercase(), font, rect, alpha(ink, fade));
            hits.push((Hit::Tab(name), rect));
            tx += tw + 4.0;
        }
        y += HEAD + 16.0;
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
        paint.with_clip(page, |paint| {
            if !searching {
                let across = if portrait { 2 } else { 3 };
                let projects: Vec<Found> = found::projects(shell, "").into_iter().take(if portrait { 4 } else { 3 }).collect();
                let card_w = ((wide - (across - 1) as f32 * 16.0) / across as f32 / 2.0).floor() * 2.0;
                for (i, item) in projects.iter().enumerate() {
                    let rect = [
                        left + (i % across) as f32 * (card_w + 16.0),
                        page[1] + (i / across) as f32 * (CARD + 16.0) - scroll,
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
                let over = projects.len().div_ceil(across) as f32 * (CARD + 16.0);
                let apps = found::apps(shell, "", usize::MAX);
                for (i, item) in apps.iter().enumerate() {
                    let cell = [left + (i % columns) as f32 * cell_w, page[1] + over + (i / columns) as f32 * CELL_HIGH - scroll, cell_w, CELL_HIGH];
                    if cell[1] + cell[3] >= page[1] && cell[1] <= page[1] + page[3] {
                        self.draw_app(shell, paint, cell, item, pressed.as_deref() == Some(&item.title), fade);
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
        self.pad.most = (content - (h - (STATUS_HEIGHT + 24.0 + HEAD + 16.0))).max(0.0);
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

    fn draw_app(&self, shell: &Shell, paint: &mut Paint, cell: [f32; 4], item: &Found, down: bool, fade: f32) {
        let theme = &shell.theme;
        if down {
            paint.rect([cell[0] + 4.0, cell[1] + 4.0, cell[2] - 8.0, cell[3] - 8.0], alpha(theme.low, fade), RADIUS);
        }
        let sunk = if down { 6.0 } else { 0.0 };
        let ink = alpha(theme.text, fade);
        Self::emblem(shell, paint, [cell[0] + ((cell[2] - 64.0) / 2.0).round(), cell[1] + 14.0 + sunk, 64.0, 64.0], item, ink);
        let title = paint.elided(&item.title, Font::mono(LETTERS), cell[2] - 12.0);
        paint.centered(&title, Font::mono(LETTERS), [cell[0] + 6.0, cell[1] + 92.0, cell[2] - 12.0, 24.0], ink);
    }
}
