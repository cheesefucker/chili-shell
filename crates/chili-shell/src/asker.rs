//! The dialog of the polkit agent: above everything on the focused output, it asks for the
//! password that a program needs to do something in the name of root.

use std::{ffi::c_void, time::Instant};

use anyhow::Result;
use chili_gfx::{Output, Pass, Renderer, Scene, shaders};
use smithay_client_toolkit::{
    reexports::client::{QueueHandle, protocol::wl_surface::WlSurface},
    seat::pointer::{PointerEvent, PointerEventKind},
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer},
    },
};

use crate::{
    app::App,
    keyboard::Keyboard,
    parts::{host::pair, rule, words},
    shell::Shell,
    surface::Surface,
    system::{
        pam::Secret,
        polkit::{Ask, Request, Told},
    },
    ui::{
        input::{Input, Key, Keysym, LEFT, inside},
        marks::charge,
        motion::{Curve, Spring, Tween},
        paint::{Paint, Uniforms},
        text::{Font, Text},
        theme::{LETTERS, RADIUS, Theme},
    },
    views::{
        block::{Block, Edge},
        gate::{self, Face, Gate, Touch, head},
        wire::{self, Style, Wire},
    },
};

/// How wide the block is that tells what is asked for, and how far the gate is from it.
const WIDE: f32 = 460.0;
const SPAN: f32 = 56.0;
const GAP: f32 = 24.0;
/// The buttons under the request.
const FOOT: f32 = 64.0;
/// The facts between the message and the buttons.
const FACTS: f32 = 76.0;

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Cancel,
    Allow,
    Gate(Touch),
}

/// Where the request and the gate stand in this room, side by side or one over the other. `message` is
/// how tall the words of the request are.
fn arrange([w, h]: [f32; 2], message: f32) -> [[f32; 4]; 2] {
    let even = |v: f32| (v / 2.0).round() * 2.0;
    let need = even(gate::HEAD + 16.0 + message + 12.0 + FACTS + FOOT);
    let free = h - 2.0 * GAP;
    if w >= WIDE + SPAN + gate::WIDE + 2.0 * GAP {
        let gate_tall = if free >= gate::TALL { gate::TALL } else { gate::SHORT };
        let tall = need.max(gate_tall).min(free.max(gate_tall));
        let x = even((w - WIDE - SPAN - gate::WIDE) / 2.0);
        let y = even((h - tall) / 2.0).max(0.0);
        // The gate stays in the middle beside a long request.
        return [[x, y, WIDE, tall], [x + WIDE + SPAN, even(y + (tall - gate_tall) / 2.0), gate::WIDE, gate_tall]];
    }
    let across = WIDE.min(w - 2.0 * GAP);
    let gate_tall = if free >= need + GAP + gate::TALL { gate::TALL } else { gate::SHORT };
    let tall = need.min((free - GAP - gate_tall).max(gate::HEAD + FOOT));
    let x = even((w - across) / 2.0);
    let y = even((h - tall - GAP - gate_tall) / 2.0).max(0.0);
    let mine = gate::WIDE.min(across);
    [[x, y, across, tall], [even((w - mine) / 2.0), y + tall + GAP, mine, gate_tall]]
}

pub struct Asker {
    surface: Option<Surface>,
    /// The screen it is on.
    output: String,
    request: Option<Request>,
    secret: Secret,
    prompt: String,
    echo: bool,
    /// The helper waits for an answer.
    asking: bool,
    info: String,
    error: bool,
    failed: bool,
    /// When the last word was wrong.
    refused: Option<Instant>,
    gate: Gate,
    /// The request, and the gate.
    blocks: [Block; 2],
    tie: Wire,
    /// The dark lattice under them.
    canvas: Tween,
    /// It was answered, and the blocks go away.
    leaving: bool,
    shake: Spring,
    scene: Scene,
    last: Option<Instant>,
    pointer: Option<[f32; 2]>,
    pressed: Option<Hit>,
    hits: Vec<(Hit, [f32; 4])>,
    /// The keys of the screen are inside the dialog: it covers the others and has the focus.
    board: Keyboard,
    /// Whether they are wanted. If not chosen here, a tablet has them.
    keys: Option<bool>,
}

impl Asker {
    pub fn new() -> Self {
        Self {
            surface: None,
            output: String::new(),
            request: None,
            secret: Secret::default(),
            prompt: String::new(),
            echo: false,
            asking: false,
            info: String::new(),
            error: false,
            failed: false,
            refused: None,
            gate: Gate::new(),
            blocks: std::array::from_fn(|_| Block::new([0.0; 2], Edge::Bottom)),
            tie: Self::wire(),
            canvas: Tween::new(0.0, 0.22, Curve([0.33, 1.0, 0.68, 1.0])),
            leaving: false,
            shake: Spring::new(0.0, 900.0, 12.0).precision(0.05),
            scene: Scene::default(),
            last: None,
            pointer: None,
            pressed: None,
            hits: Vec::new(),
            board: Keyboard::embedded(),
            keys: None,
        }
    }

    fn wire() -> Wire {
        Wire::new("", "", Style { spread: true, neat: true, ..Style::default() })
    }

    pub fn owns(&self, wl: &WlSurface) -> bool {
        self.surface.as_ref().is_some_and(|s| s.is(wl))
    }

    /// It is on the screen.
    pub fn asks(&self) -> bool {
        self.surface.is_some()
    }

    /// Its surface, if it asks on this screen.
    pub fn on(&self, screen: &str) -> Option<&Surface> {
        self.surface.as_ref().filter(|_| self.output == screen)
    }

    pub fn surface_mut(&mut self, wl: &WlSurface) -> Option<&mut Surface> {
        self.surface.as_mut().filter(|s| s.is(wl))
    }

    pub fn configure(&mut self, wl: &WlSurface, size: (u32, u32)) {
        if let Some(surface) = self.surface_mut(wl) {
            surface.configure(size);
        }
    }

    pub fn wake(&mut self) {
        if let Some(surface) = &mut self.surface {
            surface.damage_all();
        }
    }

    fn submit(&mut self, shell: &Shell) {
        let Some(request) = &self.request else { return };
        if !self.asking {
            return;
        }
        self.asking = false;
        let secret = std::mem::take(&mut self.secret);
        let _ = shell.polkit.send(Ask::Respond(request.cookie.clone(), secret));
    }

    fn cancel(&mut self, shell: &Shell) {
        if let Some(request) = &self.request {
            let _ = shell.polkit.send(Ask::Cancel(request.cookie.clone()));
        }
    }

    pub fn told(app: &mut App, qh: &QueueHandle<App>, told: Told) {
        let asker = &mut app.asker;
        match told {
            Told::Registered(on) => app.shell.asks_passwords = on,
            Told::Begin(request) => {
                asker.request = Some(request);
                asker.secret.clear();
                asker.prompt.clear();
                asker.info.clear();
                asker.leaving = false;
                asker.refused = None;
                asker.failed = false;
                asker.asking = false;
                asker.echo = false;
                asker.keys = None;
                asker.gate = Gate::new();
                match &asker.surface {
                    // The one before is still on its way out.
                    Some(surface) => {
                        surface.layer().set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
                        surface.layer().commit();
                    }
                    None => Self::open(app, qh),
                }
            }
            Told::Prompt { cookie, text, echo } if asker.is(&cookie) => {
                asker.prompt = text;
                asker.echo = echo;
                asker.asking = true;
            }
            Told::Info { cookie, text, error } if asker.is(&cookie) => {
                asker.info = text;
                asker.error = error;
            }
            Told::Failed(cookie) if asker.is(&cookie) => {
                asker.failed = true;
                asker.refused = Some(Instant::now());
                asker.shake.kick(1000.0);
            }
            Told::Done { cookie, passed } if asker.is(&cookie) => {
                // What it asked stays to be read until the blocks are gone.
                asker.secret.clear();
                asker.asking = false;
                asker.leaving = true;
                asker.gate.set_open(passed);
                if let Some(surface) = &asker.surface {
                    surface.layer().set_keyboard_interactivity(KeyboardInteractivity::None);
                    surface.layer().commit();
                }
            }
            _ => {}
        }
        app.asker.wake();
    }

    fn is(&self, cookie: &str) -> bool {
        !self.leaving && self.request.as_ref().is_some_and(|r| r.cookie == cookie)
    }

    fn open(app: &mut App, qh: &QueueHandle<App>) {
        let focused = app.shell.focused_screen();
        let Some((output, name)) = app
            .screens
            .iter()
            .find(|s| s.name == focused)
            .or(app.screens.first())
            .map(|s| (s.output.clone(), s.name.clone()))
        else {
            return;
        };
        let wl = app.compositor.create_surface(qh);
        let layer = app.layers.create_layer_surface(qh, wl, Layer::Overlay, Some("chili-polkit"), Some(&output));
        layer.set_anchor(Anchor::all());
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.commit();
        app.asker.surface = Some(Surface::new(app, qh, layer));
        app.asker.output = name;
    }

    pub fn key(&mut self, shell: &Shell, key: &Key) {
        if self.leaving {
            return;
        }
        match key.sym {
            Keysym::Return | Keysym::KP_Enter => self.submit(shell),
            Keysym::Escape => self.cancel(shell),
            Keysym::BackSpace => {
                if key.ctrl {
                    self.secret.clear();
                } else {
                    self.secret.pop();
                }
            }
            _ => {
                if let Some(text) = &key.text
                    && !text.is_empty()
                    && self.asking
                {
                    self.secret.push_str(text);
                    self.failed = false;
                }
            }
        }
        self.wake();
    }

    /// What was typed on the keys of the screen.
    fn typed(&mut self, shell: &Shell) {
        for key in self.board.take_typed() {
            match key.as_str() {
                "Return" => self.submit(shell),
                "Escape" => self.cancel(shell),
                "BackSpace" => {
                    self.secret.pop();
                }
                other if self.asking && (other == "space" || other.chars().count() == 1) => {
                    self.secret.push_str(if other == "space" { " " } else { other });
                    self.failed = false;
                }
                _ => {}
            }
        }
        if self.board.take_hide() {
            self.keys = Some(false);
        }
    }

    pub fn pointer(&mut self, shell: &Shell, event: &PointerEvent) {
        let at = [event.position.0 as f32, event.position.1 as f32];
        let input = match event.kind {
            PointerEventKind::Leave { .. } => Input::Leave,
            PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => Input::Move(at),
            PointerEventKind::Press { button, .. } => Input::Press(button),
            PointerEventKind::Release { button, .. } => Input::Release(button),
            PointerEventKind::Axis { .. } => return,
        };
        match input {
            Input::Move(p) => self.pointer = Some(p),
            Input::Leave => self.pointer = None,
            _ => {}
        }
        if self.leaving {
            return;
        }
        let shown = self.keys.unwrap_or(shell.tablet());
        if shown && (self.board.pressed() || self.pointer.is_some_and(|p| inside(self.board.panel(), p))) {
            self.board.input(shell, input);
            self.typed(shell);
            self.wake();
            return;
        }
        let over = self.pointer.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(h, _)| *h);
        match input {
            Input::Press(LEFT) => self.pressed = over,
            Input::Release(LEFT) => {
                if self.pressed.take().is_some_and(|p| Some(p) == over) {
                    match over {
                        Some(Hit::Cancel) => self.cancel(shell),
                        Some(Hit::Allow | Hit::Gate(Touch::Submit)) => self.submit(shell),
                        Some(Hit::Gate(Touch::Keys)) => self.keys = Some(!shown),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        self.wake();
    }

    pub fn draw(&mut self, shell: &Shell, text: &mut Text, renderer: &mut Renderer, display: *mut c_void, qh: &QueueHandle<App>) {
        if let Err(error) = self.paint(shell, text, renderer, display, qh) {
            log::error!("cannot draw the polkit dialog: {error:#}");
        }
        if self.leaving && self.canvas.value <= 0.0 && self.blocks.iter().all(Block::gone) {
            self.leaving = false;
            self.request = None;
            self.tie = Self::wire();
            for block in &mut self.blocks {
                block.free(renderer);
            }
            if let Some(mut surface) = self.surface.take() {
                surface.destroy(renderer);
            }
        }
    }

    fn paint(&mut self, shell: &Shell, text: &mut Text, renderer: &mut Renderer, display: *mut c_void, qh: &QueueHandle<App>) -> Result<()> {
        let Some(surface) = self.surface.as_mut().filter(|s| s.ready()) else {
            return Ok(());
        };
        let now = Instant::now();
        let dt = self.last.map_or(1.0 / 60.0, |l| now.duration_since(l).as_secs_f32()).min(0.1);
        self.last = Some(now);
        let theme = &shell.theme;
        let size = [surface.width as f32, surface.height as f32];
        let [w, h] = size;
        let open = !self.leaving;
        let request = self.request.clone().unwrap_or_default();
        let shown = self.keys.unwrap_or(shell.tablet());
        let room = h - if shown { crate::keyboard::height(shell, size) } else { 0.0 };
        self.scene.clear();
        let mut hits = Vec::new();
        let mut passes = Vec::new();
        self.gate.feed(self.secret.len(), open && !self.asking && !self.prompt.is_empty() && !self.failed, self.refused);
        self.canvas.set(if open { 1.0 } else { 0.0 });
        let mut moving = self.shake.step(dt) | self.gate.update(dt) | self.canvas.step(dt);
        {
            let mut paint = Paint {
                scene: &mut self.scene,
                text,
                renderer,
                scale: surface.scale as f32,
                clip: None,
                origin: [0.0, 0.0],
            };
            let paint = &mut paint;
            if self.canvas.value > 0.0 {
                let mut u = Uniforms::new(self.canvas.value);
                u.vec2(size).vec4(theme.surface).vec4(theme.text_dim);
                paint.effect("grid", shaders::GRID_FRAG, [0.0, 0.0, w, h], &mut u, [None; 4]);
            }
            let across = WIDE.min(w - 2.0 * GAP) - 36.0;
            let message = paint.layout(&request.message, Font::mono(19.0), Some(across));
            let places = arrange([w, room], message.height);
            let middle = [places[1][0] + places[1][2] / 2.0, places[1][1] + places[1][3] / 2.0];
            for (i, (block, place)) in self.blocks.iter_mut().zip(places).enumerate() {
                block.home = [place[0], place[1]];
                block.size = [place[2], place[3]];
                block.area = size;
                block.source = Some(middle);
                block.delay = 0.07 * (1 - i) as f32;
                block.gaze = self.pointer;
                block.hovered = i == 1;
                block.set_open(shell, open);
                moving |= block.stir(shell, dt);
            }
            let shake = (self.shake.value / 2.0).round() * 2.0;
            let rects = [self.blocks[0].rect(), self.blocks[1].rect()];
            let within = |i: usize| self.pointer.map(|p| [p[0] - rects[i][0], p[1] - rects[i][1]]);

            let pressed = self.pressed;
            let ready = self.asking;
            let mut mine = Vec::new();
            let block = &mut self.blocks[0];
            let own = block.size;
            block.draw(shell, paint, &mut passes, |paint, _| {
                head(paint, theme, own[0], "shield_lock", "Authorize");
                let low = own[1] - FOOT;
                let words_low = low - FACTS;
                paint.with_clip([0.0, gate::HEAD + 1.0, own[0], (words_low - gate::HEAD - 1.0).max(0.0)], |paint| {
                    paint.draw_layout(&message, 18.0, gate::HEAD + 16.0, theme.text);
                });
                if words_low > gate::HEAD {
                    // The end of its name says more than the beginning.
                    let action = tail(paint, &request.action, own[0] - 36.0 - 70.0);
                    pair(paint, shell, "Action", &action, theme.accent, 18.0, words_low + 4.0, own[0] - 36.0);
                    pair(paint, shell, "As", &request.user, theme.text, 18.0, words_low + 36.0, own[0] - 36.0);
                }
                rule(paint, theme, 0.0, low, own[0], false);
                let half = (own[0] - 24.0 - 12.0) / 2.0;
                for (i, (hit, title, key)) in [(Hit::Cancel, "Cancel", "Esc"), (Hit::Allow, "Allow", "Enter")].into_iter().enumerate() {
                    let rect = [12.0 + i as f32 * (half + 12.0), low + 12.0, half, FOOT - 24.0];
                    let over = within(0).is_some_and(|p| inside(rect, p));
                    let main = hit == Hit::Allow;
                    choice(paint, theme, shell.look.drift, rect, [title, key], main && ready, over && (ready || !main), pressed == Some(hit));
                    mine.push((hit, rect));
                }
            });
            hits.extend(mine.drain(..).map(|(hit, r)| (hit, [r[0] + rects[0][0], r[1] + rects[0][1], r[2], r[3]])));

            let host = crate::system::host::name();
            let status = if !self.info.is_empty() {
                self.info.as_str()
            } else if self.failed {
                "Wrong password"
            } else if shell.state.caps_lock {
                "Caps Lock is on"
            } else {
                &host
            };
            let prompt = self.prompt.trim().trim_end_matches(':');
            let face = Face {
                title: "Identity",
                icon: "key",
                name: &request.user,
                several: false,
                status,
                wrong: self.error || self.failed || shell.state.caps_lock,
                hint: if prompt.is_empty() { "Password" } else { prompt },
                echo: self.echo.then(|| self.secret.as_str()),
                keys: shown,
                enabled: self.asking,
            };
            let gate = &self.gate;
            let block = &mut self.blocks[1];
            let own = block.size;
            paint.with_origin([shake, 0.0], |paint| {
                block.draw(shell, paint, &mut passes, |paint, _| {
                    mine.extend(gate.draw(shell, paint, own, &face, within(1)).into_iter().map(|(touch, rect)| (Hit::Gate(touch), rect)));
                });
            });
            hits.extend(mine.into_iter().map(|(hit, r)| (hit, [r[0] + rects[1][0], r[1] + rects[1][1], r[2], r[3]])));

            let [asks, takes] = &self.blocks;
            let come = self.tie.come(asks.started && takes.started, asks.settled() && takes.settled());
            let route = wire::path(asks.seen_rect(), takes.seen_rect(), self.tie.style);
            wire::draw(shell, paint, &route, theme.text_dim, come * asks.tube.warm.min(takes.tube.warm), None);
            moving |= self.tie.coming();
            if shown && open {
                moving |= self.board.draw_into(shell, paint, size, dt);
            }
        }
        self.hits = hits;
        passes.push(Pass {
            output: Output::Screen,
            size,
            origin: [0.0, 0.0],
            clear: Some([0.0; 4]),
            scene: std::mem::take(&mut self.scene),
        });
        let result = surface.present(renderer, display, qh, &mut passes);
        if let Some(last) = passes.last_mut() {
            self.scene = std::mem::take(&mut last.scene);
        }
        if moving {
            surface.damage_all();
        } else {
            self.last = None;
        }
        result
    }
}

/// The end of a text, if the whole of it does not fit.
fn tail(paint: &mut Paint, text: &str, room: f32) -> String {
    let font = Font::mono(19.0);
    let one = paint.measure("A", font)[0].max(1.0);
    let most = (room / one).floor().max(2.0) as usize;
    let count = text.chars().count();
    if count <= most {
        return text.to_owned();
    }
    let end: String = text.chars().skip(count + 1 - most).collect();
    // Without a piece of a word at the cut.
    let whole = end.find('.').map_or(end.as_str(), |at| &end[at + 1..]);
    format!("…{}", if whole.is_empty() { &end } else { whole })
}

/// A button with the key that does the same.
#[allow(clippy::too_many_arguments)]
fn choice(paint: &mut Paint, theme: &Theme, drift: f32, rect: [f32; 4], [title, key]: [&str; 2], main: bool, over: bool, pressed: bool) {
    let line = if over || main { theme.text } else { theme.edge() };
    paint.outline(rect, if over { theme.hover() } else { [0.0; 4] }, line, 1.0, RADIUS);
    if main || over && pressed {
        charge(paint, theme, drift, rect, RADIUS);
    }
    let y = rect[1] + (rect[3] - paint.measure("A", Font::mono(LETTERS))[1]) / 2.0;
    words(paint, title, LETTERS, rect[0] + 14.0, y, if main || over { theme.text } else { theme.dull() });
    let wide = crate::parts::words_width(paint, key, LETTERS);
    words(paint, key, LETTERS, rect[0] + rect[2] - 14.0 - wide, y, if main { theme.text } else { theme.text_dim });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_blocks_are_seen_everywhere() {
        for area in [[1920.0, 1080.0], [1920.0, 695.0], [1280.0, 330.0], [1080.0, 1920.0], [540.0, 960.0], [360.0, 460.0]] {
            for message in [20.0, 200.0, 2000.0] {
                let [a, b] = arrange(area, message);
                for r in [a, b] {
                    assert!(r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= area[0] && r[1] + r[3] <= area[1], "{r:?} in {area:?}");
                }
                assert!(a[0] + a[2] <= b[0] || a[1] + a[3] <= b[1]);
            }
        }
    }
}
