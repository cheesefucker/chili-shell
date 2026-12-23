//! The lock screen of one output, and the login screen: the time over the picture, and one line that
//! takes the password.

use std::time::{Duration, Instant};

use chili_gfx::{Pass, renderer::Renderer, shaders};

use super::{
    block::{Block, Edge},
    gate::{self, Face, Gate, Touch},
};
use crate::{
    parts::Digits,
    shell::Shell,
    ui::{
        input::{Input, Key, Keysym, LEFT, inside},
        motion::{Curve, Spring, Tween},
        paint::{Paint, Uniforms},
        text::Font,
        theme::{Color, LETTERS, RADIUS, alpha},
    },
};

/// How long everything goes away before what is behind it is shown.
pub const OPENS: Duration = Duration::from_millis(180);
/// Seconds an armed button waits for the second press.
const ARMED: f32 = 3.0;
const GAP: f32 = 24.0;
/// A row of words under the line.
const ROW: f32 = 34.0;
/// The corners with the state and the power.
const CORNER: f32 = 56.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Gate(Touch),
    Action(usize),
    User,
    Session,
}

const ACTIONS: [(&str, &str); 3] = [("suspend", "bedtime"), ("reboot", "restart_alt"), ("poweroff", "power_settings_new")];

/// Where the time and the line are in the room over the keys. Where it is low the time is smaller, or
/// there is none.
#[derive(Debug, PartialEq)]
struct Plan {
    /// How large the digits are, and where they begin.
    clock: Option<(f32, f32)>,
    line: [f32; 4],
}

fn arrange([w, h]: [f32; 2]) -> Plan {
    let even = |v: f32| (v / 2.0).round() * 2.0;
    let wide = gate::WIDE.min(w - 2.0 * GAP);
    let under = gate::TALL + 6.0 + ROW;
    let free = h - 2.0 * CORNER - under;
    let digits = even((free / 1.9).min(w / 4.0).min(150.0));
    let (clock, top) = if digits >= 60.0 {
        let all = digits * 1.25 + ROW + 2.0 * GAP + under;
        let y = even((h - all) * 0.45).max(0.0);
        (Some((digits, y)), y + digits * 1.25 + ROW + 2.0 * GAP)
    } else {
        (None, ((h - under) / 2.0).max(0.0))
    };
    Plan {
        clock,
        line: [even((w - wide) / 2.0), even(top), wide, gate::TALL],
    }
}

pub struct LockView {
    gate: Gate,
    line: Block,
    digits: Digits,
    /// How much of everything else is seen.
    shown: Tween,
    shake: Spring,
    shaken: Option<Instant>,
    leaving: bool,
    armed: Option<(usize, Instant)>,
    at: Option<[f32; 2]>,
    pressed: Option<Hit>,
    hits: Vec<(Hit, [f32; 4])>,
    /// Keys of its own, for a tablet: what they type goes only into the password.
    board: crate::keyboard::Keyboard,
    /// Shown or hidden by hand; by itself it is shown in tablet mode.
    keyboard: Option<bool>,
    board_rect: Option<[f32; 4]>,
    board_busy: bool,
    dt: f32,
}

impl LockView {
    pub fn new() -> Self {
        Self {
            gate: Gate::new(),
            line: Block::new([0.0; 2], Edge::Bottom),
            digits: Digits::new(),
            shown: Tween::new(0.0, 0.28, Curve([0.33, 1.0, 0.68, 1.0])),
            shake: Spring::new(0.0, 900.0, 12.0).precision(0.05),
            shaken: None,
            leaving: false,
            armed: None,
            at: None,
            pressed: None,
            hits: Vec::new(),
            board: crate::keyboard::Keyboard::embedded(),
            keyboard: None,
            board_rect: None,
            board_busy: false,
            dt: 1.0 / 60.0,
        }
    }

    fn showing(&self, shell: &Shell) -> bool {
        self.keyboard.unwrap_or(shell.tablet())
    }

    /// Everything goes. It can come back before it is gone.
    pub fn leave(&mut self, leaves: bool) {
        self.leaving = leaves;
    }

    fn typed(&mut self, shell: &Shell) {
        for key in self.board.take_typed() {
            if key == "Return" {
                shell.enter();
                continue;
            }
            let mut auth = shell.auth.borrow_mut();
            match key.as_str() {
                "Escape" => auth.erase(true),
                "BackSpace" => auth.erase(false),
                "space" => auth.type_text(" "),
                other if other.chars().count() == 1 => auth.type_text(other),
                _ => {}
            }
        }
        if self.board.take_hide() {
            self.keyboard = Some(false);
        }
    }

    fn room(&self, shell: &Shell, size: [f32; 2]) -> [f32; 2] {
        let keys = if self.showing(shell) { crate::keyboard::embedded_height(shell, size) } else { 0.0 };
        [size[0], size[1] - keys]
    }

    pub fn update(&mut self, shell: &Shell, size: [f32; 2], dt: f32) -> bool {
        self.dt = dt;
        self.typed(shell);
        {
            let auth = shell.auth.borrow();
            self.gate.feed(auth.buffer.len(), auth.busy);
            if auth.failed_at != self.shaken {
                self.shaken = auth.failed_at;
                if auth.failed_at.is_some() {
                    self.shake.kick(900.0);
                }
            }
        }
        if self.armed.is_some_and(|(_, at)| at.elapsed().as_secs_f32() > ARMED) {
            self.armed = None;
        }
        self.shown.duration = if self.leaving { 0.16 } else { 0.28 };
        self.shown.set(if self.leaving { 0.0 } else { 1.0 });
        let [x, y, w, h] = arrange(self.room(shell, size)).line;
        self.line.home = [x, y];
        self.line.size = [w, h];
        self.line.area = size;
        self.line.source = Some([x + w / 2.0, y + h / 2.0 + GAP]);
        self.line.set_open(shell, !self.leaving);
        self.shown.step(dt)
            | self.shake.step(dt)
            | self.gate.update(dt)
            | self.digits.step(dt)
            | self.line.stir(shell, dt)
            | self.board_busy
    }

    fn press(&mut self, shell: &Shell, hit: Hit) {
        if !matches!(hit, Hit::Action(_)) {
            self.armed = None;
        }
        match hit {
            Hit::Gate(Touch::Submit) => shell.enter(),
            Hit::Gate(Touch::Keys) => self.keyboard = Some(!self.showing(shell)),
            Hit::User => choose(shell, Choice::User { back: false }),
            Hit::Session => choose(shell, Choice::Session { back: false }),
            Hit::Action(i) => {
                let (verb, _) = ACTIONS[i];
                if verb != "suspend" && self.armed.map(|a| a.0) != Some(i) {
                    self.armed = Some((i, Instant::now()));
                    return;
                }
                self.armed = None;
                crate::system::apps::start(&["systemctl".into(), verb.into()], None);
            }
        }
    }

    pub fn input(&mut self, shell: &Shell, input: Input) -> bool {
        if self.leaving {
            return false;
        }
        if let Some(rect) = self.board_rect {
            let point = match input {
                Input::Move(p) => Some(p),
                _ => self.at,
            };
            if self.board.pressed() || point.is_some_and(|p| inside(rect, p)) {
                if let Input::Move(p) = input {
                    self.at = Some(p);
                }
                self.board.input(shell, input);
                return true;
            }
        }
        let over = self.at.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(hit, _)| *hit);
        match input {
            Input::Move(p) => self.at = Some(p),
            Input::Leave => {
                self.at = None;
                self.pressed = None;
            }
            Input::Press(LEFT) => self.pressed = over,
            Input::Release(LEFT) => {
                let pressed = self.pressed.take();
                match over.filter(|_| pressed == over) {
                    Some(hit) => self.press(shell, hit),
                    None => self.armed = None,
                }
            }
            _ => {}
        }
        true
    }

    pub fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        if self.leaving {
            return false;
        }
        self.armed = None;
        match key.sym {
            Keysym::Return | Keysym::KP_Enter => {
                shell.enter();
                return true;
            }
            Keysym::Tab if shell.greeter.is_some() => {
                choose(shell, Choice::Session { back: false });
                return true;
            }
            Keysym::ISO_Left_Tab if shell.greeter.is_some() => {
                choose(shell, Choice::User { back: false });
                return true;
            }
            Keysym::Up | Keysym::Down if shell.greeter.is_some() => {
                choose(shell, Choice::Session { back: key.sym == Keysym::Up });
                return true;
            }
            Keysym::Left | Keysym::Right if shell.greeter.is_some() => {
                choose(shell, Choice::User { back: key.sym == Keysym::Left });
                return true;
            }
            _ => {}
        }
        let mut auth = shell.auth.borrow_mut();
        match key.sym {
            Keysym::Escape => auth.erase(true),
            Keysym::BackSpace => auth.erase(key.ctrl),
            _ => {
                if let Some(text) = &key.text
                    && !text.is_empty()
                {
                    auth.type_text(text);
                }
            }
        }
        true
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        let shown = self.shown.value;
        let fade = |tone: Color| alpha(tone, shown);
        if shown > 0.0 {
            // Words stand on the picture itself, so it is darker than under the panels.
            paint.rect([0.0, 0.0, w, h], alpha(theme.surface, 0.45 * shown), 0.0);
            let mut u = Uniforms::new(shown);
            u.vec2(size).vec4(theme.surface).vec4(theme.text_dim);
            paint.effect("grid", shaders::GRID_FRAG, [0.0, 0.0, w, h], &mut u, [None; 4]);
        }
        let edge = shell.thickness();
        super::frame::border(shell, paint, [edge, edge, w - edge, h - edge], size);
        let room = self.room(shell, size);
        let plan = arrange(room);
        let font = Font::mono(LETTERS);
        let mut hits = Vec::new();

        if let Some((digits, y)) = plan.clock.filter(|_| !self.leaving) {
            let text = format!("{}:{}", shell.now.hours(), shell.now.minutes());
            let wide = paint.measure(&text, Font { bold: true, ..Font::mono(digits) })[0];
            self.digits.draw(shell, paint, passes, &text, digits, ((w - wide) / 2.0).round(), y, digits * 1.25, fade(theme.text));
            let date = format!("{}, {} {}", shell.now.weekday_name(), shell.now.day, shell.now.month_name()).to_uppercase();
            paint.centered(&date, font, [0.0, y + digits * 1.25, w, ROW], fade(theme.text));
        }

        // The line of the password.
        let showing = self.showing(shell);
        let auth = shell.auth.borrow();
        let wrong = !auth.message.is_empty();
        let face = Face {
            wrong,
            hint: if wrong {
                &auth.message
            } else if shell.greeter.is_none() && shell.config.lock.fingerprint { "Password or finger" } else { "Password" },
            echo: None,
            keys: showing,
            enabled: true,
        };
        let rect = self.line.rect();
        let own = [0.0, 0.0, rect[2], rect[3]];
        let within = self.at.map(|p| [p[0] - rect[0], p[1] - rect[1]]);
        let gate = &self.gate;
        let line = &mut self.line;
        let mut touched = Vec::new();
        paint.with_origin([(self.shake.value / 2.0).round() * 2.0, 0.0], |paint| {
            line.draw(shell, paint, passes, |paint, _| touched = gate.draw(shell, paint, own, &face, within));
        });
        hits.extend(touched.into_iter().map(|(touch, r)| (Hit::Gate(touch), [r[0] + rect[0], r[1] + rect[1], r[2], r[3]])));

        // Who logs in, and into what.
        let y = plan.line[1] + gate::TALL + 6.0;
        let mut names = Vec::new();
        match &shell.greeter {
            Some(greeter) => {
                let greeter = greeter.borrow();
                names.push((greeter.user().to_uppercase(), greeter.several_users().then_some(Hit::User)));
                names.push((greeter.session().to_uppercase(), (greeter.sessions().len() > 1).then_some(Hit::Session)));
            }
            None => {}
        }
        let pad = 12.0;
        let widths: Vec<f32> = names.iter().map(|(name, _)| paint.measure(name, font)[0] + 2.0 * pad).collect();
        let mut x = ((w - widths.iter().sum::<f32>()) / 2.0).round();
        for ((name, hit), wide) in names.iter().zip(widths) {
            let rect = [x, y, wide, ROW];
            let over = hit.is_some() && !auth.busy && self.at.is_some_and(|p| inside(rect, p));
            if over {
                paint.rect(rect, fade(theme.hover()), RADIUS);
            }
            paint.centered(name, font, rect, fade(theme.text));
            if let Some(hit) = hit {
                hits.push((*hit, rect));
            }
            x += wide;
        }
        drop(auth);

        // The state in one corner, the power in the other.
        let low = room[1] - CORNER;
        let mut x = 28.0;
        let line = paint.measure("A", font)[1];
        if let Some(battery) = &shell.system.battery {
            let tone = fade(if shell.system.battery_low() { theme.error } else { theme.text });
            paint.centered(&shell.system.battery_icon(), Font::icons(20.0), [x, low, 20.0, 40.0], tone);
            x += 26.0;
            x += paint.label(&format!("{}%", battery.percent), font, x, low + (40.0 - line) / 2.0, tone)[0] + 16.0;
        }
        paint.centered(shell.system.network_icon(), Font::icons(20.0), [x, low, 20.0, 40.0], fade(theme.text));
        let count = shell.notes.borrow().list.len();
        if count > 0 {
            x += 36.0;
            paint.centered("notifications", Font::icons(20.0), [x, low, 20.0, 40.0], fade(theme.text));
            paint.label(&count.to_string(), font, x + 26.0, low + (40.0 - line) / 2.0, fade(theme.text));
        }
        let first = w - 18.0 - ACTIONS.len() as f32 * 44.0;
        for (i, (_, icon)) in ACTIONS.iter().enumerate() {
            let rect = [first + i as f32 * 44.0, low, 40.0, 40.0];
            let sure = self.armed.map(|a| a.0) == Some(i);
            let over = self.at.is_some_and(|p| inside(rect, p));
            if sure || over {
                paint.rect(rect, fade(if sure { theme.error } else { theme.hover() }), RADIUS);
            }
            let tone = if sure { theme.surface } else { theme.text };
            paint.centered(icon, Font::icons(20.0), rect, fade(tone));
            hits.push((Hit::Action(i), rect));
        }
        self.hits = hits;

        self.board_rect = None;
        self.board_busy = false;
        if showing {
            self.board_busy = self.board.draw_into(shell, paint, size, self.dt);
            self.board_rect = Some(self.board.panel());
        }
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        self.line.free(renderer);
        self.digits.free(renderer);
    }
}

enum Choice {
    User { back: bool },
    Session { back: bool },
}

/// Another user or session, on the login screen.
fn choose(shell: &Shell, choice: Choice) {
    let mut auth = shell.auth.borrow_mut();
    let Some(greeter) = shell.greeter.as_ref().filter(|_| !auth.busy) else { return };
    let mut greeter = greeter.borrow_mut();
    match choice {
        Choice::Session { back } => greeter.turn_session(back),
        Choice::User { back } => {
            if greeter.several_users() {
                greeter.turn_user(back);
                // What was typed is the password of another one.
                auth.reset();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_is_seen_on_every_screen() {
        for [w, h] in [[1920.0, 1080.0], [1920.0, 695.0], [1280.0, 330.0], [1080.0, 1920.0], [540.0, 960.0], [360.0, 300.0], [3840.0, 2160.0]] {
            let plan = arrange([w, h]);
            let [x, y, wide, tall] = plan.line;
            assert!(x >= 0.0 && y >= 0.0 && x + wide <= w && y + tall + 6.0 + ROW <= h, "{plan:?} in {w} x {h}");
            if let Some((digits, top)) = plan.clock {
                assert!(top >= 0.0 && top + digits * 1.25 + ROW <= y);
            }
        }
        assert!(arrange([1920.0, 695.0]).clock.is_some());
    }
}
