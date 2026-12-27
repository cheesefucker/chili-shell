//! The way of the hands to another computer: the edge of the screen behind which it stands, and the
//! sheet that this screen is while its pen draws there.

use std::{
    ffi::c_void,
    time::{Duration, Instant},
};

use anyhow::Result;
use chili_gfx::{Output, Pass, Renderer, Scene, shaders};
use chili_ipc::{
    Request,
    link::{LinkAsk, Side},
};
use smithay_client_toolkit::{
    reexports::client::{Proxy, QueueHandle, protocol::wl_surface::WlSurface},
    seat::pointer::{PointerEvent, PointerEventKind},
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer},
    },
};

use chili_services::link::steer::{STOP, STOP_HOLD as HOLD};

use crate::{
    app::App,
    parts::{meter, words, words_width},
    shell::Shell,
    surface::Surface,
    system::hyprland::{self, Do},
    ui::{
        input::{LEFT, inside},
        paint::{Paint, Uniforms},
        text::{Font, Text},
        theme::{LETTERS, RADIUS},
    },
};

/// The pointer that did not get over an edge tries it again after this time, while it is pushed. The
/// compositor does not tell of a push straight at the edge, so it does so by itself for some times.
const AGAIN: Duration = Duration::from_millis(300);
const TIMES: u8 = 5;
/// So near to the edge of the lock or of a panel the pointer is at it.
const TOUCHES: f32 = 1.5;
/// So far from the edge it comes in.
const INSIDE: f32 = 24.0;

/// The edge of a screen, behind which another computer stands.
struct Strip {
    id: String,
    side: Side,
    output: String,
    surface: Surface,
    layer: Layer,
    here: Option<Here>,
    /// With a button held something is done here, and not on the other side.
    pressed: bool,
}

/// The pointer is at the edge.
struct Here {
    /// At this part of it.
    part: f32,
    /// It wants to go over then.
    wants: Option<Instant>,
    asked: Option<Instant>,
    tries: u8,
}

impl Strip {
    /// What the pointer does at this part of the edge, or away from it.
    fn touched(&mut self, kind: &PointerEventKind, part: Option<f32>, rests: bool, settles: Option<Instant>) {
        self.pressed = match kind {
            PointerEventKind::Press { .. } => true,
            PointerEventKind::Enter { .. } | PointerEventKind::Leave { .. } | PointerEventKind::Release { .. } => false,
            _ => self.pressed,
        };
        let now = Instant::now();
        match (kind, part) {
            (PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. }, Some(part)) if !rests && !self.pressed => match &mut self.here {
                Some(here) => here.moved(part, now),
                // One that is put away from the edge in a moment leaves it before it may go.
                None => self.here = Some(Here { part, wants: Some(settles.unwrap_or(now)), asked: None, tries: 0 }),
            },
            (PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. }, None) => self.here = None,
            (PointerEventKind::Leave { .. } | PointerEventKind::Press { .. }, _) => self.here = None,
            _ => {}
        }
    }
}

impl Here {
    fn moved(&mut self, part: f32, now: Instant) {
        self.part = part;
        self.tries = 0;
        if self.wants.is_none() {
            self.wants = Some(self.asked.map_or(now, |at| (at + AGAIN).max(now)));
        }
    }

    /// Whether it is to go over now.
    fn goes(&mut self, now: Instant) -> bool {
        if self.wants.is_none_or(|at| at > now) {
            return false;
        }
        self.tries += 1;
        self.asked = Some(now);
        self.wants = (self.tries < TIMES).then_some(now + AGAIN);
        true
    }
}

#[derive(Default)]
struct Sheet {
    surface: Option<Surface>,
    /// The screen it is on.
    output: String,
    scene: Scene,
    pointer: Option<[f32; 2]>,
    button: [f32; 4],
    held: Option<Instant>,
    /// The same, when the finger is seen only by the link.
    felt: Option<Instant>,
}

#[derive(Default)]
pub struct Edges {
    strips: Vec<Strip>,
    sheet: Sheet,
    /// When a guest was last at the edge of the lock.
    knocked: Option<Instant>,
    pub crossing: crate::crossing::Crossing,
    pub rim: crate::rim::Rim,
}

fn along(side: Side) -> usize {
    if matches!(side, Side::Left | Side::Right) { 1 } else { 0 }
}

/// The last of these rectangles on this side, by its number.
fn outermost(rects: &[[f32; 4]], side: Side) -> Option<usize> {
    let far = |r: &[f32; 4]| match side {
        Side::Left => -r[0],
        Side::Right => r[0] + r[2],
        Side::Above => -r[1],
        Side::Below => r[1] + r[3],
    };
    // Of some at the same distance the first one.
    (0..rects.len()).rev().max_by(|a, b| far(&rects[*a]).total_cmp(&far(&rects[*b])))
}

/// The part of this edge the pointer is at, if it is.
fn at_edge(at: [f32; 2], size: [f32; 2], side: Side) -> Option<f32> {
    let i = along(side);
    let far = match side {
        Side::Left | Side::Above => at[1 - i],
        Side::Right | Side::Below => size[1 - i] - at[1 - i],
    };
    (far <= TOUCHES).then(|| (at[i] / size[i].max(1.0)).clamp(0.0, 1.0))
}

/// Where the pointer comes in over the edge.
fn entrance([x, y, w, h]: [f32; 4], side: Side, part: f32) -> [f32; 2] {
    let along = |from: f32, long: f32| from + (long * part).clamp(INSIDE, long - INSIDE);
    match side {
        Side::Left => [x + INSIDE, along(y, h)],
        Side::Right => [x + w - INSIDE, along(y, h)],
        Side::Above => [along(x, w), y + INSIDE],
        Side::Below => [along(x, w), y + h - INSIDE],
    }
}

/// The screens as they lie beside each other.
pub fn places(app: &App) -> Vec<(String, [f32; 4])> {
    let monitors = &app.shell.hypr.monitors;
    let of = |m: &hyprland::Monitor| {
        let size = app.screens.iter().find(|s| s.name == m.name)?.size();
        (size[0] > 0.0).then(|| (m.name.clone(), [m.x as f32, m.y as f32, size[0], size[1]]))
    };
    monitors.iter().filter_map(of).collect()
}

pub fn outer(app: &App, side: Side) -> Option<(String, [f32; 4])> {
    let places = places(app);
    let rects: Vec<[f32; 4]> = places.iter().map(|p| p.1).collect();
    outermost(&rects, side).map(|i| places[i].clone())
}

/// The screen from which the pointer goes over this side to another computer.
pub fn passes(app: &App, side: Side) -> Option<String> {
    let free = !app.locker.active && app.shell.greeter.is_none();
    let there = app.shell.links.machines.iter().any(|m| m.paired && m.online && m.open && m.side == Some(side));
    if free && there { outer(app, side).map(|(output, _)| output) } else { None }
}

impl Edges {
    /// The pointer of another computer comes in, or the own one comes back.
    /// Returns where it is then.
    pub fn enter(app: &App, side: Side, part: f32) -> Option<[f32; 2]> {
        let (_, rect) = outer(app, side)?;
        let at = entrance(rect, side, part);
        hyprland::run(Do::Point(at.map(|v| v.round() as i32)));
        Some(at)
    }

    pub fn owns(&self, wl: &WlSurface) -> bool {
        self.sheet.surface.as_ref().is_some_and(|s| s.is(wl)) || self.strips.iter().any(|s| s.surface.is(wl)) || self.crossing.owns(wl) || self.rim.owns(wl)
    }

    /// The sheet, if it is on this screen.
    pub fn on(&self, screen: &str) -> Option<&Surface> {
        self.sheet.surface.as_ref().filter(|_| self.sheet.output == screen)
    }

    pub fn surface_mut(&mut self, wl: &WlSurface) -> Option<&mut Surface> {
        self.strips.iter_mut().map(|s| &mut s.surface).chain(self.sheet.surface.as_mut()).find(|s| s.is(wl)).or_else(|| self.crossing.surface_mut(wl)).or_else(|| self.rim.surface_mut(wl))
    }

    pub fn configure(app: &mut App, wl: &WlSurface, size: (u32, u32)) {
        if let Some(surface) = app.edges.surface_mut(wl) {
            surface.configure(size);
        }
        if app.edges.strips.iter().any(|s| s.surface.is(wl)) {
            wl.attach(Some(&app.blank), 0, 0);
            wl.damage(0, 0, i32::MAX, i32::MAX);
            wl.commit();
        }
        if app.edges.crossing.veils(wl) {
            wl.attach(Some(&app.blank), 0, 0);
            wl.damage(0, 0, i32::MAX, i32::MAX);
            wl.commit();
            // The compositor has to know of it before it looks what is under the pointer.
            if let Some(backend) = wl.backend().upgrade() {
                let _ = backend.flush();
            }
            hyprland::run(Do::Stir);
        }
    }

    /// The compositor has taken a surface away.
    pub fn closed(&mut self, wl: &WlSurface, renderer: &mut Renderer) {
        self.crossing.closed(wl, renderer);
        self.rim.closed(wl, renderer);
        self.strips.extract_if(.., |s| s.surface.is(wl)).for_each(|mut s| s.surface.destroy(renderer));
        if let Some(mut surface) = self.sheet.surface.take_if(|s| s.is(wl)) {
            surface.destroy(renderer);
        }
    }

    /// Makes the surfaces that are wanted now, and goes over an edge when it is time.
    pub fn sync(app: &mut App, qh: &QueueHandle<App>) {
        crate::crossing::Crossing::sync(app, qh);
        crate::rim::Rim::sync(app, qh);
        let free = !app.locker.active && app.shell.greeter.is_none();
        let links = &app.shell.links;
        let wanted: Vec<(String, Side, String)> = links
            .machines
            .iter()
            .filter(|m| free && m.paired && m.online && !links.streams())
            .filter_map(|m| {
                let side = m.side?;
                Some((m.id.clone(), side, outer(app, side)?.0))
            })
            .collect();
        let drawing = links.away.as_ref().is_some_and(|a| a.tablet && a.part.is_some()) && free;

        let edges = &mut app.edges;
        let stays = |s: &Strip| wanted.iter().any(|(id, side, output)| (id, side, output) == (&s.id, &s.side, &s.output));
        edges.strips.extract_if(.., |s| !stays(s)).for_each(|mut s| s.surface.destroy(&mut app.renderer));
        for (id, side, output) in wanted {
            if app.edges.strips.iter().any(|s| s.id == id) {
                continue;
            }
            let Some(screen) = app.screens.iter().find(|s| s.name == output).map(|s| s.output.clone()) else { continue };
            let (anchor, size) = match side {
                Side::Left => (Anchor::LEFT | Anchor::TOP | Anchor::BOTTOM, (1, 0)),
                Side::Right => (Anchor::RIGHT | Anchor::TOP | Anchor::BOTTOM, (1, 0)),
                Side::Above => (Anchor::TOP | Anchor::LEFT | Anchor::RIGHT, (0, 1)),
                Side::Below => (Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT, (0, 1)),
            };
            // Above the bar, which may stand at the same edge.
            let layer = Layer::Overlay;
            let surface = app.layer_surface(qh, &screen, layer, "chili-edge", anchor);
            surface.layer().set_size(size.0, size.1);
            surface.layer().set_exclusive_zone(-1);
            surface.layer().set_keyboard_interactivity(KeyboardInteractivity::None);
            surface.layer().commit();
            app.edges.strips.push(Strip { id, side, output, surface, layer, here: None, pressed: false });
        }

        if drawing && app.edges.sheet.surface.is_none() {
            // The glass of the pen is the one of the built-in screen.
            let screen = app.screens.iter().find(|s| ["eDP", "LVDS", "DSI"].iter().any(|p| s.name.starts_with(p)));
            let focused = app.shell.focused_screen();
            let screen = screen.or(app.screens.iter().find(|s| s.name == focused)).or(app.screens.first());
            if let Some((name, output)) = screen.map(|s| (s.name.clone(), s.output.clone())) {
                let surface = app.layer_surface(qh, &output, Layer::Overlay, "chili-sheet", Anchor::all());
                surface.layer().set_exclusive_zone(-1);
                surface.layer().set_keyboard_interactivity(KeyboardInteractivity::None);
                surface.layer().commit();
                app.edges.sheet = Sheet { surface: Some(surface), output: name, ..Sheet::default() };
            }
        } else if !drawing && let Some(mut surface) = app.edges.sheet.surface.take() {
            surface.destroy(&mut app.renderer);
        }

        let ask = |link: LinkAsk| app.shell.ask(Request::Link { link });
        let abroad = links.away.is_some() || links.guest.is_some();
        for strip in &mut app.edges.strips {
            // A game keeps its edge, but not the hands of another computer.
            let layer = if abroad || !crate::crossing::filled(&app.shell, &strip.output) { Layer::Overlay } else { Layer::Top };
            if strip.surface.configured && strip.layer != layer {
                strip.layer = layer;
                strip.surface.layer().set_layer(layer);
                strip.surface.layer().commit();
            }
            // Those that are over there already need no way.
            if links.away.is_some() {
                strip.here = None;
            } else if let Some(here) = &mut strip.here
                && here.goes(Instant::now())
            {
                ask(LinkAsk::Edge { id: strip.id.clone(), part: here.part, load: None });
            }
        }
        let felt = links.away.as_ref().is_some_and(|a| a.held);
        let sheet = &mut app.edges.sheet;
        if felt != sheet.felt.is_some() {
            sheet.felt = felt.then(Instant::now);
            if let Some(surface) = &mut sheet.surface {
                surface.damage_all();
            }
        }
        if app.edges.sheet.held.take_if(|since| since.elapsed() >= HOLD).is_some() {
            ask(LinkAsk::Home);
        }
    }

    /// The computer behind this surface, and its side.
    pub fn strip(&self, wl: &WlSurface) -> Option<(String, Side)> {
        self.strips.iter().find(|s| s.surface.is(wl)).map(|s| (s.id.clone(), s.side))
    }

    /// An open panel and the question for the password keep the pointer for themselves, and the way over
    /// the edge gets nothing of it. So the edge of what they are on counts as well.
    pub fn brush(&mut self, output: &str, size: [f32; 2], event: &PointerEvent, rests: bool) {
        let at = [event.position.0 as f32, event.position.1 as f32];
        let settles = self.crossing.settles();
        for strip in self.strips.iter_mut().filter(|s| s.output == output) {
            strip.touched(&event.kind, at_edge(at, size, strip.side), rests, settles);
        }
    }

    /// The guest at the edge of a locked screen goes home there: nothing of the shell is above the lock.
    pub fn knock(app: &mut App, event: &PointerEvent) {
        let links = &app.shell.links;
        let (Some(id), Some(side)) = (links.guest.clone().filter(|_| links.away.is_none()), crate::crossing::side(links)) else { return };
        if !matches!(event.kind, PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. }) || app.edges.knocked.is_some_and(|at| at.elapsed() < AGAIN) {
            return;
        }
        let Some((output, _)) = outer(app, side) else { return };
        let Some(size) = app.locker.size_on(&output, &event.surface) else { return };
        if let Some(part) = at_edge([event.position.0 as f32, event.position.1 as f32], size, side) {
            app.edges.knocked = Some(Instant::now());
            app.shell.ask(Request::Link { link: LinkAsk::Edge { id, part, load: None } });
        }
    }

    /// What lies under the way for the mouse, and how far this is from its corner.
    pub fn under(&self, screens: &[crate::screen::Screen], wl: &WlSurface) -> Option<(WlSurface, (f64, f64))> {
        let strip = self.strips.iter().find(|s| s.surface.is(wl))?;
        let screen = screens.iter().find(|s| s.name == strip.output)?;
        let [w, h] = screen.size().map(|v| f64::from(v) - 1.0);
        let from = match strip.side {
            Side::Left | Side::Above => (0.0, 0.0),
            Side::Right => (w, 0.0),
            Side::Below => (0.0, h),
        };
        Some((screen.front().clone(), from))
    }

    pub fn strip_surface(&self) -> Option<&WlSurface> {
        self.strips.first().map(|s| s.surface.wl())
    }

    /// `rests` when the pointer is not on its way: a finger, or one that has just let something go.
    pub fn pointer(&mut self, event: &PointerEvent, rests: bool) {
        let at = [event.position.0 as f32, event.position.1 as f32];
        if let Some(strip) = self.strips.iter_mut().find(|s| s.surface.is(&event.surface)) {
            let long = if along(strip.side) == 1 { strip.surface.height } else { strip.surface.width };
            let part = at[along(strip.side)] / long.max(1) as f32;
            strip.touched(&event.kind, Some(part), rests, self.crossing.settles());
            return;
        }
        let sheet = &mut self.sheet;
        match event.kind {
            PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => sheet.pointer = Some(at),
            PointerEventKind::Leave { .. } => sheet.pointer = None,
            PointerEventKind::Press { button: LEFT, .. } if inside(sheet.button, at) => sheet.held = Some(Instant::now()),
            _ => {}
        }
        let over = sheet.pointer.is_some_and(|p| inside(sheet.button, p));
        if !over || matches!(event.kind, PointerEventKind::Release { .. }) {
            sheet.held = None;
        }
        if let Some(surface) = &mut sheet.surface {
            surface.damage_all();
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.strips.iter().filter_map(|s| s.here.as_ref()?.wants).chain(self.sheet.held.map(|since| since + HOLD)).chain(self.crossing.deadline()).min()
    }

    pub fn draw(&mut self, shell: &Shell, text: &mut Text, renderer: &mut Renderer, display: *mut c_void, qh: &QueueHandle<App>) {
        if let Err(error) = self.sheet.paint(shell, text, renderer, display, qh) {
            log::error!("cannot draw the sheet: {error:#}");
        }
        self.crossing.draw(&shell.theme, text, renderer, display, qh);
        self.rim.draw(&shell.theme, text, renderer, display, qh);
    }
}

impl Sheet {
    fn paint(&mut self, shell: &Shell, text: &mut Text, renderer: &mut Renderer, display: *mut c_void, qh: &QueueHandle<App>) -> Result<()> {
        let Some(surface) = self.surface.as_mut().filter(|s| s.ready()) else { return Ok(()) };
        let Some(away) = &shell.links.away else { return Ok(()) };
        let theme = &shell.theme;
        let size = [surface.width as f32, surface.height as f32];
        let [w, h] = size;
        self.scene.clear();
        let mut paint = Paint { scene: &mut self.scene, text, renderer, scale: surface.scale as f32, clip: None, origin: [0.0; 2] };
        let paint = &mut paint;
        paint.rect([0.0, 0.0, w, h], theme.surface, 0.0);
        let mut u = Uniforms::new(1.0);
        u.vec2(size).vec4(theme.surface).vec4(theme.text_dim);
        paint.effect("grid", shaders::GRID_FRAG, [0.0, 0.0, w, h], &mut u, [None; 4]);
        // What of the glass is the screen over there.
        let part = away.part.unwrap_or([1.0, 1.0]);
        let field = [w * (1.0 - part[0]) / 2.0 + 3.0, h * (1.0 - part[1]) / 2.0 + 3.0, w * part[0] - 6.0, h * part[1] - 6.0];
        paint.outline(field, [0.0; 4], theme.text, 2.0, RADIUS);

        let title = format!("The pen draws on {}", away.name);
        let wide = words_width(paint, &title, LETTERS);
        words(paint, &title, LETTERS, (w - wide) / 2.0, STOP[1] * h - 26.0, theme.text);
        let label = if chili_services::hand::touch() { "HOLD TO STOP" } else { "CTRL+ALT+ESC STOPS" };
        let button = [STOP[0] * w, STOP[1] * h, STOP[2] * w, STOP[3] * h];
        let over = self.pointer.is_some_and(|p| inside(button, p));
        paint.outline(button, if over { theme.hover() } else { theme.surface }, if over { theme.text } else { theme.edge() }, 1.0, RADIUS);
        paint.centered(label, Font::mono(LETTERS), button, theme.text);
        if let Some(since) = self.held.or(self.felt) {
            let part = (since.elapsed().as_secs_f32() / HOLD.as_secs_f32()).min(1.0);
            meter(paint, theme, [button[0], button[1] + button[3] + 8.0, button[2], 12.0], shell.look.drift, part, theme.accent);
        }
        self.button = button;

        let mut passes = vec![Pass { output: Output::Screen, size, origin: [0.0; 2], clear: Some([0.0; 4]), scene: std::mem::take(&mut self.scene) }];
        let result = surface.present(renderer, display, qh, &mut passes);
        if let Some(last) = passes.last_mut() {
            self.scene = std::mem::take(&mut last.scene);
        }
        if self.held.or(self.felt).is_some() {
            surface.damage_all();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edge_is_that_of_the_last_screen() {
        let rects = [[0.0, 0.0, 1920.0, 1080.0], [1920.0, 0.0, 2560.0, 1440.0]];
        assert_eq!(outermost(&rects, Side::Right), Some(1));
        assert_eq!(outermost(&rects, Side::Left), Some(0));
        assert_eq!(outermost(&rects, Side::Below), Some(1));
        assert_eq!(outermost(&rects, Side::Above), Some(0));
        assert_eq!(outermost(&[], Side::Above), None);
    }

    #[test]
    fn a_pointer_at_the_edge_tries_it_again() {
        let start = Instant::now();
        let mut here = Here { part: 0.5, wants: Some(start), asked: None, tries: 0 };
        let mut tried = 0;
        for i in 0..100 {
            tried += u8::from(here.goes(start + Duration::from_millis(50) * i));
        }
        assert_eq!(tried, TIMES);
        // It rests until it is pushed again.
        let later = start + Duration::from_secs(9);
        here.moved(0.6, later);
        assert!(here.goes(later) && !here.goes(later + AGAIN / 2) && here.goes(later + AGAIN));
        // Many moves are no more tries.
        here.moved(0.6, later + AGAIN + AGAIN / 3);
        assert!(!here.goes(later + AGAIN + AGAIN / 2));
    }

    #[test]
    fn the_edge_of_the_lock_is_an_edge() {
        let size = [1920.0, 1080.0];
        assert_eq!(at_edge([1919.0, 540.0], size, Side::Right), Some(0.5));
        assert_eq!(at_edge([1900.0, 540.0], size, Side::Right), None);
        assert_eq!(at_edge([0.0, 0.0], size, Side::Left), Some(0.0));
        assert_eq!(at_edge([960.0, 1079.0], size, Side::Below), Some(0.5));
    }

    #[test]
    fn the_pointer_comes_in_beside_the_edge() {
        let screen = [1920.0, 0.0, 1000.0, 1000.0];
        assert_eq!(entrance(screen, Side::Left, 0.5), [1944.0, 500.0]);
        assert_eq!(entrance(screen, Side::Right, 0.0), [2896.0, 24.0]);
        assert_eq!(entrance(screen, Side::Below, 1.0), [2896.0, 976.0]);
    }
}
