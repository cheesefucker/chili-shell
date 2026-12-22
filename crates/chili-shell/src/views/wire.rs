//! The wires between the blocks: a bent strip from a socket of one to a socket of another, with
//! a packet of light running along it.

use std::time::{Duration, Instant};

use chili_gfx::shaders;

use crate::{
    shell::Shell,
    ui::{
        paint::{Paint, Uniforms},
        theme::Color,
    },
};

/// How a wire leaves its block and comes to the other.
#[derive(Clone, Copy, Default)]
pub struct Style {
    /// From the middles of the facing sides.
    pub spread: bool,
    /// Between the facing sides where they overlap, if they do enough.
    pub neat: bool,
    /// From a point to the left side of a block, as from a button of the bar.
    pub leash: bool,
}

/// Where a wire goes.
#[derive(Clone, Copy)]
pub struct Path {
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub way: [f32; 2],
    pub bend: f32,
}

impl Path {
    pub fn spot(&self, t: f32) -> [f32; 2] {
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        let pull = |i: usize| (self.start[i] + self.way[i] * self.bend, self.end[i] - self.way[i] * self.bend);
        let at = |i: usize| {
            let (p, q) = pull(i);
            a * self.start[i] + b * p + c * q + d * self.end[i]
        };
        [at(0), at(1)]
    }
}

/// The way from rect `a` to rect `b`: x, y, width, height.
pub fn path(a: [f32; 4], b: [f32; 4], style: Style) -> Path {
    let right = |r: [f32; 4]| r[0] + r[2];
    let bottom = |r: [f32; 4]| r[1] + r[3];
    let way = if style.leash || b[0] >= right(a) {
        [1.0, 0.0]
    } else if a[0] >= right(b) {
        [-1.0, 0.0]
    } else if b[1] >= a[1] {
        [0.0, 1.0]
    } else {
        [0.0, -1.0]
    };
    let across = way[0] != 0.0;
    let gap = if way[0] > 0.0 {
        b[0] - right(a)
    } else if way[0] < 0.0 {
        a[0] - right(b)
    } else if way[1] > 0.0 {
        b[1] - bottom(a)
    } else {
        a[1] - bottom(b)
    };
    let (low, high) = if across {
        (a[1].max(b[1]), bottom(a).min(bottom(b)))
    } else {
        (a[0].max(b[0]), right(a).min(right(b)))
    };
    let span = high - low;
    let shared = (style.neat && span >= 24.0).then_some((low + high) / 2.0);
    let away = if across {
        b[1] + b[3] / 2.0 - a[1] - a[3] / 2.0
    } else {
        b[0] + b[2] / 2.0 - a[0] - a[2] / 2.0
    };
    let skew = away.signum() * (span / 3.0).min((away.abs() * 0.35).max(40.0));
    // A point of a side of a rect: the side the wire leaves by when `out`.
    let side = |r: [f32; 4], out: bool, along: Option<f32>| -> [f32; 2] {
        let sign = if out { 1.0 } else { -1.0 };
        if across {
            let x = if way[0] * sign > 0.0 { right(r) } else { r[0] };
            [x, along.unwrap_or(r[1] + r[3] / 2.0)]
        } else {
            let y = if way[1] * sign > 0.0 { bottom(r) } else { r[1] };
            [along.unwrap_or(r[0] + r[2] / 2.0), y]
        }
    };
    let (start, end) = if style.spread {
        match shared {
            Some(middle) => (side(a, true, Some(middle - skew / 2.0)), side(b, false, Some(middle + skew / 2.0))),
            None => (side(a, true, None), side(b, false, None)),
        }
    } else if style.leash {
        ([a[0], a[1]], [b[0], (b[1] + 24.0).max((a[1] - 24.0).min(bottom(b) - 24.0))])
    } else if across {
        ([if way[0] > 0.0 { right(a) } else { a[0] }, a[1] + 13.0], [if way[0] > 0.0 { b[0] } else { right(b) }, b[1] + 13.0])
    } else {
        ([a[0] + 24.0, if way[1] > 0.0 { bottom(a) } else { a[1] }], [b[0] + 24.0, if way[1] > 0.0 { b[1] } else { bottom(b) }])
    };
    let length = ((end[0] - start[0]).powi(2) + (end[1] - start[1]).powi(2)).sqrt();
    let most = if style.neat { (gap * 0.9).max(8.0) } else { 160.0 };
    Path {
        start,
        end,
        way,
        bend: most.min(length * 0.45).max(8.0),
    }
}

/// A wire that comes when both of its ends stand still, and goes with them.
pub struct Wire {
    pub from: String,
    pub to: String,
    pub style: Style,
    tied: bool,
    /// It goes, and what it was tied to may go too.
    pub leaving: bool,
    shown: f32,
    last: Instant,
}

impl Wire {
    pub fn new(from: &str, to: &str, style: Style) -> Self {
        Self {
            from: from.to_owned(),
            to: to.to_owned(),
            style,
            tied: false,
            leaving: false,
            shown: 0.0,
            last: Instant::now(),
        }
    }

    /// How far it has come, from 0 to 1, given whether both ends are open and stand still.
    pub fn come(&mut self, open: bool, settled: bool) -> f32 {
        let now = Instant::now();
        let dt = crate::ui::motion::frame(now.duration_since(self.last).as_secs_f32());
        self.last = now;
        self.tied = open && !self.leaving && (self.tied || settled);
        self.shown = if self.tied { self.shown + dt / 0.22 } else { self.shown - dt / 0.11 }.clamp(0.0, 1.0);
        self.shown * self.shown * (3.0 - 2.0 * self.shown)
    }

    pub fn gone(&self) -> bool {
        self.shown <= 0.0
    }

    /// It still comes or goes, and somebody draws it.
    pub fn coming(&self) -> bool {
        self.shown != if self.tied { 1.0 } else { 0.0 } && self.last.elapsed() < Duration::from_millis(200)
    }
}

/// A glow of light, as `Flare`.
pub fn flare(paint: &mut Paint, middle: [f32; 2], size: [f32; 2], tone: Color, power: f32, opacity: f32) {
    let mut u = Uniforms::new(opacity);
    u.float(power).vec2(size).vec4(tone);
    paint.effect(
        "flare",
        shaders::FLARE_FRAG,
        [middle[0] - size[0] / 2.0, middle[1] - size[1] / 2.0, size[0], size[1]],
        &mut u,
        [None; 4],
    );
}

/// Where the light of the pointer is thrown back, and how strongly: the point of the wire
/// nearest to it.
fn shine(path: &Path, light: [f32; 2]) -> (f32, f32) {
    let far = |t: f32| {
        let p = path.spot(t);
        (p[0] - light[0]).powi(2) + (p[1] - light[1]).powi(2)
    };
    let (mut best, mut near) = (0.0, f32::MAX);
    for i in 0..=20 {
        let here = far(i as f32 / 20.0);
        if here < near {
            near = here;
            best = i as f32 / 20.0;
        }
    }
    let mut step = 1.0 / 40.0;
    while step > 0.002 {
        for t in [(best - step).max(0.0), (best + step).min(1.0)] {
            let here = far(t);
            if here < near {
                near = here;
                best = t;
            }
        }
        step /= 2.0;
    }
    (best, (-near.sqrt() / 320.0).exp())
}

/// Draws the wire along `path` in `tone`, this much seen. With the pointer as a light the
/// packet stands where the wire bends towards it; without it the packet runs by itself.
pub fn draw(shell: &Shell, paint: &mut Paint, path: &Path, tone: Color, opacity: f32, light: Option<[f32; 2]>) {
    if opacity <= 0.0 {
        return;
    }
    let theme = &shell.theme;
    let mut u = Uniforms::new(opacity);
    u.float(20.0)
        .float(path.bend * 0.06)
        .vec4([path.start[0], path.start[1], path.end[0], path.end[1]])
        .vec4([
            path.start[0] + path.way[0] * path.bend,
            path.start[1] + path.way[1] * path.bend,
            path.end[0] - path.way[0] * path.bend,
            path.end[1] - path.way[1] * path.bend,
        ])
        .vec4(tone);
    paint.grid("wire", (shaders::WIRE_VERT, shaders::WIRE_FRAG), chili_gfx::renderer::WIRE_CELLS, [0.0, 0.0, 1.0, 1.0], &mut u);
    let fade = |c: Color| [c[0] * opacity, c[1] * opacity, c[2] * opacity, c[3] * opacity];
    for at in [path.start, path.end] {
        let socket = [(at[0] - 5.0).round(), (at[1] - 5.0).round(), 10.0, 10.0];
        paint.outline(socket, fade(theme.surface), fade(tone), 2.0, 0.0);
        flare(paint, at, [110.0, 44.0], tone, 0.55, opacity);
    }
    let packet = match light {
        Some(light) => Some(shine(path, light)).filter(|(_, power)| *power > 0.03),
        None if theme.motion() > 0.0 && !shell.system.on_battery => {
            Some(((shell.look.time * 1000.0 / (700.0 + path.bend * 8.0)).rem_euclid(1.0), 1.0))
        }
        None => None,
    };
    if let Some((along, power)) = packet {
        let at = path.spot(along);
        let seen = opacity * power;
        let lit = |c: Color| [c[0] * seen, c[1] * seen, c[2] * seen, c[3] * seen];
        paint.rect([at[0] - 3.0, at[1] - 3.0, 6.0, 6.0], lit(theme.text), 0.0);
        flare(paint, at, [180.0, 60.0], tone, 1.0, seen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goes_between_facing_sides() {
        let p = path([0.0, 0.0, 100.0, 100.0], [200.0, 20.0, 100.0, 100.0], Style { spread: true, neat: true, ..Default::default() });
        assert_eq!(p.way, [1.0, 0.0]);
        assert_eq!(p.start[0], 100.0);
        assert_eq!(p.end[0], 200.0);
        let q = path([0.0, 0.0, 100.0, 100.0], [0.0, 300.0, 100.0, 50.0], Style { spread: true, ..Default::default() });
        assert_eq!(q.way, [0.0, 1.0]);
        assert_eq!(q.start, [50.0, 100.0]);
        assert_eq!(q.end, [50.0, 300.0]);
    }
}
