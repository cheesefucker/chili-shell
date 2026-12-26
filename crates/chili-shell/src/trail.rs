//! The dot of the pen and the drop around it. The drop is round while the pen stays, and is drawn
//! out into a tail along its way when it goes. They are one picture, so nothing of it comes late: the
//! cursor has nothing in it meanwhile, see `system/dot.rs`. It has a surface of its own over
//! everything, which is there only while the pen is, and only the place around it is drawn again.

use std::{
    collections::VecDeque,
    ffi::c_void,
    time::{Duration, Instant},
};

use chili_gfx::{Output, Pass, Renderer, Scene, shaders};
use smithay_client_toolkit::{
    reexports::client::{QueueHandle, protocol::wl_surface::WlSurface},
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer},
    },
};

use crate::{
    app::App,
    surface::Surface,
    ui::{
        paint::{Paint, Uniforms},
        text::Text,
        theme::Theme,
    },
};

/// A point of the line is seen for so long.
const LIFE: Duration = Duration::from_millis(230);
/// The surface waits for the pen this long before it goes.
const WAITS: Duration = Duration::from_secs(4);
/// How thick the drop is while the pen stays, and at the end of its tail.
const ROUND: f32 = 6.5;
const THIN: f32 = 0.6;
/// It is so much thinner when the tail is as long as this: what the tail has is not here.
const DRAWN: f32 = 0.24;
const LONG: f32 = 260.0;
/// Its light reaches this far.
const LIGHT: f32 = 14.0;
/// It comes and goes in this time.
const COMES: f32 = 0.13;
/// A pen in a hand never stays quite still. One that lies near the screen loses its drop, for a
/// mouse may take the dot away.
const LIES: Duration = Duration::from_millis(1200);
/// A hand that is so far from its last place has not drawn a way there.
const LEAP: f32 = 420.0;
/// A frame is seen so long after it is drawn, and the dot does not wait for it.
const AHEAD: Duration = Duration::from_millis(11);
/// The speed of the pen is taken from so much of its way.
const PACE: Duration = Duration::from_millis(26);
/// While the pen was told of so lately, its newest place is asked for right before drawing.
const GOES: Duration = Duration::from_millis(40);
/// The tail is looked at in so many places, as `drop.frag` has it.
const NODES: usize = 24;
/// The curve is measured in steps of this length, or in so many.
const STEP: f32 = 3.0;
const MOST: f32 = 300.0;

#[derive(Debug, Clone, Copy)]
struct Point {
    at: [f32; 2],
    since: Instant,
}

/// A drop that has flown goes out in this time, and still follows the pointer while it does.
const FADES: f32 = 0.5;

/// The drop flies by itself from a point to another one, or to the pointer and on with it.
#[derive(Debug, Clone, Copy)]
struct Flight {
    from: [f32; 2],
    to: Option<[f32; 2]>,
    since: Instant,
    lasts: Duration,
}

pub struct Trail {
    flight: Option<Flight>,
    points: VecDeque<Point>,
    /// The output the pen is over, and where it begins.
    output: String,
    origin: [f32; 2],
    surface: Option<Surface>,
    /// The output of the surface.
    on: String,
    /// The pen is near the screen, and its tip touches it.
    near: bool,
    down: bool,
    /// Where the dot is, as far as it is known.
    head: Option<[f32; 2]>,
    /// How much of the drop is there, from 0 to 1, and when that was so.
    shown: f32,
    at: Instant,
    /// The drop of the last frame.
    last: (Vec<[f32; 4]>, f32),
    /// When the pen was here last.
    heard: Option<Instant>,
    /// Where the last frame has drawn.
    drawn: Option<[f32; 4]>,
    scene: Scene,
}

/// A smooth curve through the points `b` and `c`.
fn between([a, b, c, d]: [[f32; 2]; 4], t: f32) -> [f32; 2] {
    std::array::from_fn(|i| {
        let (a, b, c, d) = (a[i], b[i], c[i], d[i]);
        b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
    })
}

/// The rectangle around both.
fn around(a: Option<[f32; 4]>, b: Option<[f32; 4]>) -> Option<[f32; 4]> {
    let (Some(a), Some(b)) = (a, b) else { return a.or(b) };
    let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
    Some([x, y, (a[0] + a[2]).max(b[0] + b[2]) - x, (a[1] + a[3]).max(b[1] + b[3]) - y])
}

impl Trail {
    pub fn new() -> Self {
        Self {
            flight: None,
            points: VecDeque::new(),
            output: String::new(),
            origin: [0.0; 2],
            surface: None,
            on: String::new(),
            near: false,
            down: false,
            head: None,
            shown: 0.0,
            at: Instant::now(),
            last: (Vec::new(), 0.0),
            heard: None,
            drawn: None,
            scene: Scene::default(),
        }
    }

    pub fn owns(&self, wl: &WlSurface) -> bool {
        self.surface.as_ref().is_some_and(|s| s.is(wl))
    }

    pub fn surface_mut(&mut self) -> Option<&mut Surface> {
        self.surface.as_mut()
    }

    /// The pen is over this output, and at this point of it if it moves.
    pub fn go(&mut self, output: &str, origin: [f32; 2], at: Option<[f32; 2]>) {
        let now = Instant::now();
        self.heard = Some(now);
        self.near = true;
        self.origin = origin;
        if self.output != output {
            self.output = output.to_owned();
            self.points.clear();
            self.head = None;
        }
        if let Some(at) = at {
            self.down = false;
            self.add(at, now);
        }
    }

    /// Lets a drop fly over this output, from a point to another one or to the pointer.
    pub fn fly(&mut self, output: &str, origin: [f32; 2], from: [f32; 2], to: Option<[f32; 2]>, lasts: Duration) {
        self.points.clear();
        self.head = None;
        self.go(output, origin, Some(from));
        // It is there at once: it has come out of something, or was the pointer.
        self.shown = 1.0;
        self.flight = Some(Flight { from, to, since: Instant::now(), lasts });
    }

    /// The next point of the flight.
    fn flown(&mut self, now: Instant) {
        let Some(flight) = self.flight else { return };
        let took = now.saturating_duration_since(flight.since).as_secs_f32();
        let part = took / flight.lasts.as_secs_f32();
        let pointer = || crate::system::hyprland::pointer().map(|at| [at[0] - self.origin[0] + 0.5, at[1] - self.origin[1] + 0.5]);
        // It begins to go out a little before it is there, and is let go only when nothing is left.
        let fades = ((took - flight.lasts.as_secs_f32() * 0.8) / FADES).clamp(0.0, 1.0);
        self.shown = 1.0 - fades * fades * (3.0 - 2.0 * fades);
        if let Some(to) = flight.to.or_else(pointer) {
            let part = part.min(1.0);
            let eased = 1.0 - (1.0 - part).powi(3);
            self.heard = Some(now);
            self.add([0, 1].map(|i| flight.from[i] + (to[i] - flight.from[i]) * eased), now);
        }
        if fades >= 1.0 {
            self.flight = None;
            self.shown = 0.0;
            self.points.clear();
            self.leave();
        }
    }

    /// The pen has left the screen.
    pub fn leave(&mut self) {
        self.near = false;
        self.down = false;
        self.heard = Some(Instant::now());
    }

    fn add(&mut self, at: [f32; 2], now: Instant) {
        let far = self.head.map_or(0.0, |head| (head[0] - at[0]).hypot(head[1] - at[1]));
        if far > LEAP || self.shown == 0.0 {
            self.points.clear();
        }
        self.head = Some(at);
        if self.points.back().is_none_or(|last| last.at != at) {
            self.points.push_back(Point { at, since: now });
        }
    }

    /// The tip touches: what it draws is a line already, and the drop melts under it.
    pub fn stop(&mut self) {
        self.down = true;
    }

    /// The pen is in a hand, and has not only been left near the screen.
    pub fn held(&self) -> bool {
        // While it draws, its way is not told.
        self.near && (self.down || self.heard.is_some_and(|at| at.elapsed() < LIES))
    }

    /// It is there to draw the dot.
    pub fn draws(&self) -> bool {
        self.surface.as_ref().is_some_and(|s| s.target.is_some())
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.surface.as_ref()?;
        let heard = self.heard?;
        if !self.near { Some(heard + WAITS) } else { (self.shown > 0.0).then_some(heard + LIES) }
    }

    pub fn close(&mut self, renderer: &mut Renderer) {
        if let Some(mut surface) = self.surface.take() {
            surface.destroy(renderer);
        }
        self.drawn = None;
        self.last = (Vec::new(), 0.0);
        self.shown = 0.0;
        self.points.clear();
    }

    /// Makes the surface when the pen comes, and lets it go some time after.
    pub fn sync(app: &mut App, qh: &QueueHandle<App>) {
        let trail = &mut app.trail;
        let wanted = !app.locker.active && (trail.near || trail.heard.is_some_and(|at| at.elapsed() < WAITS));
        if trail.surface.is_some() && (!wanted || trail.on != trail.output) {
            let points = std::mem::take(&mut trail.points);
            trail.close(&mut app.renderer);
            trail.points = points;
        }
        if !wanted {
            trail.heard = None;
            trail.points.clear();
            return;
        }
        if trail.surface.is_some() {
            return;
        }
        let Some(output) = app.screens.iter().find(|s| s.name == app.trail.output).map(|s| s.output.clone()) else { return };
        let surface = app.layer_surface(qh, &output, Layer::Overlay, "chili-trail", Anchor::all());
        surface.layer().set_exclusive_zone(-1);
        surface.layer().set_keyboard_interactivity(KeyboardInteractivity::None);
        surface.set_input(&app.compositor, Some(&[]));
        surface.layer().commit();
        app.trail.on = app.trail.output.clone();
        app.trail.surface = Some(surface);
    }

    /// Where the dot will be when the frame is seen, while it moves.
    fn ahead(&self, now: Instant) -> Option<Point> {
        let last = self.points.back()?;
        let since = |p: &Point| now.saturating_duration_since(p.since);
        if since(last) > AHEAD {
            return None;
        }
        let first = self.points.iter().find(|p| since(p) <= PACE)?;
        let took = last.since.saturating_duration_since(first.since).as_secs_f32();
        if took < 0.004 {
            return None;
        }
        let part = AHEAD.as_secs_f32() / took;
        Some(Point { at: std::array::from_fn(|i| last.at[i] + (last.at[i] - first.at[i]) * part), since: now })
    }

    /// The drop from the dot to the end of its tail: where, how thick, and how much life is left.
    fn nodes(&self, now: Instant) -> Vec<[f32; 4]> {
        let Some(head) = self.points.back().map(|p| p.at).or(self.head) else { return Vec::new() };
        let points: Vec<Point> = self.points.iter().rev().copied().collect();
        let left = |p: &Point| 1.0 - (now.saturating_duration_since(p.since).as_secs_f32() / LIFE.as_secs_f32()).min(1.0);
        let far = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
        let rough: f32 = points.windows(2).map(|p| far(p[0].at, p[1].at)).sum();
        let step = STEP.max(rough / MOST);
        // The places of the curve with the way to them and their life. The dot itself does not cool.
        let mut curve = vec![(head, 0.0, 1.0)];
        for i in 1..points.len() {
            let near = |at: usize| points[at.min(points.len() - 1)].at;
            let part = [near(i.saturating_sub(2)), near(i - 1), near(i), near(i + 1)];
            let count = (far(part[1], part[2]) / step).ceil().max(1.0);
            let from = if i == 1 { 1.0 } else { left(&points[i - 1]) };
            for n in 1..=count as usize {
                let t = n as f32 / count;
                let at = between(part, t);
                let before = curve[curve.len() - 1];
                curve.push((at, before.1 + far(at, before.0), from + (left(&points[i]) - from) * t));
            }
        }
        let long = curve[curve.len() - 1].1;
        // One that has flown shrinks to nothing.
        let least = if self.flight.is_some() { 0.0 } else { 0.35 };
        let thick = ROUND * (1.0 - DRAWN * (long / LONG).min(1.0)) * (least + (1.0 - least) * self.shown);
        let mut index = 0;
        (0..NODES)
            .map(|n| {
                let way = long * n as f32 / (NODES - 1) as f32;
                while index + 2 < curve.len() && curve[index + 1].1 < way {
                    index += 1;
                }
                let (a, b) = (curve[index], curve[(index + 1).min(curve.len() - 1)]);
                let t = if b.1 > a.1 { ((way - a.1) / (b.1 - a.1)).clamp(0.0, 1.0) } else { 0.0 };
                let life = a.2 + (b.2 - a.2) * t;
                [a.0[0] + (b.0[0] - a.0[0]) * t, a.0[1] + (b.0[1] - a.0[1]) * t, THIN + (thick - THIN).max(0.0) * life.powf(1.25), life]
            })
            .collect()
    }

    /// The place of a far pen comes in bursts, so nothing is guessed from its speed, and its dot is the
    /// cursor.
    pub fn draw(&mut self, theme: &Theme, dot: bool, far: bool, text: &mut Text, renderer: &mut Renderer, display: *mut c_void, qh: &QueueHandle<App>) {
        let now = Instant::now();
        while self.points.front().is_some_and(|p| now.saturating_duration_since(p.since) >= LIFE) {
            self.points.pop_front();
        }
        let Some(mut surface) = self.surface.take() else { return };
        // The dot has gone on since the pen was heard.
        self.flown(now);
        let goes = self.flight.is_none() && self.near && !self.points.is_empty() && self.heard.is_some_and(|at| now.saturating_duration_since(at) < GOES);
        let shows = surface.configured && !surface.waiting;
        if goes && shows && let Some(at) = crate::system::hyprland::pointer() {
            self.add([at[0] - self.origin[0] + 0.5, at[1] - self.origin[1] + 0.5], now);
        }
        let wanted = if self.near && !self.down && self.head.is_some() && self.heard.is_some_and(|at| now.saturating_duration_since(at) < LIES) { 1.0 } else { 0.0 };
        if shows && self.flight.is_none() {
            let step = now.saturating_duration_since(self.at).as_secs_f32().min(0.034) / COMES;
            self.shown += (wanted - self.shown).clamp(-step, step);
            self.at = now;
        }
        let far = far || self.flight.is_some();
        let dot = dot && !far && self.near;
        let ahead = self.ahead(now).filter(|_| !far);
        self.points.extend(ahead);
        let nodes = self.nodes(now);
        if ahead.is_some() {
            self.points.pop_back();
        }
        let drop = (nodes, self.shown);
        // Once the pen stays and the tail is gone, nothing is drawn again.
        if drop != self.last || self.shown != wanted || self.flight.is_some() {
            surface.dirty = true;
        }
        if surface.ready() {
            let far = ROUND + LIGHT;
            let drawn = drop
                .0
                .iter()
                .filter(|_| drop.1 > 0.0)
                .fold(None, |all, [x, y, ..]| around(all, Some([(x - far).floor(), (y - far).floor(), 2.0 * far + 1.0, 2.0 * far + 1.0])));
            if let Some(rect) = around(self.drawn, drawn) {
                surface.damage(rect);
            }
            self.drawn = drawn;
            self.scene.clear();
            let mut paint = Paint { scene: &mut self.scene, text, renderer, scale: surface.scale as f32, clip: None, origin: [0.0, 0.0] };
            if let Some(area) = drawn {
                let mut u = Uniforms::new(drop.1);
                u.float(theme.glow().min(1.5)).float(theme.crt()).float(if dot { 1.0 } else { 0.0 }).vec4(area).vec4(theme.accent);
                for node in &drop.0 {
                    u.vec4(*node);
                }
                paint.effect("drop", shaders::DROP_FRAG, area, &mut u, [None; 4]);
            }
            self.last = drop;
            let size = [surface.width as f32, surface.height as f32];
            let mut passes = vec![Pass { output: Output::Screen, size, origin: [0.0, 0.0], clear: Some([0.0; 4]), scene: std::mem::take(&mut self.scene) }];
            if let Err(error) = surface.present(renderer, display, qh, &mut passes) {
                log::error!("cannot draw the trail of the pen: {error:#}");
            }
            if let Some(last) = passes.last_mut() {
                self.scene = std::mem::take(&mut last.scene);
            }
        }
        self.surface = Some(surface);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_goes_through_its_points() {
        let curve = [[0.0, 0.0], [10.0, 0.0], [20.0, 10.0], [20.0, 20.0]];
        assert_eq!(between(curve, 0.0), [10.0, 0.0]);
        assert_eq!(between(curve, 1.0), [20.0, 10.0]);
    }

    #[test]
    fn it_goes_ahead_only_while_the_pen_moves() {
        let now = Instant::now();
        let mut trail = Trail::new();
        for i in 0..3u32 {
            trail.points.push_back(Point { at: [i as f32 * 14.0, 5.0], since: now - AHEAD * (2 - i) });
        }
        let ahead = trail.ahead(now).unwrap().at;
        assert!((ahead[0] - 42.0).abs() < 0.1 && ahead[1] == 5.0, "{ahead:?}");
        assert!(trail.ahead(now + AHEAD * 2).is_none());
    }

    #[test]
    fn a_drop_is_round_until_it_is_drawn_out() {
        let now = Instant::now();
        let mut trail = Trail::new();
        assert!(trail.nodes(now).is_empty());
        trail.shown = 1.0;
        trail.head = Some([50.0, 50.0]);
        assert!(trail.nodes(now).iter().all(|n| *n == [50.0, 50.0, ROUND, 1.0]));
        for i in 0..6u64 {
            trail.points.push_back(Point { at: [i as f32 * 20.0, 50.0], since: now - LIFE + LIFE / 6 * (i as u32 + 1) });
        }
        let nodes = trail.nodes(now);
        assert_eq!(nodes.len(), NODES);
        assert_eq!(nodes[0][..2], [100.0, 50.0]);
        assert!(nodes[NODES - 1][0].abs() < 0.1);
        assert!(nodes.windows(2).all(|n| n[0][2] >= n[1][2] && n[0][3] >= n[1][3]));
        assert!(nodes[0][2] < ROUND);
    }
}
