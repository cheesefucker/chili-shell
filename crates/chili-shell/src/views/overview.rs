//! The desktop taken apart: the camera goes back, and the windows rise over their workspace.
//! The other workspaces stand at the sides, the special ones above and below. The desktop goes
//! along to the one the camera stands before. A window that is held for a moment can be dragged
//! to another workspace, to a side of another window, or into its middle to change places with it.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use chili_gfx::{Output, Pass, Scene, TextureId, renderer::Renderer, shaders};

use chili_services::hand::Phase;

use crate::{
    shell::Shell,
    system::hyprland::{self, Client, Do, Way},
    ui::{
        input::{Fingers, Input, Key, Keysym, LEFT, Stroke, inside},
        flick::Pace,
        motion::Spring,
        paint::{Paint, Uniforms},
        text::Font,
        theme::{Color, LETTERS, RADIUS, alpha, mix},
        tube::Canvas,
    },
};

/// How near to the desktop it begins to be seen through.
const MELTS: f32 = 0.025;
/// A window comes into the hand after it was held this long. Moved sooner, the hand turns the room.
const HOLD: Duration = Duration::from_millis(420);
/// A hand that creeps further than this, in pixels, does not rest yet, and the time begins again.
const CREEP: f32 = 4.0;
/// How far a hand that stands still may slip, in pixels.
const SLIP: f32 = 10.0;
/// A window that waits at the edge calls the next workspace so often.
const EDGE: Duration = Duration::from_millis(480);
/// So long after a command the workspaces may not be known yet as they are.
const ECHO: Duration = Duration::from_millis(500);

/// So long after it closed Hyprland may still go back to the window that had the keys before.
const BOUNCE: Duration = Duration::from_millis(700);

/// How far apart the desks of a tablet lie, in their own widths.
const APART: f32 = 1.06;
/// A program that asks something first gets its window back after this.
const STAYS: Duration = Duration::from_millis(1600);
/// A window that was put down waits so long in the air to hear where it belongs now.
const LANDS: Duration = Duration::from_millis(250);
/// A program needs this long to draw itself in its new size, and the pictures are taken one by one.
const REDRAWS: Duration = Duration::from_millis(140);
const APIECE: Duration = Duration::from_millis(40);
/// One that has not drawn itself by then is looked at again, so many times.
const LOOKS: u32 = 6;
/// The cross of a window, large enough for a finger.
const CROSS: f32 = 46.0;
/// The camera leans to the pointer in about this many seconds.
const LEANS: f32 = 0.06;

/// What the fingers did in this time before they let go is how fast they went.
const LATE: Duration = Duration::from_millis(100);
/// Fingers that go faster than this swipe quickly, in screens a second.
const QUICK: f32 = 0.28;
/// The desks catch up with the fingers in about this many seconds.
const CATCH: f32 = 0.07;

/// A matrix of four rows, as Qt writes them.
type M = [[f32; 4]; 4];

fn mul(a: &M, b: &M) -> M {
    let mut out = [[0.0; 4]; 4];
    for (r, row) in out.iter_mut().enumerate() {
        for (c, cell) in row.iter_mut().enumerate() {
            *cell = (0..4).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    out
}

fn shift(x: f32, y: f32, z: f32) -> M {
    [[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, y], [0.0, 0.0, 1.0, z], [0.0, 0.0, 0.0, 1.0]]
}

fn scaled(s: f32) -> M {
    [[s, 0.0, 0.0, 0.0], [0.0, s, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

/// Degrees to the side, and up.
fn about(side: f32, up: f32) -> M {
    let (sa, ca) = side.to_radians().sin_cos();
    let (sb, cb) = up.to_radians().sin_cos();
    [[ca, 0.0, sa, 0.0], [sb * sa, cb, -sb * ca, 0.0], [-cb * sa, sb, cb * ca, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

/// Where a point of a plane is seen, if it is in front of the camera.
fn seen(m: &M, x: f32, y: f32, z: f32) -> Option<[f32; 2]> {
    let w = m[3][0] * x + m[3][1] * y + m[3][2] * z + m[3][3];
    if w <= 1e-3 {
        return None;
    }
    Some([
        (m[0][0] * x + m[0][1] * y + m[0][2] * z + m[0][3]) / w,
        (m[1][0] * x + m[1][1] * y + m[1][2] * z + m[1][3]) / w,
    ])
}

/// The other way round: what is at this point of the screen, at the given height.
fn under(m: &M, at: [f32; 2], z: f32) -> [f32; 2] {
    let a = m[0][0] - at[0] * m[3][0];
    let b = m[0][1] - at[0] * m[3][1];
    let c = (m[0][2] - at[0] * m[3][2]) * z + m[0][3] - at[0] * m[3][3];
    let d = m[1][0] - at[1] * m[3][0];
    let e = m[1][1] - at[1] * m[3][1];
    let f = (m[1][2] - at[1] * m[3][2]) * z + m[1][3] - at[1] * m[3][3];
    let all = a * e - b * d;
    if all.abs() < 1e-9 {
        return [f32::MAX, f32::MAX];
    }
    [(b * f - c * e) / all, (c * d - a * f) / all]
}

/// The inverse of the homography that takes a plane to the screen.
fn inverse_plane(m: &M) -> Option<[[f32; 3]; 3]> {
    let h = [[m[0][0], m[0][1], m[0][3]], [m[1][0], m[1][1], m[1][3]], [m[3][0], m[3][1], m[3][3]]];
    let det = h[0][0] * (h[1][1] * h[2][2] - h[1][2] * h[2][1]) - h[0][1] * (h[1][0] * h[2][2] - h[1][2] * h[2][0])
        + h[0][2] * (h[1][0] * h[2][1] - h[1][1] * h[2][0]);
    if det.abs() < 1e-12 {
        return None;
    }
    let i = 1.0 / det;
    Some([
        [
            (h[1][1] * h[2][2] - h[1][2] * h[2][1]) * i,
            (h[0][2] * h[2][1] - h[0][1] * h[2][2]) * i,
            (h[0][1] * h[1][2] - h[0][2] * h[1][1]) * i,
        ],
        [
            (h[1][2] * h[2][0] - h[1][0] * h[2][2]) * i,
            (h[0][0] * h[2][2] - h[0][2] * h[2][0]) * i,
            (h[0][2] * h[1][0] - h[0][0] * h[1][2]) * i,
        ],
        [
            (h[1][0] * h[2][1] - h[1][1] * h[2][0]) * i,
            (h[0][1] * h[2][0] - h[0][0] * h[2][1]) * i,
            (h[0][0] * h[1][1] - h[0][1] * h[1][0]) * i,
        ],
    ])
}

/// The camera. Everything is measured from the middle of the screen, in its own pixels.
struct Camera {
    wide: f32,
    high: f32,
    focal: f32,
    view: M,
    /// The desks lie side by side, as on a tablet.
    flat: bool,
}

/// How large a desk is before the camera of a tablet.
fn share(size: [f32; 2], flat: bool) -> f32 {
    match (size[1] > size[0], flat) {
        (true, true) => 0.74,
        (true, false) => 0.7,
        (false, true) => 0.66,
        (false, false) => 0.62,
    }
}

impl Camera {
    fn new(size: [f32; 2], part: f32, turn: [f32; 2], flat: bool) -> Self {
        let [wide, high] = size;
        let focal = wide.max(high) * 0.9;
        let depth = focal * (1.0 / share(size, flat) - 1.0) * part;
        let middle = [wide / 2.0, high / 2.0 - high * 0.025 * part];
        let lens = [
            [1.0, 0.0, middle[0] / focal, middle[0]],
            [0.0, 1.0, middle[1] / focal, middle[1]],
            [0.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0 / focal, 1.0],
        ];
        let view = mul(&mul(&lens, &shift(0.0, 0.0, depth)), &about(turn[0] * part, turn[1] * part));
        Self { wide, high, focal, view, flat }
    }

    /// A workspace that is so many places away from the middle one, to the side and up or down.
    fn stand(&self, far: f32, up: f32) -> M {
        if self.flat {
            return mul(&self.view, &shift(far * self.wide * APART, up * self.high * 1.2, 0.0));
        }
        let a = far.abs();
        let near = a.min(1.0);
        let rest = a - near;
        let side = if far < 0.0 { -1.0 } else { 1.0 };
        let b = up.abs();
        let close = b.min(1.0);
        let beyond = b - close;
        let way = if up < 0.0 { -1.0 } else { 1.0 };
        let x = side * self.wide * (0.92 * near + 0.5 * rest);
        let y = way * self.high * (1.12 * close + 0.6 * beyond);
        let z = self.focal * (0.3 * near + 0.36 * rest + 0.3 * close + 0.36 * beyond);
        mul(&mul(&self.view, &shift(x, y, z)), &about(side * 52.0 * near, -way * 40.0 * close))
    }
}

/// What the workspaces of this screen are.
struct Room {
    /// Special workspaces stand to the left of the first one, at 0, -1 and so on.
    specials: Vec<String>,
    first: i64,
    count: i64,
    active: i64,
    special: Option<String>,
    /// The usual workspace, also while a special one is over it.
    column: i64,
    /// Those that are on other screens.
    elsewhere: Vec<i64>,
    monitor: [f32; 2],
}

impl Room {
    fn read(shell: &Shell, screen: &str) -> Self {
        let hypr = &shell.hypr;
        let mut specials: Vec<String> = shell.config.overview.special.clone();
        let mut found: Vec<String> = hypr
            .workspaces
            .iter()
            .filter_map(|w| w.name.strip_prefix("special:").map(str::to_owned))
            .collect();
        found.sort();
        for name in found {
            if !specials.contains(&name) {
                specials.push(name);
            }
        }
        let monitor = hypr.monitor(screen);
        let special = monitor.and_then(|m| m.special.clone()).map(|s| s.trim_start_matches("special:").to_owned());
        let current = monitor.map_or(1, |m| m.workspace);
        let active = match special.as_ref().and_then(|s| specials.iter().position(|n| n == s)) {
            Some(index) => -(index as i64),
            None => current,
        };
        // The last one is always empty, as a place for something new. Standing on it does not
        // add another.
        let used = hypr
            .workspaces
            .iter()
            .filter(|w| w.id > 0 && w.windows > 0)
            .map(|w| w.id + 1)
            .max()
            .unwrap_or(0)
            .max(current);
        let count = (shell.config.bar.workspaces as i64).max(used).max(1);
        Self {
            first: 1 - specials.len() as i64,
            specials,
            count,
            active,
            special,
            column: current.max(1),
            elsewhere: hypr.workspaces.iter().filter(|w| w.id > 0 && w.monitor != screen).map(|w| w.id).collect(),
            monitor: monitor.map_or([0.0; 2], |m| [m.x as f32, m.y as f32]),
        }
    }

    fn special_at(&self, id: i64) -> Option<&str> {
        if id < 1 { self.specials.get((-id) as usize).map(String::as_str) } else { None }
    }

    fn title_of(&self, id: i64) -> String {
        match self.special_at(id) {
            Some(name) => name.to_owned(),
            None => format!("{id:02}"),
        }
    }

    /// As Hyprland knows it.
    fn name_of(&self, id: i64) -> String {
        match self.special_at(id) {
            Some(name) => format!("special:{name}"),
            None => id.to_string(),
        }
    }

    fn highest(&self) -> i64 {
        -((self.specials.len() as i64 + 1) / 2)
    }

    fn lowest(&self) -> i64 {
        self.specials.len() as i64 / 2
    }

    /// From the one that was not used for the longest time.
    fn windows<'a>(&self, shell: &'a Shell, id: i64) -> Vec<&'a Client> {
        let name = self.name_of(id);
        let mut list: Vec<&Client> = shell
            .hypr
            .clients
            .iter()
            .filter(|c| if id >= 1 { c.workspace == id && !c.workspace_name.starts_with("special:") } else { c.workspace_name == name })
            .collect();
        list.sort_by_key(|c| std::cmp::Reverse(c.focus));
        list
    }
}

/// The rows of the special workspaces: the first is above the usual ones, the second below,
/// and so on further out.
fn row_of(id: i64) -> i64 {
    if id >= 1 {
        return 0;
    }
    let index = -id;
    if index % 2 == 0 { -(index / 2 + 1) } else { (index + 1) / 2 }
}

/// A window on its way.
struct Win {
    across: Spring,
    down: Spring,
    wide: Spring,
    tall: Spring,
    /// How high it lies over the workspace among the others.
    lift: Spring,
    raised: Spring,
    grab: Spring,
    /// How far up it has gone since it was told to close, in its own pixels.
    thrown: Spring,
    known: bool,
}

impl Win {
    fn new() -> Self {
        Self {
            across: Spring::new(0.0, 170.0, 18.0).precision(0.05),
            down: Spring::new(0.0, 170.0, 18.0).precision(0.05),
            wide: Spring::new(0.0, 170.0, 24.0).precision(0.05),
            tall: Spring::new(0.0, 170.0, 24.0).precision(0.05),
            lift: Spring::new(0.0, 170.0, 24.0).precision(0.05),
            raised: Spring::new(0.0, 260.0, 17.0).precision(0.001),
            grab: Spring::new(0.0, 280.0, 18.0).precision(0.001),
            thrown: Spring::new(0.0, 190.0, 24.0).precision(0.5),
            known: false,
        }
    }

    fn size(&self) -> [f32; 2] {
        [self.wide.value, self.tall.value]
    }

    fn moving(&self) -> bool {
        [&self.across, &self.down, &self.wide, &self.tall].iter().any(|s| s.moving())
    }

    fn step(&mut self, dt: f32) -> bool {
        [&mut self.across, &mut self.down, &mut self.wide, &mut self.tall, &mut self.lift, &mut self.raised, &mut self.grab, &mut self.thrown]
            .into_iter()
            .fold(false, |busy, spring| spring.step(dt) | busy)
    }

    /// How high it is, and how much smaller than on the desktop.
    fn poise(&self, part: f32, near: f32, flat: bool) -> (f32, f32) {
        let lift = self.lift.value * part * if flat { 0.25 } else { 0.35 + 0.65 * near };
        let up = lift + self.raised.value * if flat { 70.0 } else { 170.0 } * part.min(1.0);
        (up, 1.0 - 0.07 * part.min(1.0) - 0.25 * self.grab.value)
    }
}

#[derive(Clone)]
struct Drag {
    address: String,
    from: i64,
    /// The point of the window in the hand, in its own pixels.
    grip: [f32; 2],
    lift: f32,
    /// Where it was taken, until the hand has moved away from there.
    still: Option<[f32; 2]>,
}

/// Where a window in the hand would go among the others.
#[derive(Debug, Clone, PartialEq)]
struct Spot {
    /// The window under the hand, and the workspace it is on.
    address: String,
    station: i64,
    /// To this side of it, or in its place.
    way: Option<Way>,
}

impl Spot {
    /// What the window in the hand would take of this one, and what is left to it.
    fn parts(&self, [x, y, w, h]: [f32; 4]) -> ([f32; 4], [f32; 4]) {
        let (left, right) = ([x, y, w / 2.0, h], [x + w / 2.0, y, w / 2.0, h]);
        let (upper, lower) = ([x, y, w, h / 2.0], [x, y + h / 2.0, w, h / 2.0]);
        match self.way {
            Some(Way::Left) => (left, right),
            Some(Way::Right) => (right, left),
            Some(Way::Up) => (upper, lower),
            Some(Way::Down) => (lower, upper),
            None => ([x, y, w, h], [x, y, w, h]),
        }
    }
}

/// A window that was let go. It stays in the air until Hyprland has told where it belongs.
struct Landing {
    drag: Drag,
    at: Instant,
    /// Where it was before: its workspace, its place and its size.
    was: Option<(String, [i32; 2], [i32; 2])>,
}

/// The light over the place that a window would take. It glides from one to the next.
struct Hint {
    rect: [Spring; 4],
    shown: Spring,
    station: i64,
    up: f32,
}

impl Hint {
    fn new() -> Self {
        Self {
            rect: [Spring::new(0.0, 420.0, 38.0).precision(0.05); 4],
            shown: Spring::new(0.0, 420.0, 40.0).precision(0.004),
            station: 0,
            up: 0.0,
        }
    }

    fn go(&mut self, to: Option<(i64, [f32; 4], f32)>) {
        self.shown.set(if to.is_some() { 1.0 } else { 0.0 });
        let Some((station, rect, up)) = to else { return };
        let fresh = self.shown.value < 0.01 || self.station != station;
        for (spring, to) in self.rect.iter_mut().zip(rect) {
            if fresh { spring.jump(to) } else { spring.set(to) }
        }
        self.station = station;
        self.up = up;
    }

    fn step(&mut self, dt: f32) -> bool {
        self.rect.iter_mut().fold(self.shown.step(dt), |busy, spring| spring.step(dt) | busy)
    }
}

/// The part of a picture that fills a window of another shape without being stretched.
fn filled(picture: [u32; 2], size: [f32; 2]) -> [f32; 4] {
    let [pw, ph] = picture.map(|v| v.max(1) as f32);
    let scale = (pw / size[0]).min(ph / size[1]);
    [0.0, 0.0, size[0] * scale / pw, size[1] * scale / ph]
}

/// The side of a window that a point is near to, in parts of it. The middle is no side.
fn side(at: [f32; 2]) -> Option<Way> {
    let [x, y] = at;
    [(x, Way::Left), (1.0 - x, Way::Right), (y, Way::Up), (1.0 - y, Way::Down)]
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .filter(|(far, _)| *far < 0.3)
        .map(|(_, way)| way)
}

/// A window that was told to close.
struct Closing {
    address: String,
    from: i64,
    at: Instant,
}

#[derive(Clone, PartialEq)]
enum Hit {
    Mark(i64),
    /// The cross of a window.
    Cross(i64, String),
    Window(i64, String),
    Plate(i64),
    Room,
}

/// What a window was drawn as, for the pointer.
struct Drawn {
    station: i64,
    address: String,
    place: M,
    size: [f32; 2],
    lift: f32,
    cross: Option<[f32; 4]>,
    /// It is one of the tiles.
    tiled: bool,
    /// Its workspace as it was drawn, how high over it the window is, and where it belongs there. What
    /// is under the hand goes by that, for the window itself may be giving way.
    stand: M,
    up: f32,
    home: [f32; 4],
}

/// The button went down here.
#[derive(Clone)]
struct Press {
    at: [f32; 2],
    hit: Hit,
    /// Where the hand rests, and since when.
    rest: [f32; 2],
    since: Instant,
}

/// What Hyprland was told last.
struct Told {
    at: Instant,
    special: Option<String>,
    column: i64,
}

/// The workspace that was chosen when the overview closed.
struct Chosen {
    id: i64,
    at: Instant,
    /// Hyprland was seen on it.
    reached: bool,
}

/// The hand turns everything: along the row, across the rows, or both at once.
#[derive(Clone, Copy)]
struct Turn {
    /// Whether it goes along the row, and whether across the rows.
    ways: [bool; 2],
    /// Where the camera stood when it began.
    from: [f32; 2],
    pace: [Pace; 2],
}

/// How fast each way counts when the hand lets go. A hand that throws the desks to the side does
/// not mean the little that it goes up with that.
fn meant([x, y]: [f32; 2]) -> [f32; 2] {
    let least = x.abs().max(y.abs()) * 0.5;
    [x, y].map(|v| if v.abs() < least { 0.0 } else { v })
}

/// The desk where the fingers let go, which came from one place in the row to another, at a speed
/// in screens a second. A quick swipe goes at least one further, however short it is.
fn chosen(column: i64, from: f32, to: f32, speed: f32) -> i64 {
    if speed.abs() < QUICK {
        return to.round() as i64;
    }
    let way = speed.signum();
    let next = (to * way).ceil() as i64;
    let beside = if (to - from) * way > 0.0 { column * way as i64 + 1 } else { i64::MIN };
    next.max(beside) * way as i64
}

/// Three fingers take the desks along: the camera goes back under them, and comes down again over
/// the desk where they let go.
#[derive(Clone)]
struct Flight {
    /// How far the fingers have gone, and the farthest that they were.
    far: f32,
    reach: f32,
    /// How far away the camera was when they came.
    base: f32,
    /// How much of the way is not shown yet: the pictures of the windows came later than the fingers.
    lag: f32,
    /// Where the fingers were of late.
    steps: Vec<(Instant, f32)>,
    held: bool,
    /// The desk is chosen, and the camera is on its way there.
    landing: bool,
}

impl Flight {
    /// How fast the fingers go, in pixels a second. Those that have stopped do not go.
    fn pace(&self, now: Instant) -> f32 {
        let mut late = self.steps.iter().filter(|(at, _)| now.saturating_duration_since(*at) < LATE);
        let Some(first) = late.next() else { return 0.0 };
        let last = late.next_back().unwrap_or(first);
        (last.1 - first.1) / (last.0 - first.0).as_secs_f32().max(0.03)
    }
}

pub struct Overview {
    open: bool,
    flight: Option<Flight>,
    /// For fingers: the camera looks straight ahead, and the desks lie flat.
    flat: bool,
    /// How far the camera is turned to the pointer, to the side and up, in degrees.
    lean: [f32; 2],
    closing: Vec<Closing>,
    /// It was opened by a flight, and is still seen.
    flown: bool,
    /// How far away the camera was when it began to come down.
    top: f32,
    /// What it is drawn into while it melts.
    melting: Canvas,
    /// Open, or on its way with the fingers.
    shown: bool,
    /// From 0, when it looks exactly like the desktop, to 1. It goes a little over on its way.
    away: Spring,
    current: i64,
    /// The usual workspace that the camera stands over, also while it looks at a special one.
    column: i64,
    slide: Spring,
    rise: Spring,
    /// The desk that the special workspaces stand over. They go along to another one after the hand.
    over: Spring,
    at: [f32; 2],
    pointer: Option<[f32; 2]>,
    wins: HashMap<String, Win>,
    held: HashMap<i64, Spring>,
    lit: HashMap<i64, f32>,
    drag: Option<Drag>,
    landing: Option<Landing>,
    hint: Hint,
    /// Windows that have another size now, when to take their pictures, and how often still.
    stale: Vec<(Instant, String, u32)>,
    press: Option<Press>,
    /// The workspace under a dragged window.
    hovered: Option<i64>,
    /// The place for it among the tiles.
    spot: Option<Spot>,
    over_window: Option<String>,
    marks: Vec<(i64, [f32; 4])>,
    plates: Vec<(i64, M, f32)>,
    drawn: Vec<Drawn>,
    looked: Instant,
    waiting: Option<Instant>,
    /// The workspace that the desktop went to.
    stands: i64,
    /// The workspace that Hyprland showed a frame ago.
    active: i64,
    told: Option<Told>,
    /// The window to focus once it has left the screen.
    focus: Option<String>,
    chosen: Option<Chosen>,
    turned: f32,
    size: [f32; 2],
    /// How often the pictures of the windows are taken again.
    every: Duration,
    /// The hand turns the room to the next workspaces.
    turn: Option<Turn>,
    fingers: Fingers,
}

impl Overview {
    pub fn new() -> Self {
        Self {
            open: false,
            flight: None,
            flat: false,
            lean: [0.0; 2],
            closing: Vec::new(),
            flown: false,
            top: 1.0,
            melting: Canvas::default(),
            shown: false,
            away: Spring::new(0.0, 210.0, 21.0).precision(0.001),
            current: 1,
            column: 1,
            slide: Spring::new(1.0, 130.0, 23.0).precision(0.0005),
            rise: Spring::new(0.0, 130.0, 23.0).precision(0.0005),
            over: Spring::new(1.0, 130.0, 23.0).precision(0.0005),
            at: [0.0; 2],
            pointer: None,
            wins: HashMap::new(),
            held: HashMap::new(),
            lit: HashMap::new(),
            drag: None,
            landing: None,
            hint: Hint::new(),
            stale: Vec::new(),
            press: None,
            hovered: None,
            spot: None,
            over_window: None,
            marks: Vec::new(),
            plates: Vec::new(),
            drawn: Vec::new(),
            looked: Instant::now(),
            waiting: None,
            stands: 1,
            active: 1,
            told: None,
            focus: None,
            chosen: None,
            turned: 0.0,
            size: [1.0; 2],
            every: Duration::from_millis(125),
            turn: None,
            fingers: Fingers::default(),
        }
    }

    pub fn open(&self) -> bool {
        self.open
    }

    pub fn seen(&self) -> bool {
        // On the way back the desktop is there as soon as the camera is, without the rest of the spring.
        self.open || self.shown || self.flight.is_some() || self.away.value > 0.002
    }

    fn part(&self) -> f32 {
        self.away.value.max(0.0)
    }

    fn interval(shell: &Shell) -> Duration {
        let slow = shell.system.battery.as_ref().is_some_and(|b| !b.charging);
        Duration::from_millis(if slow { 1000 } else { 125 })
    }

    fn calm(&self) -> bool {
        self.open && (self.away.value - 1.0).abs() < 0.001 && !self.away.moving() && !self.slide.moving() && !self.rise.moving()
    }

    /// Three fingers, so many pixels to the side of where they took the desks.
    pub fn swipe(&mut self, phase: Phase, far: f32) {
        if phase == Phase::Down {
            if self.seen() {
                // They catch the desks as they are now.
                self.slide.jump(self.along());
            }
            self.turn = None;
            self.flight = Some(Flight { far, reach: 0.0, base: self.part().min(1.0), lag: 0.0, steps: vec![(Instant::now(), far)], held: true, landing: false });
        } else if let Some(flight) = &mut self.flight {
            flight.far = far;
            flight.reach = flight.reach.max(far.abs());
            flight.held = phase != Phase::Up;
            let now = Instant::now();
            if flight.held {
                flight.steps.retain(|(at, _)| now.saturating_duration_since(*at) < LATE);
                flight.steps.push((now, far));
            }
        }
    }

    /// How far away the camera is wanted during a flight. Even a short one is seen.
    fn height(&self, flight: &Flight) -> f32 {
        let t = (flight.reach / (self.size[0] * 0.3)).min(1.0);
        let least = if flight.held { 0.0 } else { 0.4 };
        (t * (2.0 - t)).max(flight.base).max(least)
    }

    /// The desks go with the fingers, and to the nearest one when these let go.
    fn fly(&mut self, room: &Room, dt: f32) {
        let Some(mut flight) = self.flight.take_if(|f| !f.landing) else { return };
        if self.turn.is_none() {
            self.begin_turn([true, false]);
        }
        flight.lag = if self.waiting.is_some() { flight.far } else { flight.lag * (-dt / CATCH).exp() };
        let desk = self.size[0] * 0.45;
        self.move_turn(room, [flight.far - flight.lag, 0.0], [desk; 2]);
        if flight.held {
            self.flight = Some(flight);
            return;
        }
        let from = self.turn.take().map_or(self.slide.value, |t| t.from[0]);
        let speed = -flight.pace(Instant::now()) / desk;
        let id = chosen(self.column, from, from - flight.far / desk, speed * desk / self.size[0]).clamp(1, room.count);
        self.slide.hold(false);
        self.slide.velocity = speed.clamp(-6.0, 6.0);
        // One on another screen stays there, and a special one stays if nothing else was chosen.
        if id != self.column && !room.elsewhere.contains(&id) {
            self.set_current(id);
        }
        flight.landing = true;
        self.flight = Some(flight);
    }

    /// The desk is near enough for the camera to come down.
    fn landed(&self) -> bool {
        self.flight.as_ref().is_some_and(|f| {
            f.landing && self.waiting.is_none() && self.part() > 0.8 * self.height(f) && (self.slide.value - self.column as f32).abs() < 0.2
        })
    }

    /// Where in the row the camera stands. Close to the desktop it is exactly over a desk.
    fn along(&self) -> f32 {
        self.near_desk(self.slide.value)
    }

    fn near_desk(&self, place: f32) -> f32 {
        let part = if self.flight.is_some() { 1.0 } else { (self.part() / self.top).min(1.0) };
        self.column as f32 + (place - self.column as f32) * part
    }

    fn begin_turn(&mut self, ways: [bool; 2]) {
        let from = [self.slide.value, self.rise.value];
        for (spring, _) in [&mut self.slide, &mut self.rise].into_iter().zip(ways).filter(|(_, held)| *held) {
            let at = spring.value;
            spring.jump(at);
            spring.hold(true);
        }
        self.turn = Some(Turn { ways, from, pace: [Pace::new(0.0); 2] });
    }

    /// So many pixels of the hand are one desk, which stays under it. In the room of a mouse the
    /// next desks stand farther away.
    fn reach(&self, upright: bool) -> f32 {
        let along = self.size[if upright { 1 } else { 0 }];
        match (self.flat, upright) {
            (true, true) => along * 1.2 * share(self.size, true),
            (true, false) => along * APART * share(self.size, true),
            (false, upright) => along * if upright { 1.12 } else { 0.92 } / (1.0 / share(self.size, false) + 0.3),
        }
    }

    /// The hand is this far from where it began, in pixels to the side and down.
    fn move_turn(&mut self, room: &Room, far: [f32; 2], desk: [f32; 2]) {
        let Some(turn) = &mut self.turn else { return };
        for (pace, far) in turn.pace.iter_mut().zip(far) {
            pace.go(far);
        }
        if turn.ways[0] {
            self.slide.set((turn.from[0] - far[0] / desk[0]).clamp(0.6, room.count as f32 + 0.4));
        }
        if turn.ways[1] {
            self.rise.set((turn.from[1] - far[1] / desk[1]).clamp(room.highest() as f32 - 0.4, room.lowest() as f32 + 0.4));
        }
    }

    /// Let go, it stands before the nearest workspace on its way.
    fn end_turn(&mut self, room: &Room) {
        let Some(Turn { ways, from, pace }) = self.turn.take() else { return };
        let speed = [0, 1].map(|i| if ways[i] { -pace[i].end() } else { 0.0 });
        let thrown = meant(speed);
        let level = self.level();
        let (mut column, mut row) = (self.column, level);
        if ways[0] {
            column = chosen(column, from[0], self.slide.value, thrown[0] / self.size[0]).clamp(1, room.count);
            self.slide.hold(false);
            self.slide.velocity = (speed[0] / self.reach(false)).clamp(-6.0, 6.0);
        }
        if ways[1] {
            row = chosen(level, from[1], self.rise.value, thrown[1] / self.size[1]).clamp(room.highest(), room.lowest());
            self.rise.hold(false);
            self.rise.velocity = (speed[1] / self.reach(true)).clamp(-6.0, 6.0);
        }
        // There is nothing beside a special workspace: to the side it is back into the row.
        if row == level && column != self.column {
            row = 0;
        }
        let id = if row == 0 { column } else { self.in_row(room, row) };
        self.set_current(id);
    }

    fn stroke(&mut self, room: &Room, stroke: Stroke) {
        if stroke.done {
            self.end_turn(room);
            return;
        }
        if self.turn.is_none() {
            self.begin_turn([true; 2]);
        }
        self.move_turn(room, stroke.way.map(|far| far * 2.6), self.size.map(|along| along * 0.45));
    }

    pub fn deadline(&self) -> Option<Instant> {
        if let Some(at) = [self.fingers.rest_at(), self.hold_at(), self.edge_at(), self.closing.iter().map(|c| c.at + STAYS).min(), self.stale.iter().map(|(at, ..)| *at).min()].into_iter().flatten().min() {
            return Some(at);
        }
        if let Some(until) = self.waiting {
            return Some(until);
        }
        (self.calm() && self.drag.is_none()).then(|| self.looked + self.every)
    }

    /// As it was before the overview opened.
    fn settle(&mut self, room: &Room) {
        self.column = room.column;
        self.set_current(room.active);
        self.stands = room.active;
        self.active = room.active;
        self.slide.jump(self.column as f32);
        self.over.jump(self.column as f32);
        self.rise.jump(row_of(self.current) as f32);
    }

    /// The desktop goes to the workspace that the camera stands before. One on another screen
    /// would take the pointer there, so that waits until the overview closes.
    fn follow(&mut self, room: &Room) {
        if self.current != self.stands && self.turn.is_none() && self.drag.is_none() && !room.elsewhere.contains(&self.current) {
            self.tell(room, self.current);
        }
    }

    fn tell(&mut self, room: &Room, id: i64) {
        let (special, column) = match self.told.take() {
            Some(told) if told.at.elapsed() < ECHO => (told.special, told.column),
            _ => (room.special.clone(), room.column),
        };
        let wanted = room.special_at(id).map(str::to_owned);
        // An open special workspace would stay over the other one.
        if special != wanted
            && let Some(name) = wanted.clone().or(special)
        {
            hyprland::run(Do::Special(name));
        }
        let usual = if wanted.is_none() { id } else { column };
        if usual != column {
            hyprland::run(Do::Workspace(usual));
        }
        self.stands = id;
        self.told = Some(Told { at: Instant::now(), special: wanted, column: usual });
    }

    /// Something else changed the workspace, like a key of Hyprland: the camera goes there.
    fn heed(&mut self, room: &Room) {
        if room.active == self.active {
            return;
        }
        self.active = room.active;
        if room.active != self.stands && self.told.as_ref().is_none_or(|t| t.at.elapsed() >= ECHO) {
            self.stands = room.active;
            if self.turn.is_none() && self.drag.is_none() {
                self.set_current(room.active);
            }
        }
    }

    fn level(&self) -> i64 {
        row_of(self.current)
    }

    fn set_current(&mut self, id: i64) {
        self.current = id;
        if id >= 1 {
            self.column = id;
        }
    }

    /// Along the row of the usual workspaces. From a special one it goes back down into the row.
    fn step(&mut self, room: &Room, way: i64) {
        self.set_current((self.column + way).clamp(1, room.count));
    }

    /// What is in a row, over the usual workspace of the camera.
    fn in_row(&self, room: &Room, row: i64) -> i64 {
        if row == 0 {
            return self.column;
        }
        let index = if row < 0 { (-row - 1) * 2 } else { row * 2 - 1 };
        if (index as usize) < room.specials.len() { -index } else { self.column }
    }

    /// Across the rows.
    fn climb(&mut self, room: &Room, way: i64) {
        let row = (self.level() + way).clamp(room.highest(), room.lowest());
        let id = self.in_row(room, row);
        self.set_current(id);
    }

    fn enter(&mut self, shell: &Shell, id: i64, then: Option<String>) {
        self.set_current(id);
        self.focus = then;
        shell.panels.borrow_mut().close();
    }

    /// The overview has left the screen and does not hold the keys any more, which Hyprland would
    /// not give to a window before.
    fn arrive(&mut self) {
        if let Some(address) = self.focus.take() {
            hyprland::run(Do::Focus(format!("address:{address}")));
        }
    }

    /// Once the overview gives the keys back, Hyprland gives them to the window that had them
    /// before, and goes to its workspace with that. It is sent back to the one that was chosen.
    fn insist(&mut self, room: &Room) {
        let Some(chosen) = &mut self.chosen else { return };
        if chosen.at.elapsed() > BOUNCE || room.elsewhere.contains(&chosen.id) {
            self.chosen = None;
        } else if room.active == chosen.id {
            chosen.reached = true;
        } else if chosen.reached || chosen.at.elapsed() > BOUNCE / 3 {
            hyprland::run(Do::Workspace(chosen.id));
            self.chosen = None;
        }
    }

    fn offset_of(&self, id: i64) -> [f32; 2] {
        let part = self.part().min(1.0);
        let place_x = self.along();
        let place_y = self.level() as f32 + (self.rise.value - self.level() as f32) * part;
        if id >= 1 { [id as f32 - place_x, -place_y] } else {
            [self.near_desk(self.over.value) - place_x, row_of(id) as f32 - place_y]
        }
    }

    /// Where the camera is to lean. A finger is not there before it touches, so it does not lean to
    /// one: it would jump.
    fn leaning(&self) -> [f32; 2] {
        if self.flat {
            return [0.0; 2];
        }
        [(self.at[0] / self.size[0].max(1.0) - 0.5) * -30.0, (self.at[1] / self.size[1].max(1.0) - 0.5) * 20.0]
    }

    fn camera(&self) -> Camera {
        Camera::new(self.size, self.part(), self.lean, self.flat)
    }

    /// Asks for new pictures of the windows that are seen.
    fn look(&mut self, shell: &Shell, room: &Room, all: bool) {
        let mut shots = shell.shots.borrow_mut();
        for id in room.first..=room.count {
            let far = {
                let o = self.offset_of(id);
                o[0].hypot(o[1])
            };
            if (all && far < 2.6) || id == self.current {
                for window in room.windows(shell, id) {
                    if all || id == self.current {
                        shots.want(&window.address);
                    }
                }
            }
        }
        self.looked = Instant::now();
    }

    pub fn update(&mut self, shell: &Shell, screen: &str, size: [f32; 2], dt: f32) -> bool {
        self.size = size;
        self.flat = shell.tablet();
        self.every = Self::interval(shell);
        let (open, pulled) = {
            let panels = shell.panels.borrow();
            (
                panels.open == "overview" && panels.screen == screen,
                panels.pulled("overview", screen),
            )
        };
        // Opened for good, it is not a flight any more.
        if self.landed() || open {
            if self.flight.take().is_some() {
                self.turn = None;
                self.slide.hold(false);
                self.top = if open { 1.0 } else { self.part().clamp(0.01, 1.0) };
            }
        }
        let shown = open || pulled.is_some() || self.flight.is_some();
        // It catches up with the fingers while the pictures of the windows come.
        (self.away.stiffness, self.away.damping) = if pulled.is_some() {
            (900.0, 60.0)
        } else if shown {
            (210.0, 21.0)
        } else {
            (320.0, 36.0)
        };
        if shown && !self.shown && self.flight.is_some() && self.away.value > 0.002 {
            // The next swipe came before the last one was over.
            let room = Room::read(shell, screen);
            self.look(shell, &room, true);
        } else if shown && !self.shown {
            self.flown = self.flight.is_some();
            self.top = 1.0;
            self.settle(&Room::read(shell, screen));
            self.away.jump(0.0);
            self.wins.clear();
            self.closing.clear();
            self.drag = None;
            self.landing = None;
            self.stale.clear();
            self.spot = None;
            self.press = None;
            self.turn = None;
            self.fingers = Fingers::default();
            self.slide.hold(false);
            self.rise.hold(false);
            self.focus = None;
            self.chosen = None;
            self.waiting = Some(Instant::now() + Duration::from_millis(220));
            // Where the pointer is when it opens, before it has moved.
            if self.flown {
                self.pointer = None;
                self.over_window = None;
                self.at = [size[0] / 2.0, size[1] / 2.0];
            } else if let Ok(answer) = hyprland::request("cursorpos")
                && let Some((x, y)) = answer.trim().split_once(',')
                && let (Ok(x), Ok(y)) = (x.trim().parse::<f32>(), y.trim().parse::<f32>())
            {
                let room = Room::read(shell, screen);
                self.at = [x - room.monitor[0], y - room.monitor[1]];
            } else {
                self.at = [size[0] / 2.0, size[1] / 2.0];
            }
            self.lean = self.leaning();
            let room = Room::read(shell, screen);
            self.look(shell, &room, true);
        }
        if !shown && self.shown {
            self.away.set(0.0);
            self.waiting = None;
            self.drag = None;
            self.landing = None;
            self.stale.clear();
            self.spot = None;
            self.press = None;
            self.turn = None;
            self.slide.hold(false);
            self.rise.hold(false);
            self.hovered = None;
            // However it was closed, the desktop is where the camera stood. It changes behind the
            // overview, and stands still when it is seen again.
            if self.current != self.stands {
                self.tell(&Room::read(shell, screen), self.current);
            }
            // A flight does not take the keys, so nothing goes back.
            if self.focus.is_none() && self.current >= 1 && !self.flown {
                self.chosen = Some(Chosen { id: self.current, at: Instant::now(), reached: false });
            }
        }
        self.open = open;
        self.shown = shown;
        let room = Room::read(shell, screen);
        if self.shown {
            self.heed(&room);
            self.current = self.current.clamp(room.first, room.count);
            if let Some(until) = self.waiting {
                let shots = shell.shots.borrow();
                let ready = room.windows(shell, room.active).iter().all(|w| shots.get(&w.address).is_some());
                if ready || Instant::now() >= until {
                    self.waiting = None;
                }
            }
            if self.waiting.is_none() {
                let height = self.flight.as_ref().map(|f| self.height(f));
                self.away.set(pulled.or(height).unwrap_or(1.0));
            }
            // Taking pictures would hold up what moves.
            if self.calm() && self.drag.is_none() && self.landing.is_none() && self.stale.is_empty() && !self.wins.values().any(Win::moving) && self.looked.elapsed() >= Self::interval(shell) {
                self.look(shell, &room, false);
            }
        }
        if self.hold_at().is_some_and(|at| at <= Instant::now()) {
            self.take();
        }
        let wanted = self.leaning();
        let mut leans = false;
        for (now, to) in self.lean.iter_mut().zip(wanted) {
            *now += (to - *now) * (1.0 - (-crate::ui::motion::frame(dt) / LEANS).exp());
            leans |= (to - *now).abs() > 0.02;
        }
        // The camera moves, and the window stays in the hand.
        if leans
            && self.drag.is_some()
            && let Some(p) = self.pointer
        {
            self.carry(p);
        }
        self.closed(shell, &room);
        self.aim(&room);
        self.land(shell, &room);
        self.point(shell, &room);
        if let Some(i) = self.stale.iter().position(|(at, ..)| *at <= Instant::now()) {
            let (_, address, looks) = self.stale.remove(i);
            // The first look is for all of them, for what they show may be older than their size.
            let old = shell.hypr.clients.iter().find(|c| c.address == address).is_some_and(|c| Self::outgrown(shell, c));
            if looks == LOOKS || old {
                shell.shots.borrow_mut().want(&address);
                if looks > 1 {
                    self.stale.push((Instant::now() + REDRAWS, address, looks - 1));
                }
            }
        }
        let mut busy = leans | self.away.step(dt) | self.hint.step(dt) | self.landing.is_some();
        if let Some(stroke) = self.fingers.rest() {
            self.stroke(&room, stroke);
        }
        self.fly(&room, dt);
        let stood = self.stands;
        if self.shown {
            self.follow(&room);
        }
        // Fingers that go to another desk leave the field that they typed into.
        if self.flown && self.stands != stood && shell.tablet() {
            shell.services.hub.leave_field();
        }
        if !self.slide.held {
            self.slide.set(self.column as f32);
        }
        if !self.rise.held {
            self.rise.set(self.level() as f32);
        }
        self.over.set(self.column as f32);
        busy |= self.slide.step(dt) | self.rise.step(dt) | self.over.step(dt);
        // The windows follow their places.
        for id in room.first..=room.count {
            let target = self.hovered == Some(id) && id != self.current;
            let held = self.held.entry(id).or_insert_with(|| Spring::new(0.0, 300.0, 16.0).precision(0.01));
            held.set(if target { 1.0 } else { 0.0 });
            busy |= held.step(dt);
            let windows = room.windows(shell, id);
            let step = (330.0 / windows.len().max(1) as f32).min(130.0);
            for (i, window) in windows.into_iter().enumerate() {
                let home = self.given(shell, &room, window);
                let carried = self.drag.as_ref().is_some_and(|d| d.address == window.address);
                let landing = self.landing.as_ref().is_some_and(|l| l.drag.address == window.address);
                let lit = id == self.current && (self.over_window.as_deref() == Some(&window.address) || carried);
                let win = self.wins.entry(window.address.clone()).or_insert_with(Win::new);
                if !win.known {
                    win.known = true;
                    win.across.jump(home[0]);
                    win.down.jump(home[1]);
                    win.wide.jump(home[2]);
                    win.tall.jump(home[3]);
                    win.lift.jump(90.0 + i as f32 * step);
                }
                win.wide.set(home[2]);
                win.tall.set(home[3]);
                win.lift.set(90.0 + i as f32 * step);
                if !carried && !landing {
                    win.across.hold(false);
                    win.down.hold(false);
                    win.across.set(home[0]);
                    win.down.set(home[1]);
                }
                win.raised.set(if carried { 1.0 } else if lit { 0.35 } else { 0.0 });
                win.grab.set(if carried { 1.0 } else { 0.0 });
                busy |= win.step(dt);
            }
        }
        self.insist(&room);
        if !self.seen() && self.focus.is_some() {
            self.arrive();
        }
        busy || self.waiting.is_some() || self.landed()
    }

    /// The workspace under a point.
    fn workspace_at(&self, p: [f32; 2]) -> Option<i64> {
        if let Some((id, _)) = self.marks.iter().find(|(_, r)| inside(*r, p)) {
            return Some(*id);
        }
        let mut order: Vec<&(i64, M, f32)> = self.plates.iter().collect();
        order.sort_by(|a, b| a.2.total_cmp(&b.2));
        order
            .into_iter()
            .find(|(_, m, _)| {
                let inside = under(m, p, 0.0);
                inside[0].abs() < self.size[0] / 2.0 && inside[1].abs() < self.size[1] / 2.0
            })
            .map(|(id, _, _)| *id)
    }

    fn window_at(&self, p: [f32; 2]) -> Option<&Drawn> {
        self.drawn.iter().rev().find(|d| {
            let local = under(&d.place, p, 0.0);
            local[0] >= 0.0 && local[1] >= 0.0 && local[0] <= d.size[0] && local[1] <= d.size[1]
        })
    }

    fn hit(&self, p: [f32; 2]) -> Hit {
        if let Some((id, _)) = self.marks.iter().find(|(_, r)| inside(*r, p)) {
            return Hit::Mark(*id);
        }
        if let Some(d) = self.window_at(p) {
            if d.cross.is_some_and(|r| inside(r, p)) {
                return Hit::Cross(d.station, d.address.clone());
            }
            return Hit::Window(d.station, d.address.clone());
        }
        match self.workspace_at(p) {
            Some(id) => Hit::Plate(id),
            None => Hit::Room,
        }
    }

    /// When the window under the button comes into the hand.
    fn hold_at(&self) -> Option<Instant> {
        let press = self.press.as_ref()?;
        (matches!(press.hit, Hit::Window(..)) && self.drag.is_none() && self.turn.is_none()).then(|| press.since + HOLD)
    }

    /// The window under the button comes into the hand.
    fn take(&mut self) {
        // The last one is still on its way down.
        if self.landing.is_some() {
            return;
        }
        let Some(Press { hit: Hit::Window(station, address), at, .. }) = self.press.clone() else {
            return;
        };
        let Some(d) = self.drawn.iter().find(|d| d.address == address) else {
            self.press = None;
            return;
        };
        let p = self.pointer.unwrap_or(at);
        let grip = under(&d.place, p, 0.0);
        self.drag = Some(Drag { address, from: station, grip, lift: d.lift, still: Some(p) });
        // The edge does not call the next workspace at once.
        self.looked = Instant::now();
        self.carry(p);
    }

    /// The window in the hand goes with it.
    fn carry(&mut self, p: [f32; 2]) {
        let front = self.camera().stand(0.0, 0.0);
        let Some(drag) = &self.drag else { return };
        let plane = under(&front, p, -drag.lift);
        if let Some(win) = self.wins.get_mut(&drag.address) {
            win.across.hold(true);
            win.down.hold(true);
            win.across.set(plane[0] - drag.grip[0]);
            win.down.set(plane[1] - drag.grip[1]);
        }
    }

    /// When a window at the edge calls the next workspace.
    fn edge_at(&self) -> Option<Instant> {
        let [x, _] = self.pointer?;
        let edge = x < self.size[0] * 0.1 || x > self.size[0] * 0.9;
        (edge && self.drag.as_ref().is_some_and(|d| d.still.is_none())).then(|| self.looked + EDGE)
    }

    /// What is under a window in the hand. The camera may move below a hand that stands still.
    fn aim(&mut self, room: &Room) {
        let Some(p) = self.pointer.filter(|_| self.drag.as_ref().is_some_and(|d| d.still.is_none())) else {
            return;
        };
        self.hovered = self.workspace_at(p);
        self.spot = self.spot_at(p);
        if self.edge_at().is_some_and(|at| at <= Instant::now()) {
            self.step(room, if p[0] < self.size[0] / 2.0 { -1 } else { 1 });
            self.looked = Instant::now();
        }
    }

    /// The place among the tiles that a point of the screen means for the window in the hand.
    fn spot_at(&self, p: [f32; 2]) -> Option<Spot> {
        let drag = self.drag.as_ref()?;
        let carried = self.drawn.iter().find(|d| d.address == drag.address)?;
        if !carried.tiled || self.marks.iter().any(|(_, r)| inside(*r, p)) {
            return None;
        }
        self.drawn.iter().rev().filter(|d| d.tiled && d.address != drag.address && Some(d.station) == self.hovered).find_map(|d| {
            let [x, y] = under(&d.stand, p, -d.up);
            let at = [(x - d.home[0]) / d.home[2], (y - d.home[1]) / d.home[3]];
            let within = at.iter().all(|v| (0.0..=1.0).contains(v));
            within.then(|| Spot { address: d.address.clone(), station: d.station, way: side(at) })
        })
    }

    /// Where a window belongs, from the middle of its workspace, and its size.
    fn home(&self, room: &Room, window: &Client) -> [f32; 4] {
        [
            window.at[0] as f32 - room.monitor[0] - self.size[0] / 2.0,
            window.at[1] as f32 - room.monitor[1] - self.size[1] / 2.0,
            window.size[0] as f32,
            window.size[1] as f32,
        ]
    }

    /// The same, but the window under the hand makes room already, or goes where it would go.
    fn given(&self, shell: &Shell, room: &Room, window: &Client) -> [f32; 4] {
        let home = self.home(room, window);
        let Some(spot) = self.spot.as_ref().filter(|s| s.address == window.address) else { return home };
        if spot.way.is_some() {
            return spot.parts(home).1;
        }
        self.held()
            .filter(|d| d.from == spot.station)
            .and_then(|d| shell.hypr.clients.iter().find(|c| c.address == d.address))
            .map_or(home, |c| self.home(room, c))
    }

    /// The window that is in the hand, or was until now.
    fn held(&self) -> Option<&Drag> {
        self.drag.as_ref().or(self.landing.as_ref().map(|l| &l.drag))
    }

    /// The light goes over the place under the hand.
    fn point(&mut self, shell: &Shell, room: &Room) {
        let to = self.spot.as_ref().and_then(|spot| {
            let window = shell.hypr.clients.iter().find(|c| c.address == spot.address)?;
            let drawn = self.drawn.iter().find(|d| d.address == spot.address)?;
            Some((spot.station, spot.parts(self.home(room, window)).0, drawn.up))
        });
        self.hint.go(to);
    }

    /// Once it is known where the window belongs that was let go, it goes there from where it is seen.
    fn land(&mut self, shell: &Shell, room: &Room) {
        let Some(landing) = &self.landing else { return };
        let window = shell.hypr.clients.iter().find(|c| c.address == landing.drag.address);
        let now = window.map(|c| (c.workspace_name.clone(), c.at, c.size));
        if now == landing.was && landing.at.elapsed() < LANDS {
            return;
        }
        let Some(Landing { drag, .. }) = self.landing.take() else { return };
        self.spot = None;
        let station = (room.first..=room.count).find(|id| room.windows(shell, *id).iter().any(|c| c.address == drag.address));
        if let Some(id) = station {
            self.put(&drag, id);
        }
        // Those that have another shape now draw themselves anew.
        let begin = Instant::now() + REDRAWS;
        let changed = room.windows(shell, self.current).into_iter().filter(|c| c.address == drag.address || Self::outgrown(shell, c));
        self.stale = changed.enumerate().map(|(i, c)| (begin + APIECE * i as u32, c.address.clone(), LOOKS)).collect();
    }

    /// Its picture is of another shape than the window is now.
    fn outgrown(shell: &Shell, window: &Client) -> bool {
        let Some(shot) = shell.shots.borrow().get(&window.address) else { return true };
        let [_, _, w, h] = filled(shot.size, window.size.map(|v| v.max(1) as f32));
        w.min(h) < 0.99
    }

    /// From the hand onto a workspace, without a jump: the middle of the window stays where it is seen.
    fn put(&mut self, drag: &Drag, id: i64) {
        let camera = self.camera();
        let offset = self.offset_of(id);
        let near = (1.0 - offset[0].hypot(offset[1])).max(0.0);
        let (part, flat) = (self.part(), self.flat);
        let Some(win) = self.wins.get_mut(&drag.address) else { return };
        let middle = win.size().map(|v| v / 2.0);
        let (up, shrink) = win.poise(part, 1.0, flat);
        let at = [win.across.value, win.down.value];
        let there = [0, 1].map(|i| at[i] + drag.grip[i] * (1.0 - shrink) + middle[i] * shrink);
        let to = seen(&camera.stand(0.0, 0.0), there[0], there[1], -up)
            .map(|p| under(&camera.stand(offset[0], offset[1]), p, -win.poise(part, near, flat).0))
            .filter(|p| p.iter().all(|v| v.is_finite() && v.abs() < 1e6))
            .unwrap_or(there);
        for (spring, value) in [&mut win.across, &mut win.down].into_iter().zip([to[0] - middle[0], to[1] - middle[1]]) {
            let speed = spring.velocity;
            spring.hold(false);
            spring.value = value;
            spring.velocity = speed;
        }
    }

    /// Pixels of the screen for one of a window before the camera.
    fn scale(&self) -> f32 {
        let front = self.camera().stand(0.0, 0.0);
        match (seen(&front, 0.0, 0.0, 0.0), seen(&front, 0.0, 100.0, 0.0)) {
            (Some(a), Some(b)) => ((b[1] - a[1]) / 100.0).max(0.05),
            _ => 1.0,
        }
    }

    /// The window goes out over the upper edge, and is told to close.
    fn close(&mut self, address: &str) {
        let scale = self.scale();
        if self.closing.iter().any(|c| c.address == address) {
            return;
        }
        if let Some(win) = self.wins.get_mut(address) {
            win.thrown.set(self.size[1] * 1.1 / scale);
        }
        self.closing.push(Closing { address: address.to_owned(), from: self.current, at: Instant::now() });
        hyprland::run(Do::Close(format!("address:{address}")));
    }

    /// Looks after the windows that were told to close. One that is still there asks something, and
    /// comes back.
    fn closed(&mut self, shell: &Shell, room: &Room) {
        for one in std::mem::take(&mut self.closing) {
            if !shell.hypr.clients.iter().any(|c| c.address == one.address) {
                if self.shown && one.from == self.current {
                    self.onward(shell, room, one.from);
                }
            } else if one.at.elapsed() < STAYS {
                self.closing.push(one);
            } else if let Some(win) = self.wins.get_mut(&one.address) {
                win.thrown.set(0.0);
            }
        }
    }

    pub fn input(&mut self, shell: &Shell, screen: &str, input: Input) -> bool {
        if !self.open {
            return false;
        }
        let room = Room::read(shell, screen);
        match input {
            Input::Move(p) => {
                self.pointer = Some(p);
                self.at = p;
                self.over_window = self.window_at(p).filter(|d| d.station == self.current).map(|d| d.address.clone());
                if let Some(press) = &mut self.press
                    && (p[0] - press.rest[0]).hypot(p[1] - press.rest[1]) > CREEP
                {
                    press.rest = p;
                    press.since = Instant::now();
                }
                // The hand turns the room, unless it has taken a window.
                if self.drag.is_none()
                    && let Some(Press { at: from, hit, .. }) = &mut self.press
                    && !matches!(hit, Hit::Mark(_))
                {
                    let (dx, dy) = (p[0] - from[0], p[1] - from[1]);
                    if self.turn.is_none() && dx.abs().max(dy.abs()) > SLIP {
                        // From here on it goes along, without a jump over what it took to know.
                        *from = p;
                        self.begin_turn([true; 2]);
                    } else if self.turn.is_some() {
                        self.move_turn(&room, [dx, dy], [self.reach(false), self.reach(true)]);
                    }
                }
                self.carry(p);
                if let Some(drag) = &mut self.drag {
                    if drag.still.is_some_and(|from| (p[0] - from[0]).hypot(p[1] - from[1]) <= SLIP) {
                        return true;
                    }
                    drag.still = None;
                }
                self.aim(&room);
            }
            Input::Leave => {
                self.pointer = None;
                self.over_window = None;
            }
            Input::Press(LEFT) => {
                let p = self.pointer.unwrap_or(self.at);
                self.press = Some(Press { at: p, hit: self.hit(p), rest: p, since: Instant::now() });
            }
            Input::Release(LEFT) => {
                let press = self.press.take();
                if self.turn.is_some() {
                    self.end_turn(&room);
                    return true;
                }
                let drag = self.drag.take();
                // One that was held and not moved is a click.
                let held = drag.as_ref().is_some_and(|d| d.still.is_some());
                if let Some(drag) = drag
                    && !held
                {
                    self.drop(shell, &room, drag);
                    return true;
                }
                let p = self.pointer.unwrap_or(self.at);
                let Some(Press { hit, .. }) = press else {
                    return true;
                };
                if !held && hit != self.hit(p) {
                    return true;
                }
                match hit {
                    Hit::Mark(id) => {
                        if self.current == id {
                            self.enter(shell, id, None);
                        } else {
                            self.set_current(id);
                        }
                    }
                    Hit::Cross(_, address) => self.close(&address),
                    Hit::Window(id, address) if id == self.current => self.enter(shell, id, Some(address)),
                    Hit::Window(id, _) | Hit::Plate(id) => self.enter(shell, id, None),
                    Hit::Room => shell.panels.borrow_mut().close(),
                }
            }
            Input::Fingers(delta) => {
                if self.drag.is_none()
                    && let Some(stroke) = self.fingers.feed(delta)
                {
                    self.stroke(&room, stroke);
                }
            }
            Input::Scroll { dy, fingers: false } => {
                self.turned += dy;
                if self.turned.abs() >= 1.0 {
                    self.step(&room, if self.turned > 0.0 { 1 } else { -1 });
                    self.turned = 0.0;
                }
            }
            _ => return false,
        }
        true
    }

    /// The wallpaper as clear windows show it on the desktop, blurred: so small that drawn
    /// large it is soft. With the part of it that is on the screen.
    fn mist(&self, shell: &Shell, [w, h]: [f32; 2]) -> Option<(TextureId, [f32; 4])> {
        if !shell.config.wallpaper.enabled {
            return None;
        }
        let path = shell.state.wallpaper.as_ref()?;
        let px = (w.max(h) / 14.0).round() as u32;
        let texture = shell.icons.borrow_mut().get(path, px)?;
        let [pw, ph] = shell.theme.scheme.picture.as_ref().map_or([w, h], |p| [p.size[0] as f32, p.size[1] as f32]);
        if pw < 1.0 || ph < 1.0 {
            return Some((texture, [0.0, 0.0, 1.0, 1.0]));
        }
        let scale = (w / pw).max(h / ph);
        let (x, y) = (w / (pw * scale), h / (ph * scale));
        Some((texture, [(1.0 - x) / 2.0, (1.0 - y) / 2.0, x, y]))
    }

    /// The window is put down: among the tiles, on another workspace, or back home. One that floats
    /// stays where it was let go.
    fn drop(&mut self, shell: &Shell, room: &Room, drag: Drag) {
        let target = self.hovered.take();
        let window = format!("address:{}", drag.address);
        let was = shell.hypr.clients.iter().find(|c| c.address == drag.address).map(|c| (c.workspace_name.clone(), c.at, c.size));
        self.landing = Some(Landing { drag: drag.clone(), at: Instant::now(), was });
        // The place stays free until the window is there.
        self.spot = self.spot.take().filter(|s| s.way.is_some() || s.station == drag.from);
        if let Some(spot) = self.spot.clone() {
            let other = format!("address:{}", spot.address);
            // The overview shows how they go, so they do not slide on the desktop behind it.
            let mut windows: Vec<&Client> = room.windows(shell, spot.station);
            windows.extend(shell.hypr.clients.iter().filter(|c| c.address == drag.address && spot.station != drag.from));
            let glide = |on: bool| windows.iter().map(move |c| Do::Glide(format!("address:{}", c.address), on));
            let mut all: Vec<Do> = glide(false).collect();
            // One that covers the others would stay over them.
            all.extend(windows.iter().filter(|c| c.fullscreen).map(|c| Do::Full { window: format!("address:{}", c.address), covers: c.covers }));
            match spot.way {
                Some(way) => all.extend(hyprland::beside(&window, &other, way, room.name_of(spot.station))),
                None => all.extend([Do::Focus(window.clone()), Do::Swap { window, with: other }]),
            }
            all.extend(glide(true));
            hyprland::all(all);
            return;
        }
        if target == Some(drag.from)
            && let Some(client) = shell.hypr.clients.iter().find(|c| c.address == drag.address && c.floating)
            && let Some(win) = self.wins.get(&drag.address)
        {
            let to = [win.across.target, win.down.target];
            let by = [0, 1].map(|i| {
                let last = (self.size[i] - client.size[i] as f32).max(0.0);
                let place = (to[i] + self.size[i] / 2.0).clamp(0.0, last);
                (place + room.monitor[i]) as i32 - client.at[i]
            });
            hyprland::all(vec![Do::Shift { window, by }]);
            return;
        }
        if let Some(id) = target
            && id != drag.from
        {
            hyprland::all(vec![Do::Move { window, workspace: room.name_of(id) }]);
            return;
        }
        // Nothing changes: it goes home.
        if let Some(landing) = &mut self.landing {
            landing.was = None;
        }
    }

    /// The last window of a workspace was closed: the nearest program comes instead, and
    /// without any the overview closes.
    fn onward(&mut self, shell: &Shell, room: &Room, from: i64) {
        let left = |id: i64| !shell.hypr.windows_of(id).is_empty();
        if from < 1 || left(from) {
            return;
        }
        match (1..=room.count).filter(|id| left(*id)).min_by_key(|id| (id - from).abs()) {
            Some(id) => self.set_current(id),
            None => shell.panels.borrow_mut().close(),
        }
    }

    pub fn key(&mut self, shell: &Shell, screen: &str, key: &Key) -> bool {
        if !self.open {
            return false;
        }
        let room = Room::read(shell, screen);
        match key.sym {
            Keysym::Escape => shell.panels.borrow_mut().close(),
            Keysym::Left => self.step(&room, -1),
            Keysym::Right => self.step(&room, 1),
            Keysym::Up => self.climb(&room, -1),
            Keysym::Down => self.climb(&room, 1),
            Keysym::Tab => {
                let next = if self.current < room.count { self.current + 1 } else { room.first };
                self.set_current(next);
            }
            Keysym::ISO_Left_Tab => {
                let next = if self.current > room.first { self.current - 1 } else { room.count };
                self.set_current(next);
            }
            Keysym::Return | Keysym::KP_Enter => self.enter(shell, self.current, None),
            sym if (Keysym::_1.raw()..=Keysym::_9.raw()).contains(&sym.raw()) => {
                self.enter(shell, (sym.raw() - Keysym::_0.raw()) as i64, None);
            }
            _ => return false,
        }
        true
    }

    /// Close to the desktop it melts into it: the real wallpaper is behind glass, and the real
    /// windows are clear.
    pub fn draw(&mut self, shell: &Shell, screen: &str, paint: &mut Paint, passes: &mut Vec<Pass>, wallpaper: Option<TextureId>) {
        let t = (self.part() / MELTS).clamp(0.0, 1.0);
        if t >= 1.0 || self.waiting.is_some() {
            self.melting.free(paint.renderer);
            self.draw_room(shell, screen, paint, wallpaper);
            return;
        }
        let size = self.size;
        let scale = paint.scale;
        let picture = self.melting.ensure(paint.renderer, (size[0] * scale).ceil() as u32, (size[1] * scale).ceil() as u32);
        let mut scene = Scene::default();
        let mut inner = Paint { scene: &mut scene, text: paint.text, renderer: paint.renderer, scale, clip: None, origin: [0.0, 0.0] };
        self.draw_room(shell, screen, &mut inner, wallpaper);
        passes.push(Pass { output: Output::Texture(picture), size, origin: [0.0, 0.0], clear: Some([0.0; 4]), scene });
        paint.image(picture, [0.0, 0.0, size[0], size[1]], 0.0, t * t * (3.0 - 2.0 * t));
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        self.melting.free(renderer);
    }

    fn draw_room(&mut self, shell: &Shell, screen: &str, paint: &mut Paint, wallpaper: Option<TextureId>) {
        let theme = &shell.theme;
        let [w, h] = self.size;
        let part = self.part();
        let camera = self.camera();
        self.plates.clear();
        self.drawn.clear();
        self.marks.clear();
        if self.waiting.is_some() {
            return;
        }
        // The room around the workspaces; the real windows behind must not be seen.
        let turn = self.lean;
        let mut u = Uniforms::new(1.0);
        u.vec2([w, h])
            .vec2([w / 2.0, h / 2.0 - h * 0.025 * part])
            .vec2([(turn[0] * part).to_radians(), (turn[1] * part).to_radians()])
            .float(camera.focal)
            .float((part * 10.0).min(1.0))
            .vec4(theme.surface)
            .vec4(theme.low)
            .vec4(theme.text_dim);
        paint.effect("space", shaders::SPACE_FRAG, [0.0, 0.0, w, h], &mut u, [None; 4]);
        let room = Room::read(shell, screen);
        let shots = shell.shots.borrow();
        // From the far ones to the near.
        let mut order: Vec<(i64, f32)> = (room.first..=room.count)
            .map(|id| {
                let o = self.offset_of(id);
                (id, o[0].hypot(o[1]))
            })
            .collect();
        order.sort_by(|a, b| b.1.total_cmp(&a.1));
        let aloft = self.held().cloned();
        let carried = aloft.as_ref().map(|d| d.address.clone());
        let mut in_hand = None;
        for (id, far) in order {
            let offset = self.offset_of(id);
            let near = (1.0 - far).max(0.0);
            self.lit.insert(id, near);
            let carrying_here = aloft.as_ref().is_some_and(|d| d.from == id);
            if far >= 2.6 && !carrying_here {
                continue;
            }
            let stand = camera.stand(offset[0], offset[1]);
            self.plates.push((id, stand, far));
            let current = id == self.current;
            let target = self.hovered == Some(id);
            let fade = if current && part < 1.0 { 1.0 } else { (part * if self.flown { 6.0 } else { 1.5 }).min(1.0) * (2.6 - far).clamp(0.0, 1.0) };
            let held = self.held.get(&id).map_or(0.0, |s| s.value);
            let plate = mul(&stand, &shift(-w / 2.0, -h / 2.0, -120.0 * held));
            let tone = if target { theme.accent } else if near > 0.5 { theme.text } else { theme.text_dim };
            card(
                paint,
                &plate,
                [w, h],
                wallpaper,
                34.0 * part.min(1.0),
                if target { 6.0 } else { 3.0 },
                part.min(1.0) * if target { 0.35 } else { 0.62 + 0.14 * (1.0 - near) },
                theme.surface,
                alpha(tone, (part * 2.0).min(1.0)),
                fade,
                [w, h],
                None,
                WHOLE,
            );
            // The name stands over the upper edge.
            let title = room.title_of(id);
            let font = Font::mono(64.0);
            let tw = (paint.measure(&title, font)[0] + 60.0).max(190.0);
            let th = 92.0;
            let up = 150.0 * part.min(1.0);
            let tag = mul(&stand, &shift(-tw / 2.0, -h / 2.0 - 34.0 - th, -up));
            let tag_fade = (part * 2.0 - 1.0).max(0.0) * fade;
            if tag_fade > 0.01 {
                card(paint, &tag, [tw, th], None, 18.0, 3.0, 0.0, theme.surface, tone, tag_fade, [w, h], None, WHOLE);
                if let (Some(a), Some(b)) = (seen(&tag, 0.0, 0.0, 0.0), seen(&tag, tw, th, 0.0)) {
                    let scale = ((b[0] - a[0]) / tw).max(0.05);
                    let rect = [a[0], a[1], b[0] - a[0], b[1] - a[1]];
                    let color = if id == room.active { theme.accent } else { theme.text };
                    paint.centered(&title, Font::mono(64.0 * scale), rect, alpha(color, tag_fade));
                }
            }
            // The windows, each at its own height; the last used one is the highest.
            let windows = room.windows(shell, id);
            let mist = self.mist(shell, [w, h]);
            for window in windows.iter() {
                let Some(win) = self.wins.get(&window.address) else {
                    continue;
                };
                let size = win.size();
                if size[0] < 1.0 || size[1] < 1.0 {
                    continue;
                }
                let belongs = self.home(&room, window);
                // The threads and the ground under it go along while it takes another place.
                let home = if carried.as_deref() == Some(&window.address) { [belongs[0], belongs[1]] } else { [win.across.value, win.down.value] };
                let in_air = carried.as_deref() == Some(&window.address);
                let lit = current && (self.over_window.as_deref() == Some(&window.address) || in_air);
                let (up, shrink) = win.poise(part, if in_air { 1.0 } else { near }, self.flat);
                let lift = up - win.raised.value * if self.flat { 70.0 } else { 170.0 } * part.min(1.0);
                let pivot = match &aloft {
                    Some(d) if in_air => d.grip,
                    _ => [size[0] / 2.0, size[1] / 2.0],
                };
                // In the hand it belongs to the place in front of the camera.
                let base = if in_air { camera.stand(0.0, 0.0) } else { stand };
                let place = mul(
                    &mul(&base, &shift(win.across.value + pivot[0] * (1.0 - shrink), win.down.value - win.thrown.value + pivot[1] * (1.0 - shrink), -up)),
                    &scaled(shrink),
                );
                // Its place on the workspace, and the threads that hold it there.
                let strength = if self.flat && !in_air { 0.0 } else { part * near } * if in_air { 0.35 } else { 1.0 } * fade;
                if strength > 0.02 {
                    let home_m = mul(&stand, &shift(home[0], home[1], 0.0));
                    let line = if lit { theme.accent } else { theme.text_dim };
                    card(paint, &home_m, size, None, 0.0, 2.0, 0.0, alpha(theme.surface, 0.5), line, strength, [w, h], None, WHOLE);
                    for k in 0..4 {
                        let side = (k % 2) as f32;
                        let edge = if k > 1 { 1.0 } else { 0.0 };
                        if let (Some(low), Some(upper)) = (
                            seen(&stand, home[0] + side * size[0], home[1] + edge * size[1], 0.0),
                            seen(&place, side * size[0], edge * size[1], 0.0),
                        ) {
                            thread(paint, low, upper, 1.5, alpha(line, 0.8 * strength));
                        }
                    }
                }
                let desk = 1.0 - (part * 2.0).min(1.0);
                // It fades on its way out.
                let thrown = win.thrown.value * self.scale() / h;
                let leaves = self.closing.iter().any(|c| c.address == window.address);
                let room_tone = if leaves {
                    theme.error
                } else if lit {
                    theme.accent
                } else if near > 0.5 {
                    theme.text
                } else {
                    theme.text_dim
                };
                let home_tone = if shell.hypr.active_window == window.address { theme.text } else { mix(theme.text_dim, theme.text, 0.25) };
                let tone = mix(alpha(room_tone, (part * 2.0).min(1.0)), home_tone, desk);
                // What is under the hand is seen through it while that chooses a place.
                let opacity = if in_air { 1.0 - 0.4 * self.hint.shown.value.clamp(0.0, 1.0) } else { (1.0 - 0.35 * part.min(1.0) * (1.0 - near)) * fade } * (1.0 - thrown.clamp(0.0, 1.0)).powi(2);
                let shot = shots.get(&window.address);
                let corner = 16.0 + (shell.rounding() - 16.0) * desk;
                let veil = part.min(1.0) * if self.flat { 0.05 + 0.3 * (1.0 - near) } else if lit { 0.28 } else { 0.36 + 0.2 * (1.0 - near) };
                let edge = if lit { 4.0 } else { 3.0 } * (1.0 - desk) + 2.0 * desk;
                let cross = (current && !leaves && self.drag.is_none() && part > 0.6 && size[0].min(size[1]) * self.scale() > CROSS + 24.0)
                    .then(|| seen(&place, size[0], 0.0, 0.0))
                    .flatten()
                    .map(|corner| [corner[0] - CROSS - 8.0, corner[1] + 8.0, CROSS, CROSS]);
                let drawn = WindowCard {
                    place,
                    size,
                    texture: shot.map(|s| s.texture),
                    shows: shot.map_or(WHOLE, |s| filled(s.size, size)),
                    corner,
                    edge,
                    veil,
                    tone,
                    opacity,
                    class: window.class.clone(),
                    title: window.title.clone(),
                    label: (lit || self.flat && near > 0.6) && self.drag.is_none() && part > 0.6 && size[0] > 160.0,
                    cross,
                    // At the desktop a clear window shows the wallpaper behind it, and on the way
                    // the background comes under it.
                    under: mist.map(|(texture, c)| {
                        let below = [c[0] + c[2] * (home[0] / w + 0.5), c[1] + c[3] * (home[1] / h + 0.5), c[2] * size[0] / w, c[3] * size[1] / h];
                        (texture, below, (part * 1.6).min(1.0))
                    }),
                };
                if in_air {
                    in_hand = Some(drawn);
                } else {
                    drawn.draw(shell, paint, [w, h]);
                }
                if !leaves {
                    self.drawn.push(Drawn { station: id, address: window.address.clone(), place, size, lift, cross, tiled: !window.floating, stand, up, home: belongs });
                }
            }
            let shown = self.hint.shown.value.clamp(0.0, 1.0);
            if shown > 0.01 && self.hint.station == id {
                let [x, y, pw, ph] = self.hint.rect.map(|s| s.value);
                let shrink = 1.0 - 0.07 * part.min(1.0);
                let place = mul(&mul(&stand, &shift(x + pw * (1.0 - shrink) / 2.0, y + ph * (1.0 - shrink) / 2.0, -self.hint.up)), &scaled(shrink));
                card(paint, &place, [pw, ph], None, 16.0, 5.0, 0.0, alpha(theme.accent, 0.35), theme.accent, shown, [w, h], None, WHOLE);
            }
        }
        if let Some(card) = in_hand {
            card.draw(shell, paint, [w, h]);
        }
        drop(shots);
        // All of them in a row. They take windows too.
        let font = Font::mono(LETTERS);
        let widths: Vec<f32> = (room.first..=room.count).map(|id| (paint.measure(&room.title_of(id), font)[0] + 24.0).max(58.0)).collect();
        let total = widths.iter().sum::<f32>() + 6.0 * (widths.len().saturating_sub(1)) as f32;
        let mut x = ((w - total) / 2.0).round();
        let y = h - (44.0 + if shell.tablet() { 16.0 } else { 26.0 }) * part.min(1.0);
        let fade = (part * 1.5).min(1.0);
        for (i, id) in (room.first..=room.count).enumerate() {
            let rect = [x, y, widths[i], 44.0];
            x += widths[i] + 6.0;
            self.marks.push((id, rect));
            let over = self.pointer.is_some_and(|p| inside(rect, p));
            let lit = self.lit.get(&id).copied().unwrap_or(0.0);
            let target = self.hovered == Some(id);
            let line = if target { theme.accent } else if over { theme.text } else { theme.edge() };
            paint.outline(rect, alpha(theme.surface, fade), alpha(line, fade), if target { 2.0 } else { 1.0 }, RADIUS);
            if lit > 0.01 {
                crate::ui::marks::charge_with(paint, theme, alpha(theme.pick_color(), lit * fade), shell.look.drift, rect, RADIUS);
            }
            let color = if id == room.active {
                theme.accent
            } else if lit > 0.5 || over {
                theme.text
            } else {
                theme.dull()
            };
            paint.centered(&room.title_of(id), font, [rect[0], rect[1] + 4.0, rect[2], 22.0], alpha(color, fade));
            // As many dots as there are windows.
            let filled = room.windows(shell, id).len().min(6);
            let dots = filled as f32 * 4.0 + filled.saturating_sub(1) as f32 * 3.0;
            let mut dx = rect[0] + (rect[2] - dots) / 2.0;
            for _ in 0..filled {
                paint.rect([dx, rect[1] + 32.0, 4.0, 4.0], alpha(theme.text, fade), 0.0);
                dx += 7.0;
            }
        }
    }
}

/// A window as it is drawn.
struct WindowCard {
    place: M,
    size: [f32; 2],
    texture: Option<TextureId>,
    /// The part of the picture that is seen.
    shows: [f32; 4],
    corner: f32,
    edge: f32,
    veil: f32,
    tone: Color,
    opacity: f32,
    class: String,
    title: String,
    label: bool,
    cross: Option<[f32; 4]>,
    under: Option<(TextureId, [f32; 4], f32)>,
}

impl WindowCard {
    fn draw(&self, shell: &Shell, paint: &mut Paint, screen: [f32; 2]) {
        let theme = &shell.theme;
        card(paint, &self.place, self.size, self.texture, self.corner, self.edge, self.veil, theme.surface, self.tone, self.opacity, screen, self.under, self.shows);
        let [sw, sh] = self.size;
        if self.texture.is_none()
            && let Some(middle) = seen(&self.place, sw / 2.0, sh / 2.0, 0.0)
            && let Some(icon) = shell.icons.borrow_mut().get_or_any(&self.class.to_lowercase(), 64)
        {
            paint.image(icon, [middle[0] - 32.0, middle[1] - 32.0, 64.0, 64.0], 0.0, self.opacity);
        }
        if let Some(rect) = self.cross {
            paint.outline(rect, alpha(theme.surface, 0.85 * self.opacity), alpha(self.tone, self.opacity), 2.0, RADIUS);
            paint.centered("close", Font::icons(26.0), [rect[0], rect[1] + (CROSS - 30.0) / 2.0, rect[2], 30.0], alpha(theme.text, self.opacity));
        }
        if self.label
            && let (Some(a), Some(b)) = (seen(&self.place, 0.0, 0.0, 0.0), seen(&self.place, sw, sh, 0.0))
        {
            let scale = ((b[0] - a[0]) / sw).max(0.05);
            let font = Font::mono(26.0 * scale);
            let width = (paint.measure(&self.title, font)[0] + 36.0 * scale).min((b[0] - a[0]) - 28.0 * scale);
            let rect = [a[0] + 14.0 * scale, b[1] - (14.0 + 52.0) * scale, width, 52.0 * scale];
            paint.outline(rect, alpha(theme.surface, self.opacity), alpha(self.tone, self.opacity), 2.0, 12.0 * scale);
            paint.with_clip(rect, |paint| {
                let line = paint.measure("A", font)[1];
                paint.label(&self.title, font, rect[0] + 18.0 * scale, rect[1] + (rect[3] - line) / 2.0, alpha(theme.text, self.opacity));
            });
        }
    }
}

/// All of a picture.
const WHOLE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// A card on a plane: `m` takes its pixels to the screen.
#[allow(clippy::too_many_arguments)]
fn card(
    paint: &mut Paint,
    m: &M,
    size: [f32; 2],
    texture: Option<TextureId>,
    corner: f32,
    edge: f32,
    veil: f32,
    back: Color,
    tone: Color,
    opacity: f32,
    screen: [f32; 2],
    under: Option<(TextureId, [f32; 4], f32)>,
    shows: [f32; 4],
) {
    if opacity <= 0.005 {
        return;
    }
    let mut corners = Vec::with_capacity(4);
    for (x, y) in [(0.0, 0.0), (size[0], 0.0), (0.0, size[1]), (size[0], size[1])] {
        match seen(m, x, y, 0.0) {
            Some(p) => corners.push(p),
            None => return,
        }
    }
    let left = corners.iter().map(|p| p[0]).fold(f32::MAX, f32::min).floor() - 2.0;
    let top = corners.iter().map(|p| p[1]).fold(f32::MAX, f32::min).floor() - 2.0;
    let right = corners.iter().map(|p| p[0]).fold(f32::MIN, f32::max).ceil() + 2.0;
    let bottom = corners.iter().map(|p| p[1]).fold(f32::MIN, f32::max).ceil() + 2.0;
    let (left, top) = (left.max(0.0), top.max(0.0));
    let (right, bottom) = (right.min(screen[0]), bottom.min(screen[1]));
    if right <= left || bottom <= top {
        return;
    }
    let Some(inv) = inverse_plane(m) else {
        return;
    };
    let area = [left, top, right - left, bottom - top];
    let mut u = Uniforms::new(opacity);
    u.float(corner)
        .float(edge)
        .float(veil)
        .vec4(area)
        .vec4([inv[0][0], inv[0][1], inv[0][2], 0.0])
        .vec4([inv[1][0], inv[1][1], inv[1][2], 0.0])
        .vec4([inv[2][0], inv[2][1], inv[2][2], 0.0])
        .vec2(size)
        .float(if texture.is_some() { 1.0 } else { 0.0 })
        .vec4(shows)
        .vec4(back)
        .vec4(tone);
    let (mist, below, fill) = match under {
        Some((mist, below, fill)) => (Some(mist), below, fill),
        None => (None, [0.0, 0.0, 1.0, 1.0], 1.0),
    };
    u.vec4(below).float(fill);
    paint.effect("card3d", shaders::CARD3D_FRAG, area, &mut u, [texture, mist.or(texture), None, None]);
}

/// A thin line between two points of the screen.
fn thread(paint: &mut Paint, a: [f32; 2], b: [f32; 2], width: f32, color: Color) {
    let pad = width + 2.0;
    let area = [a[0].min(b[0]) - pad, a[1].min(b[1]) - pad, (a[0] - b[0]).abs() + 2.0 * pad, (a[1] - b[1]).abs() + 2.0 * pad];
    let mut u = Uniforms::new(1.0);
    u.float(width).vec4(area).vec2(a).vec2(b).vec4(color);
    paint.effect("line", shaders::LINE_FRAG, area, &mut u, [None; 4]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desks_of_a_tablet_go_with_the_finger() {
        let size = [1920.0, 1080.0];
        let camera = Camera::new(size, 1.0, [0.0; 2], true);
        let at = |far: f32| seen(&camera.stand(far, 0.0), 0.0, 0.0, 0.0).unwrap()[0];
        assert!((at(1.0) - at(0.0) - size[0] * APART * share(size, true)).abs() < 0.5);
        assert!((at(0.5) - at(0.25) - (at(0.25) - at(0.0))).abs() < 0.5, "evenly");
    }

    #[test]
    fn the_desks_of_a_laptop_go_with_the_hand_too() {
        let mut all = Overview::new();
        all.size = [1920.0, 1080.0];
        let camera = Camera::new(all.size, 1.0, [0.0; 2], false);
        let at = |far: f32, up: f32| seen(&camera.stand(far, up), 0.0, 0.0, 0.0).unwrap();
        let here = at(0.0, 0.0);
        assert!((at(1.0, 0.0)[0] - here[0] - all.reach(false)).abs() < 0.5);
        assert!((at(0.0, 1.0)[1] - here[1] - all.reach(true)).abs() < 0.5);
    }

    #[test]
    fn two_fingers_take_the_desks_aslant() {
        let room = Room { specials: vec!["chat".into(), "music".into()], first: -1, count: 5, active: 2, special: None, column: 2, elsewhere: Vec::new(), monitor: [0.0; 2] };
        let mut all = Overview::new();
        all.size = [1920.0, 1080.0];
        all.settle(&room);
        all.stroke(&room, Stroke { upright: false, far: -100.0, way: [-100.0, 60.0], speed: 0.0, done: false });
        assert!(all.slide.target > 2.2 && all.rise.target < -0.2, "both ways at once");
    }

    #[test]
    fn a_finger_takes_the_desks_any_way() {
        let room = Room { specials: vec!["chat".into(), "music".into()], first: -1, count: 5, active: 2, special: None, column: 2, elsewhere: Vec::new(), monitor: [0.0; 2] };
        let goes = |from: i64, far: [f32; 2]| {
            let mut all = Overview::new();
            all.size = [1920.0, 1080.0];
            all.flat = true;
            all.settle(&room);
            all.set_current(from);
            all.rise.jump(row_of(from) as f32);
            all.begin_turn([true; 2]);
            let desk = [all.reach(false), all.reach(true)];
            all.move_turn(&room, far, desk);
            assert!((all.slide.target - (2.0 - far[0] / desk[0])).abs() < 1e-3 && (all.rise.target - (row_of(from) as f32 - far[1] / desk[1])).abs() < 1e-3);
            all.slide.step(0.016);
            all.rise.step(0.016);
            // It rested before it was lifted.
            std::thread::sleep(Duration::from_millis(100));
            all.end_turn(&room);
            all.current
        };
        assert_eq!(goes(2, [-900.0, 200.0]), 3, "mostly to the side");
        assert_eq!(goes(2, [300.0, 600.0]), 0, "up and aside, to the one above");
        assert_eq!(goes(2, [-300.0, -600.0]), -1, "and to the one below");
        assert_eq!(goes(0, [-900.0, -600.0]), 3, "from above down to the next desk");
        assert_eq!(goes(0, [-900.0, 0.0]), 3, "nothing is beside the one above");
        assert_eq!(goes(2, [100.0, 100.0]), 2);
    }

    #[test]
    fn the_edges_of_a_window_are_its_sides() {
        assert_eq!(side([0.1, 0.5]), Some(Way::Left));
        assert_eq!(side([0.8, 0.6]), Some(Way::Right));
        assert_eq!(side([0.5, 0.05]), Some(Way::Up));
        assert_eq!(side([0.6, 0.9]), Some(Way::Down));
        assert_eq!(side([0.5, 0.45]), None);
    }

    #[test]
    fn a_picture_is_cut_and_not_stretched() {
        assert_eq!(filled([1000, 500], [1000.0, 500.0]), [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(filled([1000, 500], [500.0, 500.0]), [0.0, 0.0, 0.5, 1.0]);
        assert_eq!(filled([1000, 500], [1000.0, 250.0]), [0.0, 0.0, 1.0, 0.5]);
    }

    #[test]
    fn a_window_lands_from_where_it_is_seen() {
        for flat in [true, false] {
            let mut all = Overview::new();
            (all.size, all.flat) = ([1920.0, 1080.0], flat);
            all.away.jump(1.0);
            let mut win = Win::new();
            for (spring, to) in [&mut win.across, &mut win.down, &mut win.wide, &mut win.tall, &mut win.lift, &mut win.grab].into_iter().zip([-300.0, 120.0, 900.0, 500.0, 200.0, 1.0]) {
                spring.jump(to);
            }
            let middle = |all: &Overview, stand: M, pivot: [f32; 2], near: f32| {
                let win = &all.wins["w"];
                let (up, shrink) = win.poise(1.0, near, flat);
                let place = mul(&mul(&stand, &shift(win.across.value + pivot[0] * (1.0 - shrink), win.down.value + pivot[1] * (1.0 - shrink), -up)), &scaled(shrink));
                seen(&place, 450.0, 250.0, 0.0).unwrap()
            };
            all.wins.insert("w".into(), win);
            let drag = Drag { address: "w".into(), from: 1, grip: [100.0, 400.0], lift: 0.0, still: None };
            let before = middle(&all, all.camera().stand(0.0, 0.0), drag.grip, 1.0);
            all.put(&drag, 2);
            let after = middle(&all, all.camera().stand(1.0, 0.0), [450.0, 250.0], 0.0);
            assert!((before[0] - after[0]).abs() < 0.5 && (before[1] - after[1]).abs() < 0.5, "{before:?} {after:?}");
        }
    }

    #[test]
    fn a_throw_to_the_side_does_not_go_up() {
        assert_eq!(meant([2000.0, 600.0]), [2000.0, 0.0]);
        assert_eq!(meant([-900.0, 1000.0]), [-900.0, 1000.0]);
    }

    #[test]
    fn a_quick_swipe_goes_on_to_the_next_desk() {
        assert_eq!(chosen(2, 2.0, 2.3, 0.1), 2);
        assert_eq!(chosen(2, 2.0, 2.6, 0.1), 3);
        assert_eq!(chosen(2, 2.0, 2.1, 1.5), 3);
        assert_eq!(chosen(2, 2.0, 1.9, -1.5), 1);
        assert_eq!(chosen(3, 2.7, 2.8, 1.5), 4, "the last swipe is still on its way");
        assert_eq!(chosen(2, 2.0, 2.6, -1.5), 2, "it was taken back");
    }

    #[test]
    fn fingers_that_have_stopped_have_no_pace() {
        let begin = Instant::now();
        let at = |ms: u64| begin + Duration::from_millis(ms);
        let flight = Flight { far: 80.0, reach: 80.0, base: 0.0, lag: 0.0, steps: vec![(at(0), 0.0), (at(40), 40.0), (at(80), 80.0)], held: false, landing: false };
        assert!((flight.pace(at(85)) - 1000.0).abs() < 1.0);
        assert_eq!(flight.pace(at(300)), 0.0);
    }

    #[test]
    fn at_the_desktop_the_camera_sees_the_screen_as_it_is() {
        let camera = Camera::new([2560.0, 1440.0], 0.0, [0.0; 2], false);
        let stand = camera.stand(0.0, 0.0);
        let p = seen(&stand, -1280.0, -720.0, 0.0).unwrap();
        assert!(p[0].abs() < 1e-3 && p[1].abs() < 1e-3);
        let back = under(&stand, [100.0, 200.0], 0.0);
        assert!((back[0] + 1180.0).abs() < 1e-2 && (back[1] + 520.0).abs() < 1e-2);
    }

    #[test]
    fn the_inverse_takes_the_screen_back_onto_the_card() {
        let camera = Camera::new([2560.0, 1440.0], 1.0, [8.0, -4.0], false);
        let m = mul(&camera.stand(0.6, 0.0), &shift(-300.0, -200.0, -90.0));
        let inv = inverse_plane(&m).unwrap();
        let p = seen(&m, 120.0, 80.0, 0.0).unwrap();
        let q: Vec<f32> = inv.iter().map(|r| r[0] * p[0] + r[1] * p[1] + r[2]).collect();
        assert!((q[0] / q[2] - 120.0).abs() < 0.05 && (q[1] / q[2] - 80.0).abs() < 0.05);
    }

    #[test]
    fn special_rows_alternate_above_and_below() {
        assert_eq!([row_of(0), row_of(-1), row_of(-2), row_of(-3)], [-1, 1, -2, 2]);
    }
}
