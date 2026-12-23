//! The lock screen of one output, and the login screen: blocks tied with wires, as on the dashboard,
//! around the gate that takes the password.

use std::time::{Duration, Instant};

use chili_gfx::{Pass, renderer::Renderer, shaders};

use super::{
    block::{Block, Edge},
    gate::{self, Face, Gate, Touch, head},
    wire::{self, Style, Wire},
};
use crate::{
    parts::{Part, clock::Clock, host::pair, player::Player, rule, scope, screen, words, words_width},
    shell::Shell,
    system::host,
    ui::{
        input::{Input, Key, Keysym, LEFT, inside},
        marks::charge,
        motion::{Curve, Spring, Tween},
        paint::{Paint, Uniforms},
        text::Font,
        theme::{LETTERS, RADIUS},
        tile::Tile,
    },
};

/// How long the gate stays open before what it guards is shown.
pub const OPENS: Duration = Duration::from_millis(300);
/// The blocks around the gate go a little earlier than the gate.
const LINGERS: f32 = 0.14;
/// Seconds an armed button waits for the second press.
const ARMED: f32 = 3.0;

const GAP: f32 = 24.0;
/// Between columns, where the wires are seen.
const SPAN: f32 = 56.0;
const CLOCK: [f32; 2] = [530.0, 222.0];
const PLAYER: [f32; 2] = [530.0, 342.0];
const POWER: f32 = gate::TALL - CLOCK[1] - GAP;
const SIDE: f32 = 375.0;
const STRIP: f32 = 52.0;
const ROW: f32 = 40.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Piece {
    Gate,
    Clock,
    Power,
    State,
    Sessions,
    Player,
}

const PIECES: [Piece; 6] = [Piece::Gate, Piece::Clock, Piece::Power, Piece::State, Piece::Sessions, Piece::Player];

impl Piece {
    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Gate(Touch),
    Action(usize),
    Session(usize),
    /// The one before, or the one after.
    Turn(bool),
}

const ACTIONS: [(&str, &str, &str); 3] = [
    ("suspend", "bedtime", "Sleep"),
    ("reboot", "restart_alt", "Restart"),
    ("poweroff", "power_settings_new", "Off"),
];

/// What there is to show.
#[derive(Debug, Clone, Copy)]
struct Wants {
    greets: bool,
    playing: bool,
}

#[derive(Debug, Default)]
struct Plan {
    places: Vec<(Piece, [f32; 4])>,
    ties: Vec<(Piece, Piece)>,
}

/// Puts the blocks into the room over the keys. The gate is always there; the others only where they fit.
fn arrange([w, h]: [f32; 2], wants: Wants) -> Plan {
    let even = |v: f32| (v / 2.0).round() * 2.0;
    let mut plan = Plan::default();
    let free = h - 2.0 * GAP;
    let tall = if free >= gate::TALL { gate::TALL } else { gate::SHORT };
    let wide = CLOCK[0] + gate::WIDE + 2.0 * SPAN + SIDE;
    if tall == gate::TALL && w >= wide + 2.0 * GAP {
        // Three columns that end together, lower than the middle: the picture is seen over them.
        let x = even((w - wide) / 2.0);
        let y = even(((h - tall) * 0.72).min(h - tall - GAP));
        let (middle, last) = (x + CLOCK[0] + SPAN, x + CLOCK[0] + gate::WIDE + 2.0 * SPAN);
        plan.places = vec![
            (Piece::Gate, [middle, y, gate::WIDE, tall]),
            (Piece::Clock, [x, y, CLOCK[0], CLOCK[1]]),
            (Piece::Power, [x, y + CLOCK[1] + GAP, CLOCK[0], POWER]),
        ];
        plan.ties = vec![(Piece::Clock, Piece::Gate), (Piece::Clock, Piece::Power)];
        if wants.greets {
            let rest = tall - STRIP - GAP;
            plan.places.push((Piece::Sessions, [last, y, SIDE, rest]));
            plan.places.push((Piece::State, [last, y + rest + GAP, SIDE, STRIP]));
            plan.ties.push((Piece::Gate, Piece::Sessions));
            plan.ties.push((Piece::Sessions, Piece::State));
        } else {
            plan.places.push((Piece::State, [last, y, SIDE, tall]));
            plan.ties.push((Piece::Gate, Piece::State));
        }
        let above = y - GAP - PLAYER[1];
        if wants.playing && above >= GAP {
            plan.places.push((Piece::Player, [last + SIDE - PLAYER[0], above, PLAYER[0], PLAYER[1]]));
            plan.ties.push((Piece::Player, if wants.greets { Piece::Sessions } else { Piece::State }));
        }
        return plan;
    }
    let pair = CLOCK[0] + SPAN + gate::WIDE;
    if tall == gate::TALL && w > h && w >= pair + 2.0 * GAP {
        // Two columns, with what is left in lines under them.
        let mut lines = Vec::new();
        let mut all = tall;
        for piece in [Some(Piece::Sessions).filter(|_| wants.greets), Some(Piece::State)].into_iter().flatten() {
            if all + GAP + STRIP <= free {
                all += GAP + STRIP;
                lines.push(piece);
            }
        }
        let x = even((w - pair) / 2.0);
        let y = even((h - all) * 0.55);
        plan.places = vec![
            (Piece::Gate, [x + CLOCK[0] + SPAN, y, gate::WIDE, tall]),
            (Piece::Clock, [x, y, CLOCK[0], CLOCK[1]]),
            (Piece::Power, [x, y + CLOCK[1] + GAP, CLOCK[0], POWER]),
        ];
        plan.ties = vec![(Piece::Clock, Piece::Gate), (Piece::Clock, Piece::Power)];
        let mut before = Piece::Gate;
        for (i, piece) in lines.into_iter().enumerate() {
            plan.places.push((piece, [x, y + tall + GAP + i as f32 * (GAP + STRIP), pair, STRIP]));
            plan.ties.push((before, piece));
            before = piece;
        }
        return plan;
    }
    // One column. What matters less comes only if there is still room.
    let across = CLOCK[0].min(w - 2.0 * GAP);
    let whole = across >= CLOCK[0];
    let mut left = free - tall;
    let mut chosen = vec![(Piece::Gate, tall)];
    for (piece, need, wanted) in [
        (Piece::Clock, CLOCK[1], whole),
        (Piece::Sessions, STRIP, wants.greets),
        (Piece::Power, POWER, true),
        (Piece::State, STRIP, true),
        (Piece::Player, PLAYER[1], wants.playing && whole),
    ] {
        if wanted && left >= need + GAP {
            left -= need + GAP;
            chosen.push((piece, need));
        }
    }
    let order = [Piece::Player, Piece::Clock, Piece::Gate, Piece::Sessions, Piece::Power, Piece::State];
    chosen.sort_by_key(|(piece, _)| order.iter().position(|one| one == piece));
    let all: f32 = chosen.iter().map(|(_, tall)| tall + GAP).sum::<f32>() - GAP;
    let mut y = even((h - all) / 2.0);
    let mut before = None;
    for (piece, need) in chosen {
        let mine = if piece == Piece::Gate { gate::WIDE.min(across) } else { across };
        plan.places.push((piece, [even((w - mine) / 2.0), y, mine, need]));
        y += need + GAP;
        if let Some(before) = before.replace(piece) {
            plan.ties.push((before, piece));
        }
    }
    plan
}

pub struct LockView {
    gate: Gate,
    blocks: [Block; 6],
    ties: Vec<(Piece, Piece, Wire)>,
    clock: Clock,
    player: Player,
    /// The dark lattice between the picture and the blocks.
    canvas: Tween,
    shake: Spring,
    shaken: Option<Instant>,
    /// Since when it goes away.
    leaving: Option<Instant>,
    armed: Option<(usize, Instant)>,
    at: Option<[f32; 2]>,
    pressed: Option<Hit>,
    hits: Vec<(Hit, [f32; 4])>,
    size: [f32; 2],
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
            blocks: std::array::from_fn(|_| Block::new([0.0; 2], Edge::Bottom)),
            ties: Vec::new(),
            clock: Clock::new(),
            player: Player::new(),
            canvas: Tween::new(0.0, 0.28, Curve([0.33, 1.0, 0.68, 1.0])),
            shake: Spring::new(0.0, 900.0, 12.0).precision(0.05),
            shaken: None,
            leaving: None,
            armed: None,
            at: None,
            pressed: None,
            hits: Vec::new(),
            size: [0.0; 2],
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

    /// The gate opens, and everything goes. It can be shut again before it is gone.
    pub fn leave(&mut self, leaves: bool) {
        self.leaving = leaves.then(Instant::now);
        self.gate.set_open(leaves);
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

    pub fn update(&mut self, shell: &Shell, size: [f32; 2], dt: f32) -> bool {
        self.dt = dt;
        self.size = size;
        self.typed(shell);
        {
            let auth = shell.auth.borrow();
            self.gate.feed(auth.buffer.len(), auth.busy, auth.failed_at);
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
        let left = self.leaving.map(|at| at.elapsed().as_secs_f32());
        self.canvas.set(if left.is_some() { 0.0 } else { 1.0 });
        let mut busy = self.canvas.step(dt) | self.shake.step(dt) | self.gate.update(dt) | self.board_busy | left.is_some();
        let keys = if self.showing(shell) { crate::keyboard::height(shell, size) } else { 0.0 };
        let wants = Wants {
            greets: shell.greeter.is_some(),
            playing: shell.players.borrow().active().is_some(),
        };
        let plan = arrange([size[0], size[1] - keys], wants);
        let middle = plan.places.iter().find(|(piece, _)| *piece == Piece::Gate).map_or([0.0; 2], |(_, r)| [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0]);
        for piece in PIECES {
            let place = plan.places.iter().find(|(one, _)| *one == piece).map(|(_, rect)| *rect);
            let block = &mut self.blocks[piece.index()];
            if let Some(rect) = place {
                block.home = [rect[0], rect[1]];
                block.size = [rect[2], rect[3]];
            }
            block.area = size;
            // The gate comes first, and the others jump out of it.
            block.source = Some(middle);
            block.delay = if piece == Piece::Gate { 0.0 } else { 0.05 + 0.035 * piece.index() as f32 };
            block.gaze = self.at;
            block.hovered = piece == Piece::Gate;
            let stays = left.is_none_or(|left| piece == Piece::Gate && left < LINGERS);
            block.set_open(shell, place.is_some() && stays);
            busy |= block.stir(shell, dt);
        }
        if self.blocks[Piece::Clock.index()].started {
            busy |= self.clock.update(shell, dt);
        }
        if self.blocks[Piece::Player.index()].started {
            busy |= self.player.update(shell, dt);
        }
        for (from, to, tie) in &mut self.ties {
            tie.leaving = !plan.ties.contains(&(*from, *to));
        }
        self.ties.retain(|(_, _, tie)| !tie.leaving || !tie.gone());
        for (from, to) in plan.ties {
            if !self.ties.iter().any(|(a, b, _)| (*a, *b) == (from, to)) {
                let style = Style { spread: true, neat: true, ..Style::default() };
                self.ties.push((from, to, Wire::new("", "", style)));
            }
        }
        busy | self.ties.iter().any(|(_, _, tie)| tie.coming())
    }

    fn press(&mut self, shell: &Shell, hit: Hit) {
        if !matches!(hit, Hit::Action(_)) {
            self.armed = None;
        }
        match hit {
            Hit::Gate(Touch::Submit) => shell.enter(),
            Hit::Gate(Touch::Keys) => self.keyboard = Some(!self.showing(shell)),
            Hit::Gate(Touch::Before) => choose(shell, Choice::User { back: true }),
            Hit::Gate(Touch::After) => choose(shell, Choice::User { back: false }),
            Hit::Session(i) => choose(shell, Choice::Session(i)),
            Hit::Turn(back) => choose(shell, Choice::Turn { back }),
            Hit::Action(i) => {
                let (verb, _, _) = ACTIONS[i];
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
        if self.leaving.is_some() {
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
        let player = &self.blocks[Piece::Player.index()];
        if player.started {
            let rect = player.rect();
            let inner = match input {
                Input::Move([x, y]) => Input::Move([x - rect[0], y - rect[1]]),
                other => other,
            };
            let over = self.at.is_some_and(|p| inside(rect, p)) || matches!(input, Input::Move(p) if inside(rect, p));
            if over && self.player.input(shell, inner) && !matches!(input, Input::Move(_)) {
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
        if self.leaving.is_some() {
            return false;
        }
        self.armed = None;
        match key.sym {
            Keysym::Return | Keysym::KP_Enter => {
                shell.enter();
                return true;
            }
            Keysym::Tab if shell.greeter.is_some() => {
                choose(shell, Choice::Turn { back: false });
                return true;
            }
            Keysym::ISO_Left_Tab if shell.greeter.is_some() => {
                choose(shell, Choice::User { back: false });
                return true;
            }
            Keysym::Up | Keysym::Down if shell.greeter.is_some() => {
                choose(shell, Choice::Turn { back: key.sym == Keysym::Up });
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
        if self.canvas.value > 0.0 {
            let mut u = Uniforms::new(self.canvas.value);
            u.vec2(size).vec4(theme.surface).vec4(theme.text_dim);
            paint.effect("grid", shaders::GRID_FRAG, [0.0, 0.0, w, h], &mut u, [None; 4]);
        }
        let edge = shell.thickness();
        super::frame::border(shell, paint, [edge, edge, w - edge, h - edge], size);

        let shake = (self.shake.value / 2.0).round() * 2.0;
        let showing = self.showing(shell);
        let at = self.at;
        let armed = self.armed.map(|a| a.0);
        let mut hits = Vec::new();
        for piece in PIECES {
            let i = piece.index();
            let rect = self.blocks[i].rect();
            let within = at.map(|p| [p[0] - rect[0], p[1] - rect[1]]);
            let size = self.blocks[i].size;
            let mut mine: Vec<(Hit, [f32; 4])> = Vec::new();
            let (gate, clock, player) = (&self.gate, &mut self.clock, &mut self.player);
            paint.with_origin([if piece == Piece::Gate { shake } else { 0.0 }, 0.0], |paint| {
                self.blocks[i].draw(shell, paint, passes, |paint, passes| match piece {
                    Piece::Gate => mine.extend(draw_gate(shell, gate, paint, size, within, showing)),
                    Piece::Clock => clock.draw(shell, paint, passes, size),
                    Piece::Player => player.draw(shell, paint, passes, size),
                    Piece::Power => draw_power(shell, paint, size, within, armed, &mut mine),
                    Piece::State if size[1] <= STRIP => draw_strip(shell, paint, size),
                    Piece::State => draw_state(shell, paint, size),
                    Piece::Sessions => draw_sessions(shell, paint, size, within, &mut mine),
                });
            });
            if self.blocks[i].started {
                hits.extend(mine.into_iter().map(|(hit, r)| (hit, [r[0] + rect[0], r[1] + rect[1], r[2], r[3]])));
            }
        }
        self.hits = hits;

        for (from, to, tie) in &mut self.ties {
            let (a, b) = (&self.blocks[from.index()], &self.blocks[to.index()]);
            let come = tie.come(a.started && b.started, a.settled() && b.settled());
            let tone = if shell.auth.borrow().busy { theme.accent } else { theme.text_dim };
            let route = wire::path(a.seen_rect(), b.seen_rect(), tie.style);
            wire::draw(shell, paint, &route, tone, come * a.tube.warm.min(b.tube.warm), None);
        }

        self.board_rect = None;
        self.board_busy = false;
        if showing {
            self.board_busy = self.board.draw_into(shell, paint, size, self.dt);
            self.board_rect = Some(self.board.panel());
        }
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        for block in &mut self.blocks {
            block.free(renderer);
        }
        self.clock.free(renderer);
        self.player.free(renderer);
    }
}

fn draw_gate(shell: &Shell, gate: &Gate, paint: &mut Paint, size: [f32; 2], at: Option<[f32; 2]>, keys: bool) -> Vec<(Hit, [f32; 4])> {
    let auth = shell.auth.borrow();
    let greeter = shell.greeter.as_ref().map(|g| g.borrow());
    let name = match &greeter {
        Some(greeter) => greeter.user().to_owned(),
        None => std::env::var("USER").unwrap_or_default(),
    };
    let calm = if auth.busy { "Checking".to_owned() } else { host::name() };
    let status = if !auth.message.is_empty() {
        auth.message.as_str()
    } else if shell.state.caps_lock {
        "Caps Lock is on"
    } else {
        &calm
    };
    let face = Face {
        title: if greeter.is_some() { "Login" } else { "Locked" },
        icon: "lock",
        name: &name,
        several: greeter.as_ref().is_some_and(|g| g.several_users()) && !auth.busy,
        status,
        wrong: !auth.message.is_empty() || shell.state.caps_lock,
        hint: if greeter.is_none() && shell.config.lock.fingerprint { "Password or finger" } else { "Password" },
        echo: None,
        keys,
        enabled: true,
    };
    gate.draw(shell, paint, size, &face, at).into_iter().map(|(touch, rect)| (Hit::Gate(touch), rect)).collect()
}

fn draw_power(shell: &Shell, paint: &mut Paint, [w, h]: [f32; 2], at: Option<[f32; 2]>, armed: Option<usize>, hits: &mut Vec<(Hit, [f32; 4])>) {
    let theme = &shell.theme;
    let wide = (w - 24.0 - 16.0) / 3.0;
    for (i, (_, icon, title)) in ACTIONS.iter().enumerate() {
        let rect = [12.0 + i as f32 * (wide + 8.0), 12.0, wide, h - 24.0];
        let sure = armed == Some(i);
        Tile {
            icon,
            title: if sure { "Again" } else { title },
            active: sure,
            hovered: at.is_some_and(|p| inside(rect, p)),
            paged: false,
            tone: sure.then_some(theme.error),
        }
        .draw(paint, theme, shell.look.drift, rect);
        hits.push((Hit::Action(i), rect));
    }
}

/// The state of the computer in one line.
fn draw_strip(shell: &Shell, paint: &mut Paint, [w, h]: [f32; 2]) {
    let theme = &shell.theme;
    let system = &shell.system;
    let top = (h - paint.measure("A", Font::mono(LETTERS))[1]) / 2.0;
    let mut x = 16.0;
    if let Some(battery) = &system.battery {
        let tone = if system.battery_low() { theme.error } else { theme.text };
        paint.centered(&system.battery_icon(), Font::icons(20.0), [x, 0.0, 20.0, h], tone);
        x += 28.0 + words(paint, &format!("{}%", battery.percent), LETTERS, x + 28.0, top, tone)[0] + 22.0;
    }
    paint.centered(system.network_icon(), Font::icons(20.0), [x, 0.0, 20.0, h], theme.text);
    let mut right = w - 18.0;
    let count = shell.notes.borrow().list.len();
    if count > 0 {
        let count = count.to_string();
        right -= words_width(paint, &count, LETTERS);
        words(paint, &count, LETTERS, right, top, theme.accent);
        right -= 28.0;
        paint.centered("notifications", Font::icons(20.0), [right, 0.0, 20.0, h], theme.text);
        right -= 12.0;
    }
    let name = paint.elided(&network(shell).to_uppercase(), Font::mono(LETTERS), (right - x - 28.0).max(0.0));
    paint.label(&name, Font::mono(LETTERS), x + 28.0, top, theme.dull());
}

fn network(shell: &Shell) -> String {
    let name = shell.system.network_name();
    if name.is_empty() { "Offline".into() } else { name }
}

/// The battery over a list of facts.
fn draw_state(shell: &Shell, paint: &mut Paint, [w, h]: [f32; 2]) {
    let theme = &shell.theme;
    let system = &shell.system;
    let mut y = 0.0;
    if let Some(battery) = &system.battery {
        let tone = if system.battery_low() { theme.error } else { theme.text };
        words(paint, &format!("{}%", battery.percent), 46.0, 18.0, 14.0, tone);
        let full = system.charging() && battery.rate.abs() < 0.5;
        let state = if full { "Plugged in" } else if system.charging() { "Charging" } else { "On battery" };
        words(paint, state, LETTERS, 18.0, 82.0, if system.battery_low() { theme.error } else { theme.text_dim });
        let inner = screen(paint, theme, [168.0, 18.0, w - 168.0 - 18.0, 84.0]);
        scope(paint, theme, inner, shell.look.drift, 2.0, battery.percent as f32 / 100.0, &[], tone);
        y = 120.0;
        rule(paint, theme, 0.0, y, w, false);
    }
    let count = shell.notes.borrow().list.len();
    let facts = [
        ("Network", network(shell), theme.text),
        ("Notes", if count == 0 { "None".into() } else { count.to_string() }, if count == 0 { theme.text } else { theme.accent }),
        ("Up for", host::span(host::uptime()), theme.text),
        ("Linux", host::kernel(), theme.text),
    ];
    let step = ((h - y - 20.0) / facts.len() as f32).min(48.0);
    let first = y + (h - y - step * facts.len() as f32) / 2.0 + (step - 30.0) / 2.0;
    for (i, (title, text, tone)) in facts.iter().enumerate() {
        pair(paint, shell, title, text, *tone, 18.0, (first + i as f32 * step).round(), w - 36.0);
    }
}

/// What to log into: a list, or only the chosen one where there is a single line.
fn draw_sessions(shell: &Shell, paint: &mut Paint, [w, h]: [f32; 2], at: Option<[f32; 2]>, hits: &mut Vec<(Hit, [f32; 4])>) {
    let theme = &shell.theme;
    let Some(greeter) = &shell.greeter else { return };
    let greeter = greeter.borrow();
    let line = paint.measure("A", Font::mono(LETTERS))[1];
    let over = |rect: [f32; 4]| at.is_some_and(|p| inside(rect, p));
    let names = greeter.sessions();
    if h <= STRIP {
        paint.centered("laptop_windows", Font::icons(20.0), [16.0, 0.0, 20.0, h], theme.accent);
        words(paint, "Session", LETTERS, 46.0, (h - line) / 2.0, theme.dull());
        let mut right = w - 12.0;
        if names.len() > 1 {
            for (icon, back, x) in [("chevron_right", false, w - 44.0), ("chevron_left", true, w - 80.0)] {
                let rect = [x, 8.0, 34.0, h - 16.0];
                if over(rect) {
                    paint.rect(rect, theme.hover(), RADIUS);
                }
                paint.centered(icon, Font::icons(20.0), rect, if over(rect) { theme.text } else { theme.dull() });
                hits.push((Hit::Turn(back), rect));
            }
            right = w - 90.0;
        }
        let name = paint.elided(&greeter.session().to_uppercase(), Font::mono(LETTERS), right - 130.0);
        let wide = paint.measure(&name, Font::mono(LETTERS))[0];
        paint.label(&name, Font::mono(LETTERS), right - wide, (h - line) / 2.0, theme.text);
        return;
    }
    head(paint, theme, w, "laptop_windows", "Session");
    if names.is_empty() {
        paint.centered("NO SESSIONS", Font::mono(LETTERS), [0.0, gate::HEAD, w, h - gate::HEAD], theme.error);
        return;
    }
    let most = ((h - gate::HEAD - 12.0) / ROW).floor().max(1.0) as usize;
    let first = (greeter.current_session() + 1).saturating_sub(most);
    for (row, (i, name)) in names.iter().enumerate().skip(first).take(most).enumerate() {
        let rect = [6.0, gate::HEAD + 6.0 + row as f32 * ROW, w - 12.0, ROW];
        let chosen = i == greeter.current_session();
        if chosen {
            charge(paint, theme, shell.look.drift, rect, RADIUS);
        }
        let ink = if chosen || over(rect) { theme.text } else { theme.dull() };
        let name = paint.elided(&name.to_uppercase(), Font::mono(LETTERS), rect[2] - 28.0);
        paint.label(&name, Font::mono(LETTERS), rect[0] + 14.0, rect[1] + (ROW - line) / 2.0, ink);
        hits.push((Hit::Session(i), rect));
    }
}

enum Choice {
    User { back: bool },
    Session(usize),
    Turn { back: bool },
}

/// Another user or session, on the login screen.
fn choose(shell: &Shell, choice: Choice) {
    let mut auth = shell.auth.borrow_mut();
    let Some(greeter) = shell.greeter.as_ref().filter(|_| !auth.busy) else { return };
    let mut greeter = greeter.borrow_mut();
    match choice {
        Choice::Session(index) => greeter.pick_session(index),
        Choice::Turn { back } => greeter.turn_session(back),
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

    fn check(area: [f32; 2], wants: Wants) -> Vec<Piece> {
        let plan = arrange(area, wants);
        for (i, (piece, a)) in plan.places.iter().enumerate() {
            assert!(a[0] >= 0.0 && a[1] >= 0.0 && a[0] + a[2] <= area[0] && a[1] + a[3] <= area[1], "{piece:?} is outside of {area:?}: {a:?}");
            for (other, b) in &plan.places[i + 1..] {
                let apart = a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0] || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1];
                assert!(apart, "{piece:?} lies on {other:?} in {area:?}");
            }
        }
        let pieces: Vec<Piece> = plan.places.iter().map(|p| p.0).collect();
        assert!(plan.ties.iter().all(|(a, b)| pieces.contains(a) && pieces.contains(b)));
        assert!(pieces.contains(&Piece::Gate));
        pieces
    }

    #[test]
    fn the_blocks_fit_on_every_screen() {
        for area in [[1920.0, 1080.0], [1920.0, 695.0], [1536.0, 864.0], [1536.0, 480.0], [1280.0, 720.0], [1280.0, 330.0], [1080.0, 1920.0], [1080.0, 1300.0], [540.0, 960.0], [360.0, 500.0], [3840.0, 2160.0]] {
            for greets in [false, true] {
                for playing in [false, true] {
                    check(area, Wants { greets, playing });
                }
            }
        }
    }

    #[test]
    fn a_large_screen_has_everything() {
        assert_eq!(check([1920.0, 1080.0], Wants { greets: false, playing: true }).len(), 5);
        assert_eq!(check([1920.0, 1080.0], Wants { greets: true, playing: false }).len(), 5);
        assert_eq!(check([1080.0, 1920.0], Wants { greets: true, playing: true }).len(), 6);
    }
}
