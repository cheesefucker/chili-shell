//! The tablet: a line of the status at the top, and swipes from the edges as on a phone. The top
//! pulls the shade, the bottom the apps, the sides go back.

use std::time::Instant;

use chili_ipc::{Request, Visibility};

use crate::{
    shell::Shell,
    system::{hyprland, time},
    ui::{
        button::Button,
        input::{Input, LEFT, inside},
        paint::Paint,
        text::Font,
        theme::{LETTERS, STATUS_HEIGHT},
    },
    views::levels,
};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

struct Swipe {
    side: Side,
    start: [f32; 2],
    at: [f32; 2],
    pulled: f32,
    speed: f32,
    last: Instant,
    /// Where the finger was slow for the last time, and since when.
    rest: (f32, Instant),
}

pub struct Tablet {
    swipe: Option<Swipe>,
    size: [f32; 2],
    keys: [f32; 4],
    over_keys: bool,
    pressed_keys: bool,
    pointer: Option<[f32; 2]>,
}

/// Along the way of the swipe from this side.
fn along(side: Side, v: [f32; 2]) -> f32 {
    match side {
        Side::Top => v[1],
        Side::Bottom => -v[1],
        Side::Left => v[0],
        Side::Right => -v[0],
    }
}

impl Tablet {
    pub fn new() -> Self {
        Self { swipe: None, size: [0.0; 2], keys: [0.0; 4], over_keys: false, pressed_keys: false, pointer: None }
    }

    fn thickness(shell: &Shell) -> f32 {
        shell.thickness().max(12.0)
    }

    /// The side whose edge is at this point.
    fn side_at(&self, shell: &Shell, p: [f32; 2]) -> Option<Side> {
        let [w, h] = self.size;
        let t = Self::thickness(shell);
        let keyboard = shell.state.keyboard_visible;
        if p[1] < STATUS_HEIGHT.max(t) {
            Some(Side::Top)
        } else if !keyboard && p[1] > h - t - 6.0 && p[0] > t && p[0] < w - t {
            Some(Side::Bottom)
        } else if p[0] < t {
            Some(Side::Left)
        } else if p[0] > w - t {
            Some(Side::Right)
        } else {
            None
        }
    }

    /// One step back: what is open, then the keyboard, then the program itself.
    fn back(shell: &Shell) {
        let open = {
            let panels = shell.panels.borrow();
            !panels.open.is_empty() || !panels.parts.is_empty()
        };
        if open {
            shell.panels.borrow_mut().close();
        } else if shell.state.keyboard_visible {
            shell.ask(Request::Keyboard { keyboard: Visibility::Hide });
        } else {
            hyprland::dispatch("sendshortcut ,XF86Back,activewindow");
        }
    }

    fn done(&mut self, shell: &Shell, screen: &str) {
        let Some(swipe) = self.swipe.take() else { return };
        let moved = ((swipe.at[0] - swipe.start[0]).powi(2) + (swipe.at[1] - swipe.start[1]).powi(2)).sqrt();
        let enough = swipe.pulled > 110.0 && swipe.speed > -200.0 || swipe.pulled > 24.0 && swipe.speed > 500.0;
        let tablet = shell.tablet();
        shell.panels.borrow_mut().release();
        match swipe.side {
            Side::Top if moved < 6.0 => shell.panels.borrow_mut().toggle("shade", screen, tablet),
            Side::Top if enough => shell.panels.borrow_mut().show("shade", screen, tablet),
            Side::Bottom if enough => shell.panels.borrow_mut().show("launcher", screen, tablet),
            Side::Left | Side::Right if enough => Self::back(shell),
            _ => {}
        }
    }

    /// Takes what starts on an edge; returns whether it was taken.
    pub fn input(&mut self, shell: &Shell, screen: &str, input: Input) -> bool {
        if !shell.tablet() {
            if self.swipe.take().is_some() {
                shell.panels.borrow_mut().release();
            }
            return false;
        }
        match input {
            Input::Move(p) => {
                self.pointer = Some(p);
                self.over_keys = inside(self.keys, p);
                let Some(swipe) = self.swipe.as_mut() else {
                    return false;
                };
                let now = Instant::now();
                let pulled = along(swipe.side, [p[0] - swipe.start[0], p[1] - swipe.start[1]]);
                let dt = now.duration_since(swipe.last).as_secs_f32().max(0.001);
                swipe.speed += ((pulled - swipe.pulled) / dt - swipe.speed) * 0.5;
                swipe.pulled = pulled;
                swipe.at = p;
                swipe.last = now;
                if (pulled - swipe.rest.0).abs() > 10.0 {
                    swipe.rest = (pulled, now);
                }
                let far = swipe.pulled;
                if (swipe.at[0] - swipe.start[0]).hypot(swipe.at[1] - swipe.start[1]) >= 6.0 {
                    let mut panels = shell.panels.borrow_mut();
                    match swipe.side {
                        Side::Top => panels.drag("shade", screen, far / (self.size[1] * 0.8)),
                        Side::Bottom => panels.drag("launcher", screen, far / self.size[1]),
                        _ => {}
                    }
                }
                true
            }
            Input::Press(LEFT) => {
                if self.over_keys {
                    self.pressed_keys = true;
                    return true;
                }
                let Some(p) = self.last_at() else { return false };
                let Some(side) = self.side_at(shell, p) else { return false };
                let now = Instant::now();
                self.swipe = Some(Swipe { side, start: p, at: p, pulled: 0.0, speed: 0.0, last: now, rest: (0.0, now) });
                true
            }
            Input::Release(LEFT) => {
                if std::mem::take(&mut self.pressed_keys) {
                    if self.over_keys {
                        shell.ask(Request::Keyboard { keyboard: Visibility::Toggle });
                    }
                    return true;
                }
                if self.swipe.is_none() {
                    return false;
                }
                self.done(shell, screen);
                true
            }
            Input::Leave => {
                self.over_keys = false;
                self.pointer = None;
                false
            }
            _ => self.swipe.is_some(),
        }
    }

    /// The finger that pulled the apps from the bottom has stopped: when the workspaces come.
    fn recents_at(&self) -> Option<Instant> {
        let swipe = self.swipe.as_ref()?;
        (swipe.side == Side::Bottom && swipe.pulled > 60.0).then(|| swipe.rest.1 + std::time::Duration::from_millis(300))
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.recents_at()
    }

    /// The workspaces come instead of the apps, once the finger has rested long enough.
    pub fn update(&mut self, shell: &Shell, screen: &str) -> bool {
        if self.recents_at().is_some_and(|t| Instant::now() >= t) {
            self.swipe = None;
            shell.panels.borrow_mut().show("overview", screen, shell.tablet());
            return true;
        }
        false
    }

    fn last_at(&self) -> Option<[f32; 2]> {
        self.pointer
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, size: [f32; 2]) {
        self.size = size;
        if !shell.tablet() {
            return;
        }
        let theme = &shell.theme;
        let [w, h] = size;
        paint.rect([0.0, 0.0, w, STATUS_HEIGHT], theme.surface, 0.0);
        let now = time::now();
        let middle = |paint: &mut Paint, text: &str, font: Font, x: f32, color| {
            let s = paint.measure(text, font);
            paint.label(text, font, x, (STATUS_HEIGHT - s[1]) / 2.0, color);
            s[0]
        };
        let mut x = 24.0;
        x += middle(paint, &format!("{}:{}", now.hours(), now.minutes()), Font::mono(20.0), x, theme.text) + 16.0;
        let date = format!("{}, {} {}", &now.weekday_name()[..3], now.day, &now.month_name()[..3]);
        middle(paint, &date, Font::mono(LETTERS), x, theme.text_dim);
        // From the right.
        let system = &shell.system;
        let mut right = w - 24.0;
        let icon = |paint: &mut Paint, right: &mut f32, name: &str, color| {
            let rect = [*right - 22.0, (STATUS_HEIGHT - 22.0) / 2.0, 22.0, 22.0];
            paint.centered(name, Font::icons(20.0), rect, color);
            *right -= 22.0 + 16.0;
        };
        if let Some(battery) = &system.battery {
            let tone = if system.battery_low() { theme.error } else { theme.text };
            let words = format!("{}%", battery.percent);
            let s = paint.measure(&words, Font::mono(LETTERS));
            paint.label(&words, Font::mono(LETTERS), right - s[0], (STATUS_HEIGHT - s[1]) / 2.0, tone);
            right -= s[0] + 8.0;
            icon(paint, &mut right, &system.battery_icon(), tone);
        }
        if let Some(sink) = &shell.audio.sink {
            icon(paint, &mut right, levels::volume_icon(sink.volume, sink.muted), theme.text);
        }
        if system.bluetooth.is_some() {
            icon(paint, &mut right, system.bluetooth_icon(), theme.text);
        }
        icon(paint, &mut right, system.network_icon(), theme.text);
        let notes = shell.notes.borrow();
        if notes.silent || !notes.list.is_empty() {
            icon(paint, &mut right, if notes.silent { "notifications_off" } else { "notifications" }, theme.text);
        }
        drop(notes);
        self.keys = [right + 16.0 - STATUS_HEIGHT - 8.0, 0.0, STATUS_HEIGHT, STATUS_HEIGHT];
        let mut button = Button::icon("keyboard");
        button.active = shell.state.keyboard_visible;
        button.hovered = self.over_keys;
        button.pressed = self.pressed_keys && self.over_keys;
        button.draw(paint, theme, self.keys);
        // Where the bottom edge is.
        if !shell.state.keyboard_visible {
            let active = self.swipe.as_ref().is_some_and(|s| s.side == Side::Bottom);
            let width = if active { 260.0 } else { 200.0 };
            let tone = if active { theme.accent } else { theme.text };
            paint.rect([((w - width) / 2.0).round(), h - 4.0 - 3.0, width, 4.0], [tone[0], tone[1], tone[2], 0.8], 2.0);
        }
        // The way back, at a side.
        if let Some(swipe) = self.swipe.as_ref().filter(|s| matches!(s.side, Side::Left | Side::Right)) {
            let far = (swipe.pulled / 110.0).clamp(0.0, 1.0);
            if far > 0.0 {
                let t = Self::thickness(shell);
                let left = swipe.side == Side::Left;
                let x = if left { t + 34.0 * far - 48.0 } else { w - t - 34.0 * far };
                let rect = [x, (swipe.at[1] - 24.0).round(), 48.0, 48.0];
                let tone = if far >= 1.0 { theme.accent } else { theme.text_dim };
                let fade = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * far];
                paint.outline(rect, fade(theme.surface), fade(tone), 2.0, 24.0);
                paint.centered(
                    if left { "chevron_left" } else { "chevron_right" },
                    Font::icons(20.0),
                    rect,
                    fade(if far >= 1.0 { theme.accent } else { theme.text }),
                );
            }
        }
    }

    /// Where it takes the pointer.
    pub fn input_region(&self, shell: &Shell) -> Vec<[i32; 4]> {
        if !shell.tablet() {
            return Vec::new();
        }
        let [w, h] = self.size;
        if self.swipe.is_some() {
            return vec![[0, 0, w as i32, h as i32]];
        }
        let t = Self::thickness(shell);
        let mut region = vec![
            [0, 0, w as i32, STATUS_HEIGHT.max(t) as i32],
            [0, 0, t as i32, h as i32],
            [(w - t) as i32, 0, t.ceil() as i32, h as i32],
        ];
        if !shell.state.keyboard_visible {
            region.push([0, (h - t - 6.0) as i32, w as i32, (t + 6.0).ceil() as i32]);
        }
        region
    }
}
