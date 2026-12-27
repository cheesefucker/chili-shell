//! Shows where the hands are when they go to another computer. The edge between the two is the surface
//! of the phosphor the drop of the pen is made of: the pointer melts into it on one and comes out of
//! it as a drop on the other. It is there as a white line for as long as the hands can go over, and
//! has the colour of the theme while they are away, bright on the computer that is worked on.
//! The pointer that was left behind is hidden: under it lies a small surface that has none. The option
//! of Hyprland for that is looked at only twice a second, and the pointer is waited for.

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
    shell::Shell,
    surface::Surface,
    system::hyprland::{self, Do},
    ui::{
        paint::{Paint, Uniforms},
        text::Text,
        theme::{Theme, mix},
    },
};

/// How far from the edge the light of the surface reaches.
const THICK: u32 = 84;
/// The surface is calm after this time, and nothing is drawn again.
const CALM: Duration = Duration::from_millis(1700);
/// It sinks in this time.
const SINKS: Duration = Duration::from_millis(420);
/// A way that is closed for a shorter time than this is not told of: it is only made anew.
const PATIENCE: Duration = Duration::from_millis(1500);
/// How fast the colour and the light of the line follow, in parts of a second.
const FOLLOWS: f32 = 0.16;
/// The light of a line nobody has gone through, and of the one the hands have left.
const OPEN: f32 = 0.5;
const LEFT: f32 = 0.45;
/// The drop flies between the pointer and the edge.
const FLIES: Duration = Duration::from_millis(210);
/// One that is nearer to the edge melts into it without a flight.
const NEAR: f32 = 40.0;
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

struct Shore {
    surface: Surface,
    layer: Layer,
    side: Side,
    output: String,
    /// Where the pointer went through, along the edge.
    gate: f32,
    /// 1 when it came out, -1 when it went in, 0 when it has not been here.
    way: f32,
    since: Instant,
    /// Since when the line is there.
    grown: Instant,
    /// The hands are on the other side, or on this one from there.
    lit: bool,
    guest: bool,
    /// How much of the colour and of the light is there.
    hue: f32,
    power: f32,
    drawn: Instant,
    /// The way is closed since then, and the line sinks since then.
    lost: Option<Instant>,
    ends: Option<Instant>,
}

impl Shore {
    fn goals(&self) -> [f32; 2] {
        let power = match (self.lit, self.guest) {
            (true, true) => 1.0,
            (true, false) => LEFT,
            _ => OPEN,
        };
        [if self.lit { 1.0 } else { 0.0 }, power]
    }

    fn follows(&self) -> bool {
        [self.hue, self.power] != self.goals()
    }

    fn follow(&mut self, now: Instant, still: bool) {
        let part = 1.0 - (-now.saturating_duration_since(self.drawn).as_secs_f32().min(0.05) / FOLLOWS).exp();
        self.drawn = now;
        let goals = self.goals();
        for (it, goal) in [&mut self.hue, &mut self.power].into_iter().zip(goals) {
            *it += (goal - *it) * part;
            if still || (goal - *it).abs() < 0.004 {
                *it = goal;
            }
        }
    }

    fn moves(&self) -> bool {
        // It begins a little later when the drop has to fly there.
        self.ends.is_some() || Instant::now() < self.since + CALM || self.follows()
    }

    fn gone(&self) -> bool {
        self.ends.is_some_and(|at| at.elapsed() >= SINKS)
    }
}

/// The pointer rests on this surface, and is not seen there.
struct Veil {
    surface: Surface,
    at: [f32; 2],
}

/// How large it is, and so far from the edges the pointer is shown again: right at an edge it would
/// go over at once.
const VEIL: f32 = 8.0;
const AWAY: f32 = 24.0;
/// It may be at the edge for a moment until it has got to that place.
const SETTLES: Duration = Duration::from_millis(250);

/// The nearest place that is not at an edge of this screen.
fn off_the_edge(at: [f32; 2], [x, y, w, h]: [f32; 4]) -> [f32; 2] {
    let one = |v: f32, from: f32, long: f32| {
        if v < from + 2.0 {
            from + AWAY
        } else if v >= from + long - 2.0 {
            from + long - AWAY
        } else {
            v
        }
    };
    [one(at[0], x, w), one(at[1], y, h)]
}

#[derive(Default)]
pub struct Crossing {
    hands: Hands,
    /// Since when they are on the way.
    left: Option<Instant>,
    /// A pointer has come, and its place is not told yet.
    comes: Option<Instant>,
    shores: Vec<Shore>,
    /// The edge the hands went over last. Once they are back nobody tells it any more.
    last: Option<Side>,
    veil: Option<Veil>,
    /// Since when the pointer is seen again.
    shown: Option<Instant>,
    scene: Scene,
}

/// Up to 0.20.0 the pointer was hidden with an option, and this told the next shell about it.
fn mark() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("chili-shell-hidden"))
}

/// Brings back the pointer that such a shell has left hidden.
pub fn restore() {
    if let Some(mark) = mark().filter(|m| m.exists()) {
        hyprland::show_cursor();
        let _ = std::fs::remove_file(mark);
    }
}

/// A film or a game that fills the screen is not to have a line in it, nor to be left by accident.
pub fn filled(shell: &Shell, output: &str) -> bool {
    let shown = shell.hypr.monitors.iter().find(|m| m.name == output).map(|m| m.workspace);
    shell.hypr.clients.iter().any(|c| c.covers && Some(c.workspace) == shown)
}

/// The side the other computer stands at, if it is known.
pub fn side(links: &Links) -> Option<Side> {
    let id = links.away.as_ref().map(|a| &a.id).or(links.guest.as_ref())?;
    links.machines.iter().find(|m| m.id == *id)?.side
}

impl Crossing {
    pub fn surface_mut(&mut self, wl: &WlSurface) -> Option<&mut Surface> {
        self.shores.iter_mut().map(|s| &mut s.surface).chain(self.veil.as_mut().map(|v| &mut v.surface)).find(|s| s.is(wl))
    }

    pub fn owns(&self, wl: &WlSurface) -> bool {
        self.shores.iter().any(|s| s.surface.is(wl)) || self.veils(wl)
    }

    /// The pointer has just come back, and is not on its way over an edge.
    /// Until then.
    pub fn settles(&self) -> Option<Instant> {
        self.shown.map(|at| at + SETTLES).filter(|until| Instant::now() < *until)
    }

    /// Over this surface no pointer is seen.
    pub fn veils(&self, wl: &WlSurface) -> bool {
        self.veil.as_ref().is_some_and(|v| v.surface.is(wl))
    }

    pub fn closed(&mut self, wl: &WlSurface, renderer: &mut Renderer) {
        self.shores.extract_if(.., |s| s.surface.is(wl)).for_each(|mut s| s.surface.destroy(renderer));
        if let Some(mut veil) = self.veil.take_if(|v| v.surface.is(wl)) {
            veil.surface.destroy(renderer);
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        let shore = self.shores.iter().filter_map(|s| match (s.ends, s.lost) {
            (Some(at), _) => Some(at + SINKS),
            (None, Some(at)) => Some(at + PATIENCE),
            _ => None,
        });
        let shore = shore.min();
        let hopes = self.left.filter(|_| self.hands == Hands::Away { there: false }).map(|at| at + HOPES).filter(|at| *at > Instant::now());
        [shore, hopes, self.comes.map(|at| at + TOLD)].into_iter().flatten().min()
    }

    /// The pointer comes in at this point of all the screens.
    pub fn enter(app: &mut App, qh: &QueueHandle<App>, at: [f32; 2]) {
        // It is on its way to its place already, and must not be put back.
        Self::unveil(app, false);
        // The end of the trip may be told right after this.
        Self::sync(app, qh);
        app.edges.crossing.comes = None;
        Self::pass(app, qh, at, true);
    }

    /// Makes what is wanted now, and lets go what is over.
    pub fn sync(app: &mut App, qh: &QueueHandle<App>) {
        let free = !app.locker.active && app.shell.greeter.is_none();
        let now = Hands::of(&app.shell.links);
        let own = &mut app.edges.crossing;
        let was = std::mem::replace(&mut own.hands, now);
        if now != Hands::Here {
            own.last = side(&app.shell.links);
        }
        match (was, now) {
            (Hands::Here | Hands::Guest, Hands::Away { .. }) => {
                own.left = Some(Instant::now());
                own.comes = None;
                if let Some(at) = hyprland::pointer().filter(|_| free) {
                    Self::pass(app, qh, at, false);
                }
            }
            (Hands::Here, Hands::Guest) | (Hands::Away { there: true }, Hands::Here) => own.comes = Some(Instant::now()),
            (Hands::Guest, Hands::Here) => {
                own.comes = None;
                if let Some(at) = hyprland::pointer().filter(|_| free) {
                    Self::pass(app, qh, at, false);
                }
            }
            _ => {}
        }
        if app.edges.crossing.comes.take_if(|at| at.elapsed() >= TOLD).is_some()
            && let Some(at) = hyprland::pointer().filter(|_| free)
        {
            Self::pass(app, qh, at, true);
        }

        let own = &app.edges.crossing;
        let active = (now != Hands::Here && !app.shell.links.streams()).then(|| side(&app.shell.links).unwrap_or(Side::Above));
        let machines = app.shell.links.machines.iter().filter(|m| m.paired && m.online && m.open);
        let open: Vec<Side> = machines.filter_map(|m| m.side).collect();
        let places: Vec<Option<(String, [f32; 4])>> = own.shores.iter().map(|s| outer(app, s.side)).collect();
        let own = &mut app.edges.crossing;
        for (shore, place) in own.shores.iter_mut().zip(places) {
            let lit = active == Some(shore.side);
            if (shore.lit, shore.guest) != (lit, now == Hands::Guest) {
                (shore.lit, shore.guest, shore.drawn) = (lit, now == Hands::Guest, Instant::now());
                shore.surface.damage_all();
            }
            if lit || open.contains(&shore.side) {
                shore.lost = None;
                if shore.ends.take().is_some() {
                    shore.grown = Instant::now();
                    shore.surface.damage_all();
                }
            } else if shore.ends.is_none() && shore.lost.get_or_insert_with(Instant::now).elapsed() >= PATIENCE {
                shore.ends = Some(Instant::now());
                shore.surface.damage_all();
            }
            if place.is_none_or(|(output, _)| output != shore.output) {
                shore.ends = Instant::now().checked_sub(SINKS);
            }
            let layer = if shore.lit || !filled(&app.shell, &shore.output) { Layer::Overlay } else { Layer::Top };
            if shore.surface.configured && shore.layer != layer {
                shore.layer = layer;
                shore.surface.layer().set_layer(layer);
                shore.surface.layer().commit();
            }
        }
        own.shores.extract_if(.., |s| !free || s.gone()).for_each(|mut s| s.surface.destroy(&mut app.renderer));
        for side in open {
            if free && !app.edges.crossing.shores.iter().any(|s| s.side == side) {
                Self::found(app, qh, side);
            }
        }

        let hidden = free
            && match now {
                Hands::Away { there } => there || app.edges.crossing.left.is_some_and(|at| at.elapsed() < HOPES),
                Hands::Guest => false,
                Hands::Here => app.shell.links.quiet,
            };
        if !hidden {
            Self::unveil(app, true);
        } else if app.edges.crossing.veil.is_none()
            && let Some(at) = hyprland::pointer()
        {
            Self::hide(app, qh, at);
        }
    }

    fn hide(app: &mut App, qh: &QueueHandle<App>, at: [f32; 2]) {
        let places = places(app);
        let Some((name, rect)) = places.iter().find(|(_, r)| (0..2).all(|i| (r[i]..r[i] + r[i + 2]).contains(&at[i]))) else { return };
        let Some(output) = app.screens.iter().find(|s| s.name == *name).map(|s| s.output.clone()) else { return };
        let surface = app.layer_surface(qh, &output, Layer::Overlay, "chili-veil", Anchor::TOP | Anchor::LEFT);
        let [left, top] = [0, 1].map(|i| (at[i] - rect[i] - VEIL / 2.0).clamp(0.0, rect[i + 2] - VEIL).round() as i32);
        surface.layer().set_size(VEIL as u32, VEIL as u32);
        surface.layer().set_margin(top, 0, 0, left);
        surface.layer().set_exclusive_zone(-1);
        surface.layer().set_keyboard_interactivity(KeyboardInteractivity::None);
        surface.layer().commit();
        app.edges.crossing.veil = Some(Veil { surface, at: off_the_edge(at, *rect) });
    }

    /// The pointer is seen again, and where it was if nobody has put it to another place.
    fn unveil(app: &mut App, back: bool) {
        if let Some(mut veil) = app.edges.crossing.veil.take() {
            veil.surface.destroy(&mut app.renderer);
            app.edges.crossing.shown = Some(Instant::now());
            if back {
                hyprland::run(Do::Point(veil.at.map(|v| v.round() as i32)));
            }
        }
    }

    /// Makes the line at this side, with its middle in the middle of the edge.
    fn found(app: &mut App, qh: &QueueHandle<App>, side: Side) {
        let Some((name, rect)) = outer(app, side) else { return };
        let Some(output) = app.screens.iter().find(|s| s.name == name).map(|s| s.output.clone()) else { return };
        let (anchor, size) = match side {
            Side::Left => (Anchor::LEFT | Anchor::TOP | Anchor::BOTTOM, (THICK, 0)),
            Side::Right => (Anchor::RIGHT | Anchor::TOP | Anchor::BOTTOM, (THICK, 0)),
            Side::Above => (Anchor::TOP | Anchor::LEFT | Anchor::RIGHT, (0, THICK)),
            Side::Below => (Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT, (0, THICK)),
        };
        let layer = Layer::Overlay;
        let surface = app.layer_surface(qh, &output, layer, "chili-shore", anchor);
        surface.layer().set_size(size.0, size.1);
        surface.layer().set_exclusive_zone(-1);
        surface.layer().set_keyboard_interactivity(KeyboardInteractivity::None);
        surface.set_input(&app.compositor, Some(&[]));
        surface.layer().commit();
        let gate = rect[if matches!(side, Side::Left | Side::Right) { 3 } else { 2 }] / 2.0;
        let now = Instant::now();
        // Without motion it is there at once, and calm.
        let since = if app.shell.theme.motion() <= 0.0 { now.checked_sub(CALM).unwrap_or(now) } else { now };
        let shore = Shore { surface, layer, side, output: name, gate, way: 0.0, since, grown: since, lit: false, guest: false, hue: 0.0, power: OPEN, drawn: now, lost: None, ends: None };
        app.edges.crossing.shores.push(shore);
    }

    /// The pointer goes through the edge the other computer stands at, or through the top, from this
    /// point or to it.
    fn pass(app: &mut App, qh: &QueueHandle<App>, at: [f32; 2], comes: bool) {
        // To a screen that is seen here nobody goes over an edge.
        if app.shell.links.streams() {
            return;
        }
        let side = side(&app.shell.links).or(app.edges.crossing.last).unwrap_or(Side::Above);
        let Some((_, rect)) = outer(app, side) else { return };
        let upright = matches!(side, Side::Left | Side::Right);
        let i = usize::from(upright);
        let gate = (at[i] - rect[i]).clamp(0.0, rect[i + 2]);
        let mut door = at;
        door[1 - i] = match side {
            Side::Left | Side::Above => rect[1 - i],
            Side::Right | Side::Below => rect[1 - i] + rect[3 - i] - 1.0,
        };
        let far = (door[0] - at[0]).hypot(door[1] - at[1]);
        let still = app.shell.theme.motion() <= 0.0;
        let mut since = Instant::now();
        if !still && (comes || far > NEAR) {
            // One that leaves is at the edge when the drop has flown there.
            if !comes {
                since += FLIES * 3 / 4;
            }
            let places = places(app);
            let place = places.iter().find(|(_, r)| (0..2).all(|i| (r[i]..r[i] + r[i + 2]).contains(&at[i]))).unwrap_or(&places[0]);
            let local = |p: [f32; 2]| [p[0] - place.1[0], p[1] - place.1[1]];
            let (from, to) = if comes { (door, None) } else { (at, Some(local(door))) };
            app.trail.fly(&place.0, [place.1[0], place.1[1]], local(from), to, FLIES);
        }
        if still {
            // It is there at once, and calm.
            since -= CALM;
        }
        let new = !app.edges.crossing.shores.iter().any(|s| s.side == side);
        if new {
            Self::found(app, qh, side);
        }
        let hands = app.edges.crossing.hands;
        if let Some(shore) = app.edges.crossing.shores.iter_mut().find(|s| s.side == side) {
            (shore.gate, shore.way, shore.since) = (gate, if comes { 1.0 } else { -1.0 }, since);
            (shore.lit, shore.guest, shore.lost, shore.ends) = (hands != Hands::Here, hands == Hands::Guest, None, None);
            (shore.power, shore.drawn) = (1.0, Instant::now());
            if new {
                (shore.hue, shore.grown) = (1.0, since);
            }
            shore.surface.damage_all();
        }
    }

    pub fn draw(&mut self, theme: &Theme, text: &mut Text, renderer: &mut Renderer, display: *mut c_void, qh: &QueueHandle<App>) {
        let now = Instant::now();
        for shore in self.shores.iter_mut().filter(|s| s.surface.ready()) {
            shore.follow(now, theme.motion() <= 0.0);
            let size = [shore.surface.width as f32, shore.surface.height as f32];
            let side = Side::ALL.iter().position(|s| *s == shore.side).unwrap_or(0) as f32;
            // The line has its place, wherever the pointer goes through.
            let middle = if side < 1.5 { size[1] } else { size[0] } / 2.0;
            let t = now.saturating_duration_since(shore.since).as_secs_f32();
            let grown = now.saturating_duration_since(shore.grown).as_secs_f32();
            let sinks = shore.ends.map_or(-1.0, |at| at.elapsed().as_secs_f32());
            self.scene.clear();
            let mut paint = Paint { scene: &mut self.scene, text, renderer, scale: shore.surface.scale as f32, clip: None, origin: [0.0; 2] };
            let mut u = Uniforms::new(1.0);
            u.float(theme.glow().min(1.5)).float(theme.crt()).float(t).float(sinks).float(SINKS.as_secs_f32());
            // Until the drop has flown there nothing goes through.
            u.float(if now < shore.since { 0.0 } else { shore.way }).float(shore.power);
            u.vec4([size[0], size[1], shore.gate, side]).vec4(mix([1.0; 4], theme.accent, shore.hue)).vec4([middle, grown, 0.0, 0.0]);
            paint.effect("shore", shaders::SHORE_FRAG, [0.0, 0.0, size[0], size[1]], &mut u, [None; 4]);
            let mut passes = vec![Pass { output: Output::Screen, size, origin: [0.0; 2], clear: Some([0.0; 4]), scene: std::mem::take(&mut self.scene) }];
            // Asked before drawing, so that the calm surface is drawn once more.
            let moves = shore.moves();
            if let Err(error) = shore.surface.present(renderer, display, qh, &mut passes) {
                log::error!("cannot draw the edge: {error:#}");
            }
            if let Some(last) = passes.last_mut() {
                self.scene = std::mem::take(&mut last.scene);
            }
            if moves {
                shore.surface.damage_all();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use chili_ipc::link::Away;

    use super::*;

    #[test]
    fn the_pointer_is_not_shown_right_at_an_edge() {
        let screen = [100.0, 0.0, 1000.0, 500.0];
        assert_eq!(off_the_edge([1099.0, 200.0], screen), [1076.0, 200.0]);
        assert_eq!(off_the_edge([100.0, 499.0], screen), [124.0, 476.0]);
        assert_eq!(off_the_edge([600.0, 200.0], screen), [600.0, 200.0]);
    }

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
