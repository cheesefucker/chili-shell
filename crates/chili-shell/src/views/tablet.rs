//! The edges of a tablet. The status is a line at the top of a tall screen, and stands at a side of
//! a wide one, where the hands are and the height is dear. It has three parts: the first one pulls
//! the notifications, the middle one the dashboard, the last one the controls. A swipe up from the bottom brings the desks and their windows. The sides without
//! the status go back, and the lower corners bring the keyboard and put it away. There is nothing to see at the bottom, and on an empty workspace the swipes up and down
//! begin anywhere.

use std::time::{Duration, Instant};

use chili_ipc::{Request, Visibility};
use chili_services::config;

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
        theme::{Color, LETTERS, STATUS_HEIGHT, alpha},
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

/// The key of the keyboard keeps so far from the lower edge, which is for the swipes.
const FOOT: f32 = GRIP + 2.0;

/// Where the status is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rail {
    Top,
    Left,
    Right,
}

impl Rail {
    pub fn of(shell: &Shell, [w, h]: [f32; 2]) -> Self {
        match shell.config.tablet.side {
            _ if w <= h => Self::Top,
            config::Side::Left => Self::Left,
            config::Side::Right => Self::Right,
        }
    }

    /// What the status takes of the screen now: nothing without the tablet mode.
    pub fn taken(shell: &Shell, size: [f32; 2]) -> [f32; 3] {
        if shell.tablet() { Self::of(shell, size).insets() } else { [0.0; 3] }
    }

    /// What it takes at the left, at the top and at the right.
    pub fn insets(self) -> [f32; 3] {
        match self {
            Self::Top => [0.0, STATUS_HEIGHT, 0.0],
            Self::Left => [STATUS_HEIGHT, 0.0, 0.0],
            Self::Right => [0.0, 0.0, STATUS_HEIGHT],
        }
    }

    /// The way from it into the screen.
    pub fn inward(self) -> [f32; 2] {
        match self {
            Self::Top => [0.0, 1.0],
            Self::Left => [1.0, 0.0],
            Self::Right => [-1.0, 0.0],
        }
    }

    /// How far a point is from its inner edge.
    fn far(self, p: [f32; 2], wide: f32) -> f32 {
        match self {
            Self::Top => p[1] - STATUS_HEIGHT,
            Self::Left => p[0] - STATUS_HEIGHT,
            Self::Right => wide - STATUS_HEIGHT - p[0],
        }
    }

    /// The card that comes from here.
    fn card(self, p: [f32; 2], [w, h]: [f32; 2]) -> &'static str {
        if self == Self::Top { card_at(p[0], w) } else { card_at(p[1], h) }
    }
}

/// The desks or the menu of programs are whole when the finger has gone this far up.
const PULL: f32 = 180.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Status(&'static str),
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
    rail: Rail,
    /// To the side and down.
    pace: [Pace; 2],
    /// It brings the programs or closes something, and the desks only if the finger rests.
    rests: bool,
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
            Side::Status(_) => {
                let inward = self.rail.inward();
                v[0] * inward[0] + v[1] * inward[1]
            }
            Side::Free => 0.0,
            Side::Bottom | Side::Corner => -v[1],
            Side::Left => v[0],
            Side::Right => -v[0],
        }
    }
}

pub struct Tablet {
    /// Three fingers are on the screen, and pull no card.
    pub crowd: bool,
    swipe: Option<Swipe>,
    size: [f32; 2],
    rail: Rail,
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
pub fn keys(shell: &Shell) {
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
            crowd: false,
            swipe: None,
            size: [0.0; 2],
            rail: Rail::Top,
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
        let status = self.rail.far(p, w) < 0.0;
        if status && self.rail == Rail::Top {
            Some(Side::Status(self.rail.card(p, [w, h])))
        } else if p[1] > h - GRIP {
            let corner = p[0] < w * CORNER || p[0] > w * (1.0 - CORNER);
            Some(if corners && corner { Side::Corner } else { Side::Bottom })
        } else if status {
            Some(Side::Status(self.rail.card(p, [w, h])))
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

    /// A finger that rests at this point is on nothing.
    pub fn bare(&self, shell: &Shell, screen: &str, p: [f32; 2]) -> bool {
        self.side_at(p, Self::free(shell, screen), false) == Some(Side::Free)
    }

    /// The programs come with a swipe as well: where that is wanted, or no resting fingers are seen.
    fn swipes(shell: &Shell) -> bool {
        shell.config.tablet.swipe || !shell.config.pen.fingers || !chili_services::hand::touch()
    }

    /// The corners are for the keyboard where there is something to type into. Elsewhere the whole
    /// bottom closes what is open.
    fn corners(shell: &Shell) -> bool {
        shell.state.keyboard_visible || matches!(shell.panels.borrow().open.as_str(), "" | "launcher" | "ring")
    }

    /// The way up brings the desks, or the programs around the finger. What lies over a program, or
    /// they themselves, goes first.
    fn up(shell: &Shell, screen: &str, at: [f32; 2]) {
        let mut panels = shell.panels.borrow_mut();
        if !Self::swipes(shell) {
            if panels.open.is_empty() {
                panels.show("overview", screen, true);
            } else {
                panels.close();
            }
        } else if matches!(panels.open.as_str(), "" | "overview") {
            panels.show("launcher", screen, true);
            panels.around = Some(at);
        } else {
            panels.close();
        }
    }

    /// The part of the way a panel has gone with the finger.
    fn follow(&self, shell: &Shell, screen: &str) {
        let Some(swipe) = self.swipe.as_ref().filter(|s| s.gone) else { return };
        let far = swipe.pulled();
        let mut panels = shell.panels.borrow_mut();
        match swipe.side {
            Side::Status(name) => {
                if !panels.open.is_empty() && !matches!(panels.open.as_str(), "launcher" | "ring" | "overview") {
                    return;
                }
                // The far edge of the card is under the finger, if it did not begin far off.
                let reach = panels.reach_of(name);
                let from = swipe.rail.far(swipe.start, self.size[0]).max(0.0);
                panels.drag(name, screen, (swipe.rail.far(swipe.at, self.size[0]) - from).max(0.0) / reach);
            }
            Side::Bottom if panels.open.is_empty() && Self::swipes(shell) => {
                panels.around = Some(swipe.at);
                panels.drag("ring", screen, far / PULL);
            }
            Side::Bottom if panels.open.is_empty() => panels.drag("overview", screen, far / PULL),
            Side::Corner if !shell.state.keyboard_visible => {
                let part = (far / crate::keyboard::height(shell, self.size)).clamp(0.0, 1.0);
                *shell.keyboard_pulled.borrow_mut() = Some((screen.to_owned(), part));
            }
            _ => {}
        }
    }

    fn done(&mut self, shell: &Shell, screen: &str) {
        let Some(swipe) = self.swipe.take() else { return };
        let speed = swipe.along([swipe.pace[0].end(), swipe.pace[1].end()]);
        let far = swipe.pulled();
        shell.panels.borrow_mut().release();
        shell.keyboard_pulled.take();
        if !swipe.gone {
            if inside(self.key, swipe.start) {
                keys(shell);
            } else if let Side::Status(name) = swipe.side {
                shell.panels.borrow_mut().toggle(name, screen, true);
            }
            return;
        }
        let enough = |least: f32| far > least && speed > -200.0 || far > 24.0 && speed > 500.0;
        match swipe.side {
            Side::Status(name) if enough(110.0) => {
                let mut panels = shell.panels.borrow_mut();
                if panels.open != name {
                    panels.show(name, screen, true);
                }
            }
            Side::Bottom if enough(100.0) => Self::up(shell, screen, swipe.at),
            Side::Corner if enough(100.0) => keys(shell),
            Side::Left | Side::Right if far > BACK => back(shell),
            _ => {}
        }
    }

    /// The swipe is over without doing anything.
    pub fn forget(&mut self, shell: &Shell) {
        if self.swipe.take().is_some() {
            shell.panels.borrow_mut().release();
            shell.keyboard_pulled.take();
        }
    }

    /// Takes what starts on an edge, or anywhere on an empty workspace but over the `others`;
    /// returns whether it was taken.
    pub fn input(&mut self, shell: &Shell, screen: &str, input: Input, others: &[[i32; 4]]) -> bool {
        if !shell.tablet() {
            self.forget(shell);
            return false;
        }
        if let Input::Move(p) = input {
            self.pointer = Some(p);
        }
        // The menu of a program has everything while it is open, up to the finger that called it.
        if self.menu.open() && self.swipe.is_none() {
            match (input, self.pointer) {
                (Input::Press(LEFT), Some(p)) => self.menu.press(p),
                (Input::Release(LEFT), Some(p)) => self.menu.release(shell, p),
                _ => {}
            }
            return true;
        }
        match input {
            Input::Move(p) => {
                let Some(swipe) = self.swipe.as_mut() else { return false };
                swipe.at = p;
                swipe.pace[0].go(p[0]);
                swipe.pace[1].go(p[1]);
                let pulled = swipe.pulled();
                if (pulled - swipe.rest.0).abs() > 10.0 {
                    swipe.rest = (pulled, Instant::now());
                }
                if !swipe.gone && (p[0] - swipe.start[0]).hypot(p[1] - swipe.start[1]) >= SLIP {
                    swipe.gone = true;
                    if swipe.side == Side::Free {
                        let far = [p[0] - swipe.start[0], p[1] - swipe.start[1]];
                        let aside = far[0].abs() > far[1].abs();
                        let inward = swipe.rail.inward();
                        swipe.side = if !aside && far[1] < 0.0 {
                            Side::Bottom
                        } else if aside == (inward[0] != 0.0) && far[0] * inward[0] + far[1] * inward[1] > 0.0 {
                            Side::Status(swipe.rail.card(swipe.start, self.size))
                        } else {
                            self.swipe = None;
                            return true;
                        };
                    }
                }
                self.follow(shell, screen);
                true
            }
            Input::Press(LEFT) => {
                let Some(p) = self.pointer else { return false };
                let over = others.iter().any(|r| inside(r.map(|v| v as f32), p));
                let Some(side) = self.side_at(p, !over && Self::free(shell, screen), Self::corners(shell)) else { return false };
                // A finger before this one may have pulled something already.
                self.forget(shell);
                if self.crowd {
                    return true;
                }
                let now = Instant::now();
                let rests = Self::swipes(shell) || !shell.panels.borrow().open.is_empty();
                self.swipe = Some(Swipe { side, start: p, at: p, gone: false, rail: self.rail, pace: p.map(Pace::new), rests, rest: (0.0, now) });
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
        (swipe.rests && swipe.side == Side::Bottom && swipe.gone && swipe.pulled() > 60.0).then(|| swipe.rest.1 + REST)
    }

    /// The menu of a program is open.
    pub fn calling(&self) -> bool {
        self.menu.open()
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.recents_at()
    }

    /// `bare` tells that there is no program under the status.
    pub fn update(&mut self, shell: &Shell, screen: &str, size: [f32; 2], bare: bool, dt: f32) -> bool {
        self.size = size;
        self.rail = Rail::of(shell, size);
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
            let on = self.swipe.as_ref().is_some_and(|s| s.side == Side::Status(name) && (s.gone || !inside(self.key, s.start))) || shell.panels.borrow().open == name;
            self.lit[i].set(if on { 1.0 } else { 0.0 });
            busy |= self.lit[i].step(dt);
        }
        busy | self.menu.update(shell, screen, dt)
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint) {
        if !shell.tablet() {
            return;
        }
        if self.rail == Rail::Top {
            self.draw_line(shell, paint);
        } else {
            self.draw_column(shell, paint);
        }
        self.draw_arrow(shell, paint);
        self.menu.draw(shell, paint, self.size);
    }

    /// The icons of the system, and the words and the colour of the battery.
    fn system(shell: &Shell) -> (Vec<(String, Color)>, String, Color) {
        let theme = &shell.theme;
        let system = &shell.system;
        let mut icons = vec![(system.network_icon().to_owned(), theme.text)];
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
        (icons, words, tone)
    }

    fn draw_key(&self, shell: &Shell, paint: &mut Paint, plate: [f32; 4]) {
        let theme = &shell.theme;
        let on = shell.state.keyboard_visible || shell.keyboard_before.get();
        let held = self.swipe.as_ref().is_some_and(|s| !s.gone && inside(self.key, s.start));
        if on || held {
            paint.rect(plate, if on { theme.text } else { alpha(theme.text, 0.16) }, plate[2].min(plate[3]) / 2.0);
        }
        paint.centered("keyboard", Font::icons(20.0), plate, if on { theme.surface } else { theme.text });
    }

    /// At a side of a wide screen: the time at the top, and what is wanted often at the bottom.
    fn draw_column(&mut self, shell: &Shell, paint: &mut Paint) {
        let theme = &shell.theme;
        let [w, h] = self.size;
        let wide = STATUS_HEIGHT;
        let left = if self.rail == Rail::Left { 0.0 } else { w - wide };
        let ground = 0.45 + 0.55 * self.ground.value.clamp(0.0, 1.0);
        paint.rect([left, 0.0, wide, h], alpha(theme.surface, ground), 0.0);
        let pill = |paint: &mut Paint, y: f32, high: f32, lit: f32| {
            if lit > 0.01 {
                paint.rect([left + 4.0, y, wide - 8.0, high], alpha(theme.text, 0.16 * lit.min(1.0)), (wide - 8.0) / 2.0);
            }
        };
        let row = |paint: &mut Paint, words: &str, font: Font, y: f32, high: f32, color| {
            paint.centered(words, font, [left, y, wide, high], color);
        };
        let small = Font::mono(LETTERS);
        // From the top.
        let now = time::now();
        let (silent, count) = {
            let notes = shell.notes.borrow();
            (notes.silent, notes.list.len())
        };
        let bell = silent || count > 0;
        let high = 104.0 + if bell { 34.0 } else { 0.0 } + if count > 0 { 20.0 } else { 0.0 };
        pill(paint, 6.0, high + 16.0, self.lit[0].value);
        row(paint, &now.hours(), Font::mono(20.0), 14.0, 24.0, theme.text);
        row(paint, &now.minutes(), Font::mono(20.0), 38.0, 24.0, theme.text);
        row(paint, &now.weekday_name()[..3], small, 72.0, 20.0, theme.text_dim);
        row(paint, &now.day.to_string(), small, 92.0, 20.0, theme.text_dim);
        if bell {
            row(paint, if silent { "notifications_off" } else { "notifications" }, Font::icons(20.0), 122.0, 22.0, theme.accent);
        }
        if count > 0 {
            row(paint, &count.min(999).to_string(), small, 146.0, 20.0, theme.accent);
        }
        // The handle of the dashboard.
        let lit = self.lit[1].value.clamp(0.0, 1.0);
        let long = 40.0 + 24.0 * lit;
        paint.rect([left + wide / 2.0 - 2.0, ((h - long) / 2.0).round(), 4.0, long], alpha(theme.text, 0.4 + 0.6 * lit), 2.0);
        // From the bottom, the key of the keyboard under the thumb.
        self.key = [left, h - FOOT - 60.0, wide, 60.0];
        self.draw_key(shell, paint, [left + 4.0, self.key[1] + 6.0, wide - 8.0, 48.0]);
        let (icons, words, tone) = Self::system(shell);
        let high = icons.len() as f32 * 34.0 - 12.0 + if words.is_empty() { 0.0 } else { 22.0 };
        let mut y = self.key[1] - 16.0 - high;
        pill(paint, y - 12.0, high + 24.0, self.lit[2].value);
        for (name, tone) in &icons {
            row(paint, name, Font::icons(20.0), y, 22.0, *tone);
            y += 34.0;
        }
        if !words.is_empty() {
            // A full battery has no room for the sign.
            let fits = paint.measure(&words, small)[0] <= wide - 4.0;
            row(paint, if fits { &words } else { words.trim_end_matches('%') }, small, y - 10.0, 20.0, tone);
        }
    }

    /// At the top of a tall screen.
    fn draw_line(&mut self, shell: &Shell, paint: &mut Paint) {
        let theme = &shell.theme;
        let [w, _] = self.size;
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
        let (icons, words, tone) = Self::system(shell);
        let words_w = if words.is_empty() { 0.0 } else { paint.measure(&words, Font::mono(LETTERS))[0] };
        let right_w = icons.len() as f32 * 34.0 - 12.0 + if words.is_empty() { 0.0 } else { 6.0 + words_w };
        let mut x = w - 22.0 - right_w;
        pill(paint, x, right_w, self.lit[2].value);
        // Apart from the others: it is a key, and they are one door to the controls.
        self.key = [x - 78.0, 0.0, 60.0, STATUS_HEIGHT];
        self.draw_key(shell, paint, [self.key[0] + 6.0, 5.0, 48.0, STATUS_HEIGHT - 10.0]);
        for (name, tone) in &icons {
            paint.centered(name, Font::icons(20.0), [x, 0.0, 22.0, STATUS_HEIGHT], *tone);
            x += 34.0;
        }
        if !words.is_empty() {
            middle(paint, &words, Font::mono(LETTERS), w - 22.0 - words_w, tone);
        }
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
        let [left, top, right] = self.rail.insets().map(|v| v as i32);
        let mut region = vec![[0, 0, left.max(edge), h], [w - right.max(edge), 0, right.max(edge), h], [0, h - floor, w, floor]];
        if top > 0 {
            region.push([0, 0, w, top]);
        }
        region
    }
}
