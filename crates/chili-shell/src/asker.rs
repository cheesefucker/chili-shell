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
    parts::{rule, words, words_width},
    shell::Shell,
    surface::Surface,
    system::{
        pam::Secret,
        polkit::{Ask, Request, Told},
    },
    ui::{
        input::{Input, Key, Keysym, LEFT, inside},
        motion::{Curve, Spring, Tween},
        paint::{Paint, Uniforms},
        text::{Font, Text},
        theme::{LETTERS, RADIUS},
    },
    views::{
        block::{Block, Edge},
        gate::{self, Face, Gate, Touch},
    },
};

const WIDE: f32 = 460.0;
const GAP: f32 = 24.0;
/// The words of the buttons under the line.
const FOOT: f32 = 48.0;

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Cancel,
    Allow,
    Gate(Touch),
}

/// Where the card stands in this room, if what is written on it is so tall.
fn arrange([w, h]: [f32; 2], words: f32) -> [f32; 4] {
    let even = |v: f32| (v / 2.0).round() * 2.0;
    let wide = WIDE.min(w - 2.0 * GAP);
    let tall = even(words + gate::TALL + FOOT).min(h - 16.0);
    [even((w - wide) / 2.0), even((h - tall) / 2.0), wide, tall]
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
    gate: Gate,
    card: Block,
    /// The dark lattice under them.
    canvas: Tween,
    /// It was answered, and the card goes away.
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
            gate: Gate::new(),
            card: Block::new([0.0; 2], Edge::Bottom),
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
                asker.shake.kick(1000.0);
            }
            Told::Done(cookie) if asker.is(&cookie) => {
                // What it asked stays to be read until the card is gone.
                asker.secret.clear();
                asker.asking = false;
                asker.leaving = true;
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
        if self.leaving && self.canvas.value <= 0.0 && self.card.gone() {
            self.leaving = false;
            self.request = None;
            self.card.free(renderer);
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
        let room = h - if shown { crate::keyboard::embedded_height(shell, size) } else { 0.0 };
        self.scene.clear();
        let mut hits = Vec::new();
        let mut passes = Vec::new();
        self.gate.feed(self.secret.len(), open && !self.asking && !self.prompt.is_empty() && !self.failed);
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
            let font = Font::mono(LETTERS);
            let across = WIDE.min(w - 2.0 * GAP) - 36.0;
            let message = paint.layout(&request.message, font, Some(across));
            let line = paint.measure("A", font)[1];
            let note = if !self.info.is_empty() {
                self.info.as_str()
            } else if self.failed {
                "Wrong password"
            } else {
                &request.action
            };
            let bad = self.error || self.failed;
            let above = 18.0 + message.height + 8.0 + line + 16.0;
            let place = arrange([w, room], above);
            self.card.home = [place[0], place[1]];
            self.card.size = [place[2], place[3]];
            self.card.area = size;
            self.card.source = Some([place[0] + place[2] / 2.0, place[1] + place[3] / 2.0 + GAP]);
            self.card.set_open(shell, open);
            moving |= self.card.stir(shell, dt);

            let rect = self.card.rect();
            let at = self.pointer.map(|p| [p[0] - rect[0], p[1] - rect[1]]);
            let prompt = self.prompt.trim().trim_end_matches(':');
            // It may be the password of somebody else, of root for one.
            let hint = match prompt {
                "" | "Password" => format!("Password of {}", request.user),
                other => other.to_owned(),
            };
            let face = Face {
                wrong: bad,
                hint: &hint,
                echo: self.echo.then(|| self.secret.as_str()),
                keys: shown,
                enabled: self.asking,
            };
            let (gate, own, ready) = (&self.gate, self.card.size, self.asking);
            let card = &mut self.card;
            let mut mine: Vec<(Hit, [f32; 4])> = Vec::new();
            paint.with_origin([(self.shake.value / 2.0).round() * 2.0, 0.0], |paint| {
                card.draw(shell, paint, &mut passes, |paint, _| {
                    let foot = own[1] - FOOT;
                    let field = foot - gate::TALL;
                    // Whatever a program says, the line and the buttons stay in sight.
                    paint.with_clip([0.0, 0.0, own[0], (field - line - 24.0).max(0.0)], |paint| {
                        paint.draw_layout(&message, 18.0, 18.0, theme.text);
                    });
                    let note = paint.elided(note, font, across);
                    paint.label(&note, font, 18.0, field - 16.0 - line, if bad { theme.error } else { theme.dull() });
                    rule(paint, theme, 0.0, field, own[0], false);
                    let touched = gate.draw(shell, paint, [0.0, field, own[0], gate::TALL], &face, at);
                    mine.extend(touched.into_iter().map(|(touch, rect)| (Hit::Gate(touch), rect)));
                    rule(paint, theme, 0.0, foot, own[0], false);
                    let half = own[0] / 2.0;
                    for (i, (hit, title, on)) in [(Hit::Cancel, "Cancel", true), (Hit::Allow, "Allow", ready)].into_iter().enumerate() {
                        let rect = [i as f32 * half + 6.0, foot + 6.0, half - 12.0, FOOT - 12.0];
                        let over = on && at.is_some_and(|p| inside(rect, p));
                        if over {
                            paint.rect(rect, theme.hover(), RADIUS);
                        }
                        let wide = words_width(paint, title, LETTERS);
                        let tone = if over || on && hit == Hit::Allow { theme.text } else { theme.dull() };
                        words(paint, title, LETTERS, rect[0] + (rect[2] - wide) / 2.0, rect[1] + (rect[3] - line) / 2.0, tone);
                        mine.push((hit, rect));
                    }
                });
            });
            hits.extend(mine.into_iter().map(|(hit, r)| (hit, [r[0] + rect[0], r[1] + rect[1], r[2], r[3]])));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_is_seen_everywhere() {
        for area in [[1920.0, 1080.0], [1920.0, 695.0], [1280.0, 330.0], [540.0, 960.0], [360.0, 300.0]] {
            for words in [60.0, 200.0, 2000.0] {
                let r = arrange(area, words);
                assert!(r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= area[0] && r[1] + r[3] <= area[1], "{r:?} in {area:?}");
                assert!(r[3] >= gate::TALL + FOOT);
            }
        }
    }
}
