//! The edges of a tablet. The line of the status at the top has three parts: the left one pulls
//! the notifications, the middle one the dashboard, the right one the controls. A swipe
//! up from the bottom brings all the programs, or the open ones if the finger rests. The sides go
//! back, and the lower corners bring the keyboard and put it away. There is nothing to see at the bottom, and on an empty workspace the swipes up and down
//! begin anywhere.

use std::time::{Duration, Instant};

use chili_ipc::{Request, Visibility};

use super::programs::AppMenu;
use crate::{
    panels::{CARDS, card_at},
    shell::Shell,
    system::{hyprland, time},
    ui::{
        flick::Pace,
        input::{Input, LEFT, inside},
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{LETTERS, STATUS_HEIGHT, alpha},
    },
    views::levels,
};

/// How wide the sides are where a finger goes back.
const EDGE: f32 = 12.0;
/// How tall the bottom is where a finger begins its way up.
pub const GRIP: f32 = 14.0;
/// A finger that went less than this was a tap.
const SLIP: f32 = 12.0;
const BACK: f32 = 90.0;
/// The part of the bottom at each end that belongs to the keyboard.
const CORNER: f32 = 0.15;
/// The finger has to rest so long to see the open programs.
const REST: Duration = Duration::from_millis(280);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Top(&'static str),
    Bottom,
    /// An end of the bottom, where the thumbs are.
    Corner,
    Left,
    Right,
    /// An empty workspace: the way of the finger tells which edge it means.
    Free,
}

struct Swipe {
    side: Side,
    start: [f32; 2],
    at: [f32; 2],
    /// The finger has gone too far for a tap.
    gone: bool,
    pace: Pace,
    /// Where the finger was slow for the last time, and since when.
    rest: (f32, Instant),
}

impl Swipe {
    /// How far it went from its edge.
    fn pulled(&self) -> f32 {
        self.along([self.at[0] - self.start[0], self.at[1] - self.start[1]])
    }

    fn along(&self, v: [f32; 2]) -> f32 {
        match self.side {
            Side::Top(_) => v[1],
            Side::Free => 0.0,
            Side::Bottom | Side::Corner => -v[1],
            Side::Left => v[0],
            Side::Right => -v[0],
        }
    }
}

pub struct Tablet {
    swipe: Option<Swipe>,
    size: [f32; 2],
    pointer: Option<[f32; 2]>,
    menu: AppMenu,
    /// The status line is see-through over the wallpaper, the programs and the overview.
    ground: Spring,
    /// The arrow at a side: how far it is out, where, and on which side.
    arrow: (Spring, f32, Side),
    /// The parts of the status line light up under a finger.
    lit: [Spring; 3],
    /// The key of the keyboard in the status line.
    key: [f32; 4],
}

/// Shows the keyboard or puts it away. A card goes first, for the keys belong to the program.
fn keys(shell: &Shell) {
    if shell.state.keyboard_visible {
        shell.ask(Request::Keyboard { keyboard: Visibility::Hide });
        return;
    }
    let mut panels = shell.panels.borrow_mut();
    if matches!(panels.open.as_str(), "shade" | "notes" | "board" | "overview") {
        shell.keyboard_before.set(!shell.keyboard_before.get());
        panels.clear();
    } else {
        shell.ask(Request::Keyboard { keyboard: Visibility::Show });
    }
}

/// One step back: what is open, then the keyboard, then the program itself.
pub fn back(shell: &Shell) {
    let mut panels = shell.panels.borrow_mut();
    if panels.shade_page.is_some() && panels.open == "shade" {
        panels.shade_page = None;
        panels.changed = true;
    } else if !panels.open.is_empty() || !panels.parts.is_empty() {
        panels.close();
    } else if shell.state.keyboard_visible {
        shell.ask(Request::Keyboard { keyboard: Visibility::Hide });
    } else if !shell.deserted(&shell.focused_screen()) {
        hyprland::run(hyprland::Do::Back);
    }
}

impl Tablet {
    pub fn new() -> Self {
        let light = Spring::new(0.0, 500.0, 40.0).precision(0.01);
        Self {
            swipe: None,
            size: [0.0; 2],
            pointer: None,
            menu: AppMenu::new(),
            ground: Spring::new(1.0, 260.0, 32.0).precision(0.004),
            arrow: (Spring::new(0.0, 420.0, 36.0).precision(0.004), 0.0, Side::Left),
            lit: [light; 3],
            key: [0.0; 4],
        }
    }

    /// The side whose edge is at this point.
    fn side_at(&self, p: [f32; 2], free: bool, corners: bool) -> Option<Side> {
        let [w, h] = self.size;
        if p[1] < STATUS_HEIGHT {
            Some(Side::Top(card_at(p[0], w)))
        } else if p[1] > h - GRIP {
            let corner = p[0] < w * CORNER || p[0] > w * (1.0 - CORNER);
            Some(if corners && corner { Side::Corner } else { Side::Bottom })
        } else if p[0] < EDGE {
            Some(Side::Left)
        } else if p[0] > w - EDGE {
            Some(Side::Right)
        } else if free {
            Some(Side::Free)
        } else {
            None
        }
    }

    /// An empty workspace with nothing open over it.
    fn free(shell: &Shell, screen: &str) -> bool {
        shell.panels.borrow().open.is_empty() && shell.deserted(screen)
    }

    /// The corners are for the keyboard where there is something to type into. Elsewhere the whole
    /// bottom closes what is open.
    fn corners(shell: &Shell) -> bool {
        shell.state.keyboard_visible || matches!(shell.panels.borrow().open.as_str(), "" | "launcher")
    }

    /// The way up brings the programs. What lies over a program, or they themselves, goes first.
    fn up(shell: &Shell, screen: &str) {
        let mut panels = shell.panels.borrow_mut();
        if matches!(panels.open.as_str(), "" | "overview") {
            panels.show("launcher", screen, true);
        } else {
            panels.close();
        }
    }

    /// The part of the way a panel has gone with the finger.
    fn follow(&self, shell: &Shell, screen: &str) {
        let Some(swipe) = self.swipe.as_ref().filter(|s| s.gone) else { return };
        let far = swipe.pulled();
        let high = self.size[1];
        let mut panels = shell.panels.borrow_mut();
        match swipe.side {
            Side::Top(name) => {
                if !panels.open.is_empty() && !matches!(panels.open.as_str(), "launcher" | "overview") {
                    return;
                }
                // The lower edge of the card is under the finger.
                let reach = panels.reach_of(name);
                panels.drag(name, screen, (swipe.at[1] - STATUS_HEIGHT).max(0.0) / reach);
            }
            Side::Bottom if panels.open.is_empty() => panels.drag("launcher", screen, far / (high * 0.45)),
            Side::Corner if !shell.state.keyboard_visible => {
                let part = (far / crate::keyboard::height(shell, self.size)).clamp(0.0, 1.0);
                *shell.keyboard_pulled.borrow_mut() = Some((screen.to_owned(), part));
            }
            _ => {}
        }
    }

    fn done(&mut self, shell: &Shell, screen: &str) {
        let Some(swipe) = self.swipe.take() else { return };
        let speed = swipe.along([0.0, swipe.pace.end()]);
        let far = swipe.pulled();
        shell.panels.borrow_mut().release();
        shell.keyboard_pulled.take();
        if !swipe.gone {
            if inside(self.key, swipe.start) {
                keys(shell);
            } else if let Side::Top(name) = swipe.side {
                shell.panels.borrow_mut().toggle(name, screen, true);
            }
            return;
        }
        let enough = |least: f32| far > least && speed > -200.0 || far > 24.0 && speed > 500.0;
        match swipe.side {
            Side::Top(name) if enough(110.0) => {
                let mut panels = shell.panels.borrow_mut();
                if panels.open != name {
                    panels.show(name, screen, true);
                }
            }
            Side::Bottom if enough(100.0) => Self::up(shell, screen),
            Side::Corner if enough(100.0) => keys(shell),
            Side::Left | Side::Right if far > BACK => back(shell),
            _ => {}
        }
    }

    /// Takes what starts on an edge, or anywhere on an empty workspace but over the `others`;
    /// returns whether it was taken.
    pub fn input(&mut self, shell: &Shell, screen: &str, input: Input, others: &[[i32; 4]]) -> bool {
        if !shell.tablet() {
            if self.swipe.take().is_some() {
                shell.panels.borrow_mut().release();
                shell.keyboard_pulled.take();
            }
            return false;
        }
        if let Input::Move(p) = input {
            self.pointer = Some(p);
        }
        // The menu of a program has everything while it is open, up to the finger that called it.
        if self.menu.open() && self.swipe.is_none() {
            match (input, self.pointer) {
                (Input::Press(LEFT), Some(p)) => self.menu.press(p),
                (Input::Release(LEFT), Some(p)) => self.menu.release(shell, screen, p),
                _ => {}
            }
            return true;
        }
        match input {
            Input::Move(p) => {
                let Some(swipe) = self.swipe.as_mut() else { return false };
                swipe.at = p;
                swipe.pace.go(p[1]);
                let pulled = swipe.pulled();
                if (pulled - swipe.rest.0).abs() > 10.0 {
                    swipe.rest = (pulled, Instant::now());
                }
                if !swipe.gone && (p[0] - swipe.start[0]).hypot(p[1] - swipe.start[1]) >= SLIP {
                    swipe.gone = true;
                    if swipe.side == Side::Free {
                        let far = [p[0] - swipe.start[0], p[1] - swipe.start[1]];
                        if far[0].abs() > far[1].abs() {
                            self.swipe = None;
                            return true;
                        }
                        swipe.side = if far[1] < 0.0 { Side::Bottom } else { Side::Top(card_at(swipe.start[0], self.size[0])) };
                    }
                }
                self.follow(shell, screen);
                true
            }
            Input::Press(LEFT) => {
                let Some(p) = self.pointer else { return false };
                let over = others.iter().any(|r| inside(r.map(|v| v as f32), p));
                let Some(side) = self.side_at(p, !over && Self::free(shell, screen), Self::corners(shell)) else { return false };
                let now = Instant::now();
                self.swipe = Some(Swipe { side, start: p, at: p, gone: false, pace: Pace::new(p[1]), rest: (0.0, now) });
                true
            }
            Input::Release(LEFT) => {
                if self.swipe.is_none() {
                    return false;
                }
                self.done(shell, screen);
                true
            }
            Input::Leave => {
                self.pointer = None;
                false
            }
            _ => self.swipe.is_some(),
        }
    }

    /// The finger that pulls the bar up has stopped: when the open programs come.
    fn recents_at(&self) -> Option<Instant> {
        let swipe = self.swipe.as_ref()?;
        (swipe.side == Side::Bottom && swipe.gone && swipe.pulled() > 60.0).then(|| swipe.rest.1 + REST)
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.recents_at()
    }

    /// `bare` tells that there is no program under the status line.
    pub fn update(&mut self, shell: &Shell, screen: &str, size: [f32; 2], bare: bool, dt: f32) -> bool {
        self.size = size;
        if !shell.tablet() {
            return false;
        }
        let now = Instant::now();
        if self.recents_at().is_some_and(|t| now >= t) {
            self.swipe = None;
            let mut panels = shell.panels.borrow_mut();
            panels.release();
            panels.show("overview", screen, true);
        }
        self.ground.set(if bare { 0.0 } else { 1.0 });
        let mut busy = self.ground.step(dt);
        let side = self.swipe.as_ref().filter(|s| matches!(s.side, Side::Left | Side::Right));
        if let Some(swipe) = side {
            self.arrow.1 = swipe.at[1];
            self.arrow.2 = swipe.side;
        }
        self.arrow.0.set(side.map_or(0.0, |s| (s.pulled() / BACK).clamp(0.0, 1.0)));
        busy |= self.arrow.0.step(dt);
        for (i, name) in CARDS.into_iter().enumerate() {
            let on = self.swipe.as_ref().is_some_and(|s| s.side == Side::Top(name) && (s.gone || !inside(self.key, s.start))) || shell.panels.borrow().open == name;
            self.lit[i].set(if on { 1.0 } else { 0.0 });
            busy |= self.lit[i].step(dt);
        }
        busy | self.menu.update(shell, screen, dt)
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint) {
        if !shell.tablet() {
            return;
        }
        let theme = &shell.theme;
        let [w, h] = self.size;
        let ground = 0.45 + 0.55 * self.ground.value.clamp(0.0, 1.0);
        paint.rect([0.0, 0.0, w, STATUS_HEIGHT], alpha(theme.surface, ground), 0.0);
        let middle = |paint: &mut Paint, text: &str, font: Font, x: f32, color| {
            let s = paint.measure(text, font);
            paint.label(text, font, x, (STATUS_HEIGHT - s[1]) / 2.0, color);
            s[0]
        };
        let now = time::now();
        let clock = format!("{}:{}", now.hours(), now.minutes());
        let date = format!("{}, {} {}", &now.weekday_name()[..3], now.day, &now.month_name()[..3]);
        let (silent, count) = {
            let notes = shell.notes.borrow();
            (notes.silent, notes.list.len())
        };
        let clock_w = paint.measure(&clock, Font::mono(20.0))[0];
        let date_w = paint.measure(&date, Font::mono(LETTERS))[0];
        let badge = if count > 0 { paint.measure(&count.to_string(), Font::mono(LETTERS))[0] + 32.0 } else if silent { 24.0 } else { 0.0 };
        let left_w = clock_w + 14.0 + date_w + if badge > 0.0 { 14.0 + badge } else { 0.0 };
        let pill = |paint: &mut Paint, x: f32, wide: f32, lit: f32| {
            if lit > 0.01 {
                paint.rect([x - 12.0, 5.0, wide + 24.0, STATUS_HEIGHT - 10.0], alpha(theme.text, 0.16 * lit.min(1.0)), (STATUS_HEIGHT - 10.0) / 2.0);
            }
        };
        pill(paint, 22.0, left_w, self.lit[0].value);
        let mut x = 22.0;
        x += middle(paint, &clock, Font::mono(20.0), x, theme.text) + 14.0;
        x += middle(paint, &date, Font::mono(LETTERS), x, theme.text_dim) + 14.0;
        if silent || count > 0 {
            let icon = if silent { "notifications_off" } else { "notifications" };
            paint.centered(icon, Font::icons(20.0), [x, 0.0, 22.0, STATUS_HEIGHT], theme.accent);
            if count > 0 {
                middle(paint, &count.to_string(), Font::mono(LETTERS), x + 28.0, theme.accent);
            }
        }
        // The handle of the dashboard.
        let lit = self.lit[1].value.clamp(0.0, 1.0);
        let wide = 40.0 + 24.0 * lit;
        paint.rect([(w - wide) / 2.0, STATUS_HEIGHT / 2.0 - 2.0, wide, 4.0], alpha(theme.text, 0.4 + 0.6 * lit), 2.0);
        // From the right.
        let system = &shell.system;
        let mut icons: Vec<(String, [f32; 4])> = vec![(system.network_icon().to_owned(), theme.text)];
        if system.bluetooth.is_some() {
            icons.push((system.bluetooth_icon().to_owned(), theme.text));
        }
        if let Some(sink) = &shell.audio.sink {
            icons.push((levels::volume_icon(sink.volume, sink.muted).to_owned(), theme.text));
        }
        let mut words = String::new();
        let mut tone = theme.text;
        if let Some(battery) = &system.battery {
            tone = if system.battery_low() { theme.error } else { theme.text };
            icons.push((system.battery_icon(), tone));
            words = format!("{}%", battery.percent);
        }
        let words_w = if words.is_empty() { 0.0 } else { paint.measure(&words, Font::mono(LETTERS))[0] };
        let right_w = icons.len() as f32 * 34.0 - 12.0 + if words.is_empty() { 0.0 } else { 6.0 + words_w };
        let mut x = w - 22.0 - right_w;
        pill(paint, x, right_w, self.lit[2].value);
        // Apart from the others: it is a key, and they are one door to the controls.
        self.key = [x - 78.0, 0.0, 60.0, STATUS_HEIGHT];
        let on = shell.state.keyboard_visible || shell.keyboard_before.get();
        let held = self.swipe.as_ref().is_some_and(|s| !s.gone && inside(self.key, s.start));
        let plate = [self.key[0] + 6.0, 5.0, 48.0, STATUS_HEIGHT - 10.0];
        if on || held {
            paint.rect(plate, if on { theme.text } else { alpha(theme.text, 0.16) }, plate[3] / 2.0);
        }
        paint.centered("keyboard", Font::icons(20.0), plate, if on { theme.surface } else { theme.text });
        for (name, tone) in &icons {
            paint.centered(name, Font::icons(20.0), [x, 0.0, 22.0, STATUS_HEIGHT], *tone);
            x += 34.0;
        }
        if !words.is_empty() {
            middle(paint, &words, Font::mono(LETTERS), w - 22.0 - words_w, tone);
        }
        self.draw_arrow(shell, paint);
        self.menu.draw(shell, paint, [w, h]);
    }

    /// The way back, at a side.
    fn draw_arrow(&self, shell: &Shell, paint: &mut Paint) {
        let theme = &shell.theme;
        let far = self.arrow.0.value.clamp(0.0, 1.0);
        if far < 0.01 {
            return;
        }
        let left = self.arrow.2 == Side::Left;
        let out = 60.0 * far - 48.0;
        let rect = [if left { out } else { self.size[0] - out - 48.0 }, (self.arrow.1 - 24.0).round(), 48.0, 48.0];
        let ready = far > 0.98;
        paint.outline(rect, alpha(if ready { theme.text } else { theme.surface }, far), alpha(theme.text, far), 2.0, 24.0);
        let icon = if left { "chevron_left" } else { "chevron_right" };
        paint.centered(icon, Font::icons(20.0), rect, alpha(if ready { theme.surface } else { theme.text }, far));
    }

    /// Where it takes the pointer.
    pub fn input_region(&self, shell: &Shell, screen: &str) -> Vec<[i32; 4]> {
        if !shell.tablet() {
            return Vec::new();
        }
        let [w, h] = [self.size[0] as i32, self.size[1] as i32];
        if self.swipe.is_some() || self.menu.open() || Self::free(shell, screen) {
            return vec![[0, 0, w, h]];
        }
        let (edge, floor) = (EDGE as i32, GRIP as i32);
        vec![[0, 0, w, STATUS_HEIGHT as i32], [0, 0, edge, h], [w - edge, 0, edge, h], [0, h - floor, w, floor]]
    }
}
