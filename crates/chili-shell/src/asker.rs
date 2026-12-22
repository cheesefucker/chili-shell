//! The dialog of the polkit agent: above everything on the focused output, it asks for the
//! password that a program needs to do something in the name of root.

use std::{ffi::c_void, time::Instant};

use anyhow::Result;
use chili_gfx::{Output, Pass, Renderer, Scene};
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
    shell::Shell,
    surface::Surface,
    system::{
        pam::Secret,
        polkit::{Ask, Request, Told},
    },
    ui::{
        button::Button,
        field::Field,
        input::{Input, Key, Keysym, LEFT, inside},
        marks::Plate,
        motion::Spring,
        paint::Paint,
        text::{Font, Text},
        theme::{LETTERS, alpha},
    },
};

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Cancel,
    Allow,
    Field,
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
    field: Field,
    grow: Spring,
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
            field: Field::secret(),
            grow: Spring::new(0.0, 200.0, 15.0),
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

    fn mask(&mut self) {
        let shown = if self.echo { self.secret.as_str().to_owned() } else { "•".repeat(self.secret.len()) };
        self.field.secret = false;
        self.field.set(&shown);
        self.field.failed = self.failed;
    }

    fn submit(&mut self, shell: &Shell) {
        let Some(request) = &self.request else { return };
        if !self.asking {
            return;
        }
        self.asking = false;
        let secret = std::mem::take(&mut self.secret);
        let _ = shell.polkit.send(Ask::Respond(request.cookie.clone(), secret));
        self.mask();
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
                asker.failed = false;
                asker.asking = false;
                asker.echo = false;
                asker.keys = None;
                asker.grow = Spring::new(0.0, 200.0, 15.0);
                asker.mask();
                if asker.surface.is_none() {
                    Self::open(app, qh);
                }
            }
            Told::Prompt { cookie, text, echo } if asker.is(&cookie) => {
                asker.prompt = text;
                asker.echo = echo;
                asker.asking = true;
                asker.mask();
            }
            Told::Info { cookie, text, error } if asker.is(&cookie) => {
                asker.info = text;
                asker.error = error;
            }
            Told::Failed(cookie) if asker.is(&cookie) => {
                asker.failed = true;
                asker.shake.kick(1000.0);
                asker.mask();
            }
            Told::Done(cookie) if asker.is(&cookie) => {
                asker.request = None;
                asker.secret.clear();
                if let Some(mut surface) = asker.surface.take() {
                    surface.destroy(&mut app.renderer);
                }
            }
            _ => {}
        }
        app.asker.wake();
    }

    fn is(&self, cookie: &str) -> bool {
        self.request.as_ref().is_some_and(|r| r.cookie == cookie)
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
        self.mask();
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
        self.mask();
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
                        Some(Hit::Allow) => self.submit(shell),
                        Some(Hit::Field) => self.keys = Some(shell.tablet()),
                        None => {}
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
    }

    fn paint(&mut self, shell: &Shell, text: &mut Text, renderer: &mut Renderer, display: *mut c_void, qh: &QueueHandle<App>) -> Result<()> {
        let Some(surface) = self.surface.as_mut().filter(|s| s.ready()) else {
            return Ok(());
        };
        let now = Instant::now();
        let dt = self.last.map_or(1.0 / 60.0, |l| now.duration_since(l).as_secs_f32()).min(0.1);
        self.last = Some(now);
        self.grow.set(1.0);
        let mut moving = self.grow.step(dt) | self.shake.step(dt);
        let theme = &shell.theme;
        let size = [surface.width as f32, surface.height as f32];
        let [w, h] = size;
        self.scene.clear();
        let mut hits = Vec::new();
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
            let grown = self.grow.value.clamp(0.0, 1.0);
            paint.rect([0.0, 0.0, w, h], alpha(theme.surface, 0.6 * grown), 0.0);
            let request = self.request.clone().unwrap_or_default();
            let width = ((460.0_f32).min(w - 40.0) / 2.0).round() * 2.0;
            let inner = width - 32.0;
            let font = Font::mono(LETTERS);
            let message = paint.layout(&request.message, font, Some(inner));
            let who = paint.layout(&format!("{}\n{}", request.user, request.action), font, Some(inner));
            let line = paint.measure("A", font)[1];
            let note = if !self.info.is_empty() {
                self.info.clone()
            } else if self.failed {
                "Wrong password".to_owned()
            } else {
                String::new()
            };
            let note_layout = (!note.is_empty()).then(|| paint.layout(&note, font, Some(inner)));
            let tall = 18.0
                + message.height
                + 12.0
                + who.height
                + 12.0
                + 36.0
                + 12.0
                + line
                + note_layout.as_ref().map_or(0.0, |l| 12.0 + l.height)
                + 12.0
                + 36.0
                + 4.0
                + 16.0;
            let tall = (tall / 2.0).ceil() * 2.0;
            let x = (((w - width) / 2.0 + self.shake.value) / 2.0).round() * 2.0;
            let shown = self.keys.unwrap_or(shell.tablet());
            let room = h - if shown { crate::keyboard::height(shell, size) } else { 0.0 };
            let y = ((room - tall) / 4.0).round().max(4.0) * 2.0;
            let lift = (1.0 - grown) * 30.0;
            let panel = [x, y + lift, width, tall];
            Plate { bright: true, ..Plate::default() }.draw(paint, theme, shell.look.drift, panel);
            let left = x + 16.0;
            let mut top = panel[1] + 18.0;
            paint.draw_layout(&message, left, top, theme.text);
            top += message.height + 12.0;
            paint.draw_layout(&who, left, top, theme.text_dim);
            top += who.height + 12.0;
            let placeholder = if self.prompt.is_empty() { "" } else { self.prompt.trim() };
            self.field.draw(paint, theme, [left, top, inner, 36.0], 1.0, placeholder, self.asking);
            hits.push((Hit::Field, [left, top - 6.0, inner, 48.0]));
            top += 36.0 + 12.0;
            if shell.state.caps_lock {
                paint.centered("keyboard_capslock", Font::icons(20.0), [left, top, 22.0, line], theme.error);
                paint.label("Caps Lock is on", font, left + 30.0, top, theme.error);
            }
            let layout = &shell.hypr.layout;
            let lw = paint.measure(layout, font)[0];
            paint.label(layout, font, left + inner - lw, top, theme.text_dim);
            top += line;
            if let Some(layout) = &note_layout {
                top += 12.0;
                paint.draw_layout(layout, left, top, if self.error || self.failed { theme.error } else { theme.text_dim });
                top += layout.height;
            }
            top += 12.0;
            let half = (inner - 16.0) / 2.0;
            let over = self.pointer.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(h, _)| *h);
            for (i, (hit, words)) in [(Hit::Cancel, "Cancel"), (Hit::Allow, "Allow")].into_iter().enumerate() {
                let rect = [left + i as f32 * (half + 16.0), top, half, 36.0];
                let mut button = Button::words(words);
                button.active = hit == Hit::Allow;
                button.hovered = over == Some(hit);
                button.pressed = button.hovered && self.pressed == Some(hit);
                button.enabled = hit == Hit::Cancel || self.asking;
                button.draw(paint, theme, rect);
                hits.push((hit, rect));
            }
            if shown {
                moving |= self.board.draw_into(shell, paint, size, dt);
            }
        }
        self.hits = hits;
        let mut passes = vec![Pass {
            output: Output::Screen,
            size,
            origin: [0.0, 0.0],
            clear: Some([0.0; 4]),
            scene: std::mem::take(&mut self.scene),
        }];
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
