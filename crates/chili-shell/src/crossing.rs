//! Shows where the hands are when they go to another computer: a wave falls in where the pointer
//! leaves and spreads out where it comes, and a line stays at the edge meanwhile, bright on the
//! computer that is worked on. The pointer that was left behind is hidden.

use std::{
    ffi::c_void,
    path::PathBuf,
    time::{Duration, Instant},
};

use chili_gfx::{Output, Pass, Renderer, Scene, shaders};
use chili_ipc::link::{Links, Side};
use smithay_client_toolkit::{
    reexports::client::{QueueHandle, protocol::wl_surface::WlSurface},
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer},
    },
};

use crate::{
    app::App,
    edges::{outer, places},
    surface::Surface,
    system::hyprland,
    ui::{
        paint::{Paint, Uniforms},
        text::Text,
        theme::Theme,
    },
};

/// How wide the wave is, and how thick the light of the line.
const WIDE: u32 = 420;
const THICK: u32 = 26;
const COMES: Duration = Duration::from_millis(620);
const GOES: Duration = Duration::from_millis(380);
/// The line grows and shrinks in this time.
const GROWS: Duration = Duration::from_millis(520);
/// The place of the pointer that came is told a little after it.
const TOLD: Duration = Duration::from_millis(40);
/// The pointer is hidden before the other computer has answered, but not for longer than this.
const HOPES: Duration = Duration::from_millis(1500);

/// Where the mouse of this computer or of another one is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Hands {
    #[default]
    Here,
    /// On the way, or there.
    Away { there: bool },
    /// Those of another computer are here.
    Guest,
}

impl Hands {
    /// The pen has a sheet of its own, and is no mouse.
    fn of(links: &Links) -> Self {
        match (&links.away, &links.guest) {
            (Some(away), _) if !away.tablet => Self::Away { there: away.there },
            (None, Some(_)) if links.drawn.is_none() => Self::Guest,
            _ => Self::Here,
        }
    }
}

struct Wave {
    surface: Surface,
    since: Instant,
    /// It spreads, for a pointer that has come.
    comes: bool,
}

struct Line {
    surface: Surface,
    side: Side,
    /// Where the pointer went through, along the edge.
    gate: f32,
    guest: bool,
    since: Instant,
    /// It goes since then.
    ends: Option<Instant>,
}

impl Line {
    /// How much of it is there, and whether it still moves.
    fn grown(&self, still: bool) -> (f32, bool) {
        let part = |since: Instant| (since.elapsed().as_secs_f32() / GROWS.as_secs_f32()).min(1.0);
        match self.ends {
            _ if still => (if self.ends.is_some() { 0.0 } else { 1.0 }, false),
            Some(at) => ((1.0 - part(at)).powi(2), part(at) < 1.0),
            None => (1.0 - (1.0 - part(self.since)).powi(3), part(self.since) < 1.0),
        }
    }

    fn gone(&self) -> bool {
        self.ends.is_some_and(|at| at.elapsed() >= GROWS)
    }
}

#[derive(Default)]
pub struct Crossing {
    hands: Hands,
    /// Since when they are on the way.
    left: Option<Instant>,
    /// A pointer has come, and its place is not told yet.
    comes: Option<Instant>,
    wave: Option<Wave>,
    line: Option<Line>,
    hidden: bool,
    scene: Scene,
}

/// Tells the next shell that this one fell with the pointer hidden.
fn mark() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("chili-shell-hidden"))
}

/// Brings back the pointer that a fallen shell has left hidden.
pub fn restore() {
    if let Some(mark) = mark().filter(|m| m.exists()) {
        hyprland::hide_cursor(false);
        let _ = std::fs::remove_file(mark);
    }
}

/// The side the other computer stands at, if it is known.
fn side(links: &Links) -> Option<Side> {
    let id = links.away.as_ref().map(|a| &a.id).or(links.guest.as_ref())?;
    links.machines.iter().find(|m| m.id == *id)?.side
}

impl Crossing {
    pub fn surface_mut(&mut self, wl: &WlSurface) -> Option<&mut Surface> {
        self.wave.as_mut().map(|w| &mut w.surface).into_iter().chain(self.line.as_mut().map(|l| &mut l.surface)).find(|s| s.is(wl))
    }

    pub fn owns(&self, wl: &WlSurface) -> bool {
        self.wave.as_ref().is_some_and(|w| w.surface.is(wl)) || self.line.as_ref().is_some_and(|l| l.surface.is(wl))
    }

    pub fn closed(&mut self, wl: &WlSurface, renderer: &mut Renderer) {
        if let Some(mut wave) = self.wave.take_if(|w| w.surface.is(wl)) {
            wave.surface.destroy(renderer);
        }
        if let Some(mut line) = self.line.take_if(|l| l.surface.is(wl)) {
            line.surface.destroy(renderer);
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        let wave = self.wave.as_ref().map(|w| w.since + if w.comes { COMES } else { GOES });
        let line = self.line.as_ref().and_then(|l| l.ends).map(|at| at + GROWS);
        let hopes = self.left.filter(|_| self.hands == Hands::Away { there: false }).map(|at| at + HOPES).filter(|at| *at > Instant::now());
        [wave, line, hopes, self.comes.map(|at| at + TOLD)].into_iter().flatten().min()
    }

    /// The pointer comes in at this point of all the screens.
    pub fn enter(app: &mut App, qh: &QueueHandle<App>, at: [f32; 2]) {
        if app.edges.crossing.comes.take().is_some() || app.edges.crossing.hands == Hands::Guest {
            Self::spread(app, qh, at, true);
            Self::draw_line(app, qh, at);
        }
    }

    /// Makes what is wanted now, and lets go what is over.
    pub fn sync(app: &mut App, qh: &QueueHandle<App>) {
        let free = !app.locker.active && app.shell.greeter.is_none();
        let now = Hands::of(&app.shell.links);
        let own = &mut app.edges.crossing;
        let was = std::mem::replace(&mut own.hands, now);
        match (was, now) {
            (Hands::Here | Hands::Guest, Hands::Away { .. }) => {
                own.left = Some(Instant::now());
                own.comes = None;
                if let Some(at) = hyprland::pointer().filter(|_| free) {
                    Self::spread(app, qh, at, false);
                    Self::draw_line(app, qh, at);
                }
            }
            (Hands::Here, Hands::Guest) | (Hands::Away { there: true }, Hands::Here) => own.comes = Some(Instant::now()),
            (Hands::Guest, Hands::Here) => {
                own.comes = None;
                if let Some(at) = hyprland::pointer().filter(|_| free) {
                    Self::spread(app, qh, at, false);
                }
            }
            _ => {}
        }
        if app.edges.crossing.comes.take_if(|at| at.elapsed() >= TOLD).is_some()
            && let Some(at) = hyprland::pointer().filter(|_| free)
        {
            Self::spread(app, qh, at, true);
            Self::draw_line(app, qh, at);
        }

        let own = &mut app.edges.crossing;
        if let Some(mut wave) = own.wave.take_if(|w| !free || w.since.elapsed() >= if w.comes { COMES } else { GOES }) {
            wave.surface.destroy(&mut app.renderer);
        }
        if let Some(line) = own.line.as_mut().filter(|l| now == Hands::Here && l.ends.is_none()) {
            line.ends = Some(Instant::now());
            line.surface.damage_all();
        }
        if let Some(mut line) = own.line.take_if(|l| !free || l.gone()) {
            line.surface.destroy(&mut app.renderer);
        }

        let hidden = free
            && match now {
                Hands::Away { there } => there || own.left.is_some_and(|at| at.elapsed() < HOPES),
                Hands::Guest => false,
                Hands::Here => app.shell.links.quiet,
            };
        if hidden != own.hidden {
            own.hidden = hidden;
            if let Some(mark) = mark() {
                let _ = if hidden { std::fs::write(mark, "") } else { std::fs::remove_file(mark) };
            }
            hyprland::hide_cursor(hidden);
        }
    }

    /// Begins a wave around this point.
    fn spread(app: &mut App, qh: &QueueHandle<App>, at: [f32; 2], comes: bool) {
        if app.shell.theme.motion() <= 0.0 {
            return;
        }
        let place = places(app).into_iter().find(|(_, r)| (0..2).all(|i| (r[i]..r[i] + r[i + 2]).contains(&at[i])));
        let Some((name, rect)) = place else { return };
        let Some(output) = app.screens.iter().find(|s| s.name == name).map(|s| s.output.clone()) else { return };
        let surface = app.layer_surface(qh, &output, Layer::Overlay, "chili-crossing", Anchor::TOP | Anchor::LEFT);
        let from = [0, 1].map(|i| (at[i] - rect[i]).round() as i32 - WIDE as i32 / 2);
        surface.layer().set_size(WIDE, WIDE);
        surface.layer().set_margin(from[1], 0, 0, from[0]);
        Self::show(app, &surface);
        let old = app.edges.crossing.wave.replace(Wave { surface, since: Instant::now(), comes });
        if let Some(mut old) = old {
            old.surface.destroy(&mut app.renderer);
        }
    }

    /// Begins the line at the edge the other computer stands at, or at the top.
    fn draw_line(app: &mut App, qh: &QueueHandle<App>, at: [f32; 2]) {
        let guest = match app.edges.crossing.hands {
            Hands::Here => return,
            Hands::Away { .. } => false,
            Hands::Guest => true,
        };
        let side = side(&app.shell.links).unwrap_or(Side::Above);
        let Some((name, rect)) = outer(app, side) else { return };
        let Some(output) = app.screens.iter().find(|s| s.name == name).map(|s| s.output.clone()) else { return };
        let upright = matches!(side, Side::Left | Side::Right);
        let (anchor, size) = match side {
            Side::Left => (Anchor::LEFT | Anchor::TOP | Anchor::BOTTOM, (THICK, 0)),
            Side::Right => (Anchor::RIGHT | Anchor::TOP | Anchor::BOTTOM, (THICK, 0)),
            Side::Above => (Anchor::TOP | Anchor::LEFT | Anchor::RIGHT, (0, THICK)),
            Side::Below => (Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT, (0, THICK)),
        };
        let i = usize::from(upright);
        let gate = (at[i] - rect[i]).clamp(0.0, rect[i + 2]);
        let surface = app.layer_surface(qh, &output, Layer::Overlay, "chili-crossing", anchor);
        surface.layer().set_size(size.0, size.1);
        Self::show(app, &surface);
        let old = app.edges.crossing.line.replace(Line { surface, side, gate, guest, since: Instant::now(), ends: None });
        if let Some(mut old) = old {
            old.surface.destroy(&mut app.renderer);
        }
    }

    fn show(app: &App, surface: &Surface) {
        surface.layer().set_exclusive_zone(-1);
        surface.layer().set_keyboard_interactivity(KeyboardInteractivity::None);
        surface.set_input(&app.compositor, Some(&[]));
        surface.layer().commit();
    }

    pub fn draw(&mut self, theme: &Theme, text: &mut Text, renderer: &mut Renderer, display: *mut c_void, qh: &QueueHandle<App>) {
        let mut paint = |surface: &mut Surface, scene: &mut Scene, t: f32, gate: [f32; 2], how: [f32; 4]| {
            let size = [surface.width as f32, surface.height as f32];
            scene.clear();
            let mut paint = Paint { scene, text, renderer, scale: surface.scale as f32, clip: None, origin: [0.0; 2] };
            let mut u = Uniforms::new(1.0);
            u.float(theme.glow().min(1.5)).float(theme.crt()).float(t).vec4([size[0], size[1], gate[0], gate[1]]).vec4(theme.accent).vec4(how);
            paint.effect("cross", shaders::CROSS_FRAG, [0.0, 0.0, size[0], size[1]], &mut u, [None; 4]);
            let mut passes = vec![Pass { output: Output::Screen, size, origin: [0.0; 2], clear: Some([0.0; 4]), scene: std::mem::take(scene) }];
            if let Err(error) = surface.present(renderer, display, qh, &mut passes) {
                log::error!("cannot draw the crossing: {error:#}");
            }
            if let Some(last) = passes.last_mut() {
                *scene = std::mem::take(&mut last.scene);
            }
        };
        if let Some(wave) = self.wave.as_mut().filter(|w| w.surface.ready()) {
            let long = if wave.comes { COMES } else { GOES };
            let t = (wave.since.elapsed().as_secs_f32() / long.as_secs_f32()).min(1.0);
            paint(&mut wave.surface, &mut self.scene, t, [0.0; 2], [0.0, if wave.comes { 1.0 } else { -1.0 }, 0.0, 1.0]);
            wave.surface.damage_all();
        }
        if let Some(line) = self.line.as_mut().filter(|l| l.surface.ready()) {
            let (grown, moves) = line.grown(theme.motion() <= 0.0);
            let side = Side::ALL.iter().position(|s| *s == line.side).unwrap_or(0) as f32;
            paint(&mut line.surface, &mut self.scene, 0.0, [line.gate, side], [1.0, 0.0, grown, if line.guest { 1.0 } else { 0.45 }]);
            // Once it is there nothing is drawn again.
            if moves {
                line.surface.damage_all();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use chili_ipc::link::Away;

    use super::*;

    #[test]
    fn a_pen_is_no_mouse() {
        let mut links = Links::default();
        assert_eq!(Hands::of(&links), Hands::Here);
        links.away = Some(Away { there: true, ..Away::default() });
        assert_eq!(Hands::of(&links), Hands::Away { there: true });
        links.away = Some(Away { tablet: true, ..Away::default() });
        assert_eq!(Hands::of(&links), Hands::Here);
        links.away = None;
        links.guest = Some("one".into());
        assert_eq!(Hands::of(&links), Hands::Guest);
        links.drawn = Some("DP-1".into());
        assert_eq!(Hands::of(&links), Hands::Here);
    }
}
