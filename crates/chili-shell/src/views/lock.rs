//! The lock screen of one output: the clock, a line of the state, and the field of the password,
//! shown only as a bar of marks.

use std::time::Instant;

use chili_gfx::{Pass, renderer::Renderer};

use crate::{
    parts::Digits,
    shell::Shell,
    ui::{
        input::{Input, Key, Keysym, LEFT, inside},
        marks::{Marks, Plate},
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS},
    },
};

const STATUS: f32 = 44.0;
/// The row of who logs in and into what.
const CHOICES: f32 = 32.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Power,
    Submit,
    Keyboard,
    Action(usize),
    User,
    Session,
}

const ACTIONS: [(&str, &str, &str); 3] = [
    ("sleep", "bedtime", "Sleep"),
    ("reboot", "restart_alt", "Restart"),
    ("poweroff", "power_settings_new", "Off"),
];

pub struct LockView {
    digits: Digits,
    tall: Spring,
    shake: Spring,
    shaken: Option<Instant>,
    power_open: bool,
    armed: Option<(usize, Instant)>,
    at: Option<[f32; 2]>,
    hits: Vec<(Hit, [f32; 4])>,
    /// What plays, under the clock when there is room for it.
    player: crate::parts::player::Player,
    player_rect: Option<[f32; 4]>,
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
            digits: Digits::new(),
            tall: Spring::new(60.0, 210.0, 18.0).precision(0.05),
            shake: Spring::new(0.0, 900.0, 12.0).precision(0.05),
            shaken: None,
            power_open: false,
            armed: None,
            at: None,
            hits: Vec::new(),
            player: crate::parts::player::Player::new(),
            player_rect: None,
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

    pub fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        self.dt = dt;
        let typed = self.board.take_typed();
        if !typed.is_empty() {
            self.power_open = false;
            for key in typed {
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
        }
        if self.board.take_hide() {
            self.keyboard = Some(false);
        }
        let failed = shell.auth.borrow().failed_at;
        if failed != self.shaken {
            self.shaken = failed;
            if failed.is_some() {
                self.shake.kick(900.0);
            }
        }
        if self.armed.is_some_and(|(_, t)| t.elapsed().as_secs_f32() > 3.0) {
            self.armed = None;
        }
        let message = !shell.auth.borrow().message.is_empty() || shell.state.caps_lock;
        let content = 40.0 + if message { 10.0 + 20.0 } else { 0.0 } + if self.power_open { 10.0 + 112.0 } else { 0.0 } + if shell.greeter.is_some() { CHOICES + 10.0 } else { 0.0 };
        self.tall.set(content + 20.0);
        let mut busy = self.tall.step(dt) | self.shake.step(dt) | self.digits.step(dt) | self.board_busy;
        busy |= self.digits.rolling();
        if self.player_rect.is_some() {
            busy |= crate::parts::Part::update(&mut self.player, shell, dt);
        }
        busy
    }

    fn press_action(&mut self, shell: &Shell, i: usize) {
        let (action, _, _) = ACTIONS[i];
        if action != "sleep" && self.armed.map(|a| a.0) != Some(i) {
            self.armed = Some((i, Instant::now()));
            return;
        }
        self.armed = None;
        self.power_open = false;
        let verb = match action {
            "sleep" => "suspend",
            other => other,
        };
        crate::system::apps::start(&["systemctl".into(), verb.into()], None);
        let _ = shell;
    }

    pub fn input(&mut self, shell: &Shell, input: Input) -> bool {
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
        if let Some(rect) = self.player_rect {
            let inner = match input {
                Input::Move([x, y]) => Input::Move([x - rect[0], y - rect[1]]),
                other => other,
            };
            let over = self.at.is_some_and(|p| inside(rect, p)) || matches!(input, Input::Move(p) if inside(rect, p));
            if over && crate::parts::Part::input(&mut self.player, shell, inner) && !matches!(input, Input::Move(_)) {
                return true;
            }
        }
        match input {
            Input::Move(p) => self.at = Some(p),
            Input::Leave => self.at = None,
            Input::Release(LEFT) => {
                let hit = self
                    .at
                    .and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p)))
                    .map(|(h, _)| *h);
                match hit {
                    Some(Hit::Power) => self.power_open = !self.power_open,
                    Some(Hit::Submit) => shell.enter(),
                    Some(Hit::Keyboard) => self.keyboard = Some(!self.showing(shell)),
                    Some(Hit::Action(i)) => self.press_action(shell, i),
                    Some(Hit::User) => choose(shell, true),
                    Some(Hit::Session) => choose(shell, false),
                    None => self.power_open = false,
                }
            }
            _ => {}
        }
        true
    }

    pub fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        self.power_open = false;
        match key.sym {
            Keysym::Return | Keysym::KP_Enter => {
                shell.enter();
                return true;
            }
            Keysym::Tab | Keysym::ISO_Left_Tab if shell.greeter.is_some() => {
                choose(shell, key.sym == Keysym::ISO_Left_Tab);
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
        let font = Font::mono(LETTERS);
        let mut hits = Vec::new();
        // The wallpaper shows through.
        paint.rect([0.0, 0.0, w, h], crate::ui::theme::alpha(theme.surface, 0.35), 0.0);
        paint.rect([0.0, 0.0, w, STATUS], crate::ui::theme::alpha(theme.surface, 0.9), 0.0);
        let thickness = shell.thickness();
        paint.outline(
            [thickness, STATUS, w - 2.0 * thickness, h - STATUS - thickness],
            [0.0; 4],
            theme.edge(),
            1.0,
            shell.rounding(),
        );
        // The line of the state.
        let line = paint.measure("A", font)[1];
        let ty = (STATUS - line) / 2.0;
        paint.centered("lock", Font::icons(20.0), [24.0, 0.0, 22.0, STATUS], theme.accent);
        let user = match &shell.greeter {
            Some(_) => crate::system::host::name(),
            None => std::env::var("USER").unwrap_or_default(),
        };
        paint.label(&user, font, 24.0 + 22.0 + 16.0, ty, theme.text_dim);
        let mut right = w - 24.0;
        let item = |paint: &mut Paint, right: &mut f32, text: &str, icon: bool, color| {
            let f = if icon { Font::icons(20.0) } else { font };
            let width = paint.measure(text, f)[0];
            *right -= width;
            paint.centered(text, f, [*right, 0.0, width, STATUS], color);
            *right -= 16.0;
        };
        if let Some(battery) = &shell.system.battery {
            item(paint, &mut right, &format!("{}%", battery.percent), false, theme.text);
            let meter = [right - 60.0, (STATUS - 16.0) / 2.0, 60.0, 16.0];
            Marks::new(theme, "code")
                .fill(if shell.system.battery_low() { theme.error } else { theme.text })
                .draw(paint, meter, |u| {
                    u.float(shell.look.drift).float(battery.percent as f32 / 100.0).float(0.0).vec4(theme.accent);
                });
            right -= 60.0 + 16.0;
        }
        item(paint, &mut right, shell.system.network_icon(), true, theme.text);
        item(paint, &mut right, &shell.hypr.layout, false, theme.text);
        if shell.state.caps_lock {
            item(paint, &mut right, "keyboard_capslock", true, theme.error);
        }
        let count = shell.notes.borrow().list.len();
        if count > 0 {
            item(paint, &mut right, &count.to_string(), false, theme.text);
            item(paint, &mut right, "notifications", true, theme.text);
        }
        // The panel of the password.
        let panel_w = (w - 48.0).min(520.0);
        let tall = (self.tall.value / 2.0).round() * 2.0;
        let showing = self.showing(shell);
        let board_h = if showing { crate::keyboard::height(shell, size) } else { 0.0 };
        let panel = [
            ((w - panel_w) / 4.0).round() * 2.0 + (self.shake.value / 2.0).round() * 2.0,
            ((h - board_h.max(thickness) - 24.0 - tall) / 2.0).round() * 2.0,
            panel_w,
            tall,
        ];
        // The clock above it.
        let wide = w > 1100.0;
        let digit_size = 72.0_f32.max(150.0_f32.min((if wide { w * 0.28 } else { w * 0.7 }) / 2.8));
        let digits_h = digit_size * 1.25;
        let clock_text = format!("{}:{}", shell.now.hours(), shell.now.minutes());
        let digits_w = paint.measure(&clock_text, Font { bold: true, ..Font::mono(digit_size) })[0] + 48.0;
        let clock_w = digits_w + 48.0;
        let clock_h = digits_h + 84.0;
        let room = panel[1] - STATUS;
        let clock = [
            ((if wide { w * 0.07 } else { (w - clock_w) / 2.0 }) / 2.0).round() * 2.0,
            STATUS + ((if wide { (room - clock_h) / 2.0 } else { room * 0.07 }) / 2.0).round() * 2.0,
            clock_w,
            clock_h,
        ];
        Plate::default().draw(paint, theme, shell.look.drift, clock);
        self.digits.draw(shell, paint, passes, &clock_text, digit_size, clock[0] + 24.0, clock[1] + 12.0, digits_h, theme.text);
        let date = format!("{}, {} {}", shell.now.weekday_name(), shell.now.day, shell.now.month_name());
        paint.label(&date, font, clock[0] + 24.0, clock[1] + clock[3] - 44.0, theme.text);
        // What plays: beside the clock on a wide screen, under it on another.
        let media = [
            if wide { w - 530.0 - clock[0] } else { ((w - 530.0) / 4.0).round() * 2.0 },
            if wide { STATUS + ((room - 342.0) / 4.0).round() * 2.0 } else { clock[1] + clock[3] + 24.0 },
            530.0,
            342.0,
        ];
        let playing = shell.players.borrow().active().is_some();
        self.player_rect = (playing && media[1] + media[3] < panel[1] && w > 480.0).then_some(media);
        if let Some(rect) = self.player_rect {
            Plate::default().draw(paint, theme, shell.look.drift, rect);
            paint.with_origin([rect[0], rect[1]], |paint| crate::parts::Part::draw(&mut self.player, shell, paint, passes, [rect[2], rect[3]]));
        }
        Plate {
            bright: true,
            ..Plate::default()
        }
        .draw(paint, theme, shell.look.drift, panel);
        let auth = shell.auth.borrow();
        let mut y = panel[1] + 10.0;
        let x = panel[0] + 12.0;
        let inner = panel[2] - 24.0;
        paint.with_clip(panel, |paint| {
            if self.power_open {
                let tiles = ACTIONS.len() as f32 * 112.0 + (ACTIONS.len() - 1) as f32 * 8.0;
                let mut tx = x + (inner - tiles) / 2.0;
                for (i, (_, icon, title)) in ACTIONS.iter().enumerate() {
                    let rect = [tx, y, 112.0, 112.0];
                    let armed = self.armed.map(|a| a.0) == Some(i);
                    crate::ui::tile::Tile {
                        icon,
                        title,
                        active: armed,
                        hovered: self.at.is_some_and(|p| inside(rect, p)),
                        paged: false,
                        tone: armed.then_some(theme.error),
                    }
                    .draw(paint, theme, shell.look.drift, rect);
                    hits.push((Hit::Action(i), rect));
                    tx += 112.0 + 8.0;
                }
                y += 112.0 + 10.0;
            }
            if let Some(greeter) = &shell.greeter {
                let greeter = greeter.borrow();
                // The names of the sessions are the long ones.
                let first = ((inner - 8.0) * 0.38).round();
                for (left, wide, icon, name, several, hit) in [
                    (x, first, "lock", greeter.user(), greeter.several_users(), Hit::User),
                    (x + first + 8.0, inner - first - 8.0, "laptop_windows", greeter.session(), greeter.several_sessions(), Hit::Session),
                ] {
                    let rect = [left, y, wide, CHOICES];
                    let several = several && !auth.busy;
                    if several && self.at.is_some_and(|p| inside(rect, p)) {
                        paint.rect(rect, theme.hover(), RADIUS);
                    }
                    paint.centered(icon, Font::icons(20.0), [rect[0] + 10.0, y, 20.0, CHOICES], theme.accent);
                    let end = if several { 34.0 } else { 10.0 };
                    let letters = [rect[0] + 40.0, y, wide - 40.0 - end, CHOICES];
                    paint.with_clip(letters, |paint| paint.label(name, font, letters[0], y + (CHOICES - line) / 2.0, theme.text));
                    if several {
                        paint.centered("expand_more", Font::icons(20.0), [rect[0] + wide - 30.0, y, 20.0, CHOICES], theme.text_dim);
                        hits.push((hit, rect));
                    }
                }
                y += CHOICES + 10.0;
            }
            let message = if !auth.message.is_empty() {
                auth.message.clone()
            } else if shell.state.caps_lock {
                "Caps Lock is on".into()
            } else {
                String::new()
            };
            if !message.is_empty() {
                paint.centered(&message, font, [x, y, inner, 20.0], theme.error);
                y += 20.0 + 10.0;
            }
            let row = [x, y, inner, 40.0];
            let power = [row[0], row[1], 40.0, 40.0];
            let submit = [row[0] + row[2] - 40.0, row[1], 40.0, 40.0];
            let keys = [submit[0] - 48.0, row[1], 40.0, 40.0];
            if showing {
                paint.rect(keys, theme.hover(), RADIUS);
            }
            for (rect, icon, hit, enabled) in [
                (power, "power_settings_new", Hit::Power, true),
                (keys, "keyboard", Hit::Keyboard, true),
                (submit, if auth.busy { "hourglass_top" } else { "arrow_forward" }, Hit::Submit, !auth.buffer.is_empty() && !auth.busy),
            ] {
                let over = enabled && self.at.is_some_and(|p| inside(rect, p));
                if over {
                    paint.rect(rect, theme.hover(), RADIUS);
                }
                let ink = if enabled { theme.text } else { theme.dull() };
                paint.centered(icon, Font::icons(20.0), rect, ink);
                if enabled {
                    hits.push((hit, rect));
                }
            }
            let meter_room = row[2] - 3.0 * (40.0 + 12.0);
            let meter_w = (meter_room / 8.0).floor() * 8.0;
            let meter = [row[0] + 52.0 + (meter_room - meter_w) / 2.0, row[1] + 10.0, meter_w, 20.0];
            let part = (auth.buffer.len() as f32 * 8.0 / meter_w).min(1.0);
            Marks::new(theme, "code")
                .fill(if auth.message.is_empty() { theme.text } else { theme.error })
                .opacity(if auth.busy { 0.5 } else { 1.0 })
                .draw(paint, meter, |u| {
                    u.float(shell.look.drift).float(part).float(0.0).vec4(theme.accent);
                });
        });
        drop(auth);
        self.board_rect = None;
        self.board_busy = false;
        if showing {
            self.board_busy = self.board.draw_into(shell, paint, size, self.dt);
            self.board_rect = Some(self.board.panel());
        }
        self.hits = hits;
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        self.digits.free(renderer);
        crate::parts::Part::free(&mut self.player, renderer);
    }
}

/// The next user, or the next session, on the login screen.
fn choose(shell: &Shell, user: bool) {
    let mut auth = shell.auth.borrow_mut();
    let Some(greeter) = shell.greeter.as_ref().filter(|_| !auth.busy) else { return };
    let mut greeter = greeter.borrow_mut();
    if !user {
        greeter.next_session();
    } else if greeter.several_users() {
        greeter.next_user();
        // What was typed is the password of another one.
        auth.reset();
    }
}
