/// The time an animation goes on by in one frame. The first frame after a pause, or one that came
/// very late, is as long as any other: things wait instead of jumping.
pub fn frame(dt: f32) -> f32 {
    if dt > 0.06 { 1.0 / 60.0 } else { dt }
}

/// On whole pixels when it stands, and between them on its way: steps would be seen.
pub fn crisp(value: f32, moving: bool) -> f32 {
    if moving { value } else { value.round() }
}

/// A value on a spring. It follows the target and keeps its speed when the target moves. While it
/// is held there is no spring: the value is the target, and only its speed is measured.
#[derive(Debug, Clone, Copy)]
pub struct Spring {
    pub target: f32,
    pub value: f32,
    pub velocity: f32,
    pub stiffness: f32,
    pub damping: f32,
    /// The value is at the target when nobody could see the difference.
    pub precision: f32,
    pub held: bool,
    before: f32,
    moving: bool,
}

impl Spring {
    pub fn new(value: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            target: value,
            value,
            velocity: 0.0,
            stiffness,
            damping,
            precision: 0.004,
            held: false,
            before: value,
            moving: false,
        }
    }

    pub fn precision(mut self, precision: f32) -> Self {
        self.precision = precision;
        self
    }

    pub fn moving(&self) -> bool {
        self.moving
    }

    pub fn set(&mut self, target: f32) {
        if target.is_nan() || target == self.target {
            return;
        }
        self.target = target;
        if self.held {
            self.value = target;
        }
        self.moving = true;
    }

    pub fn jump(&mut self, to: f32) {
        self.value = to;
        self.target = to;
        self.velocity = 0.0;
        self.before = to;
        self.moving = false;
    }

    pub fn kick(&mut self, impulse: f32) {
        self.velocity += impulse;
        self.moving = true;
    }

    pub fn hold(&mut self, held: bool) {
        if held == self.held {
            return;
        }
        self.held = held;
        if held {
            self.velocity = 0.0;
            self.value = self.target;
            self.before = self.value;
        }
        self.moving = true;
    }

    /// Moves it by `dt` seconds; returns whether it still moves.
    pub fn step(&mut self, dt: f32) -> bool {
        if !self.moving {
            return false;
        }
        if self.held {
            // Smoothed, because the pointer does not move evenly.
            self.velocity += ((self.value - self.before) / dt.max(0.001) - self.velocity) * 0.4;
            self.before = self.value;
            if self.velocity.abs() < self.precision * 10.0 {
                self.velocity = 0.0;
                self.moving = false;
            }
            return self.moving;
        }
        let time = frame(dt);
        let steps = ((time * 240.0).ceil() as u32).max(4);
        let step = time / steps as f32;
        let (to, k, c) = (self.target, self.stiffness, self.damping);
        let (mut v, mut s) = (self.value, self.velocity);
        for _ in 0..steps {
            s += ((to - v) * k - s * c) * step;
            v += s * step;
        }
        if s.abs() < self.precision * 10.0 && (to - v).abs() < self.precision {
            self.velocity = 0.0;
            self.value = to;
            self.moving = false;
            return false;
        }
        self.velocity = s;
        self.value = v;
        true
    }
}

/// A cubic Bézier easing as in Qt's `BezierSpline` with one segment.
#[derive(Debug, Clone, Copy)]
pub struct Curve(pub [f32; 4]);

#[allow(dead_code)] // kept for a part still to come
/// `Theme.emphasized`, its first segment: the curve rises fast and settles slowly.
pub const EMPHASIZED: Curve = Curve([0.05, 0.7, 0.1, 1.0]);
pub const LINEAR: Curve = Curve([0.0, 0.0, 1.0, 1.0]);

impl Curve {
    pub fn at(&self, t: f32) -> f32 {
        let [x1, y1, x2, y2] = self.0;
        let t = t.clamp(0.0, 1.0);
        let bezier = |a: f32, b: f32, s: f32| {
            let u = 1.0 - s;
            3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
        };
        let mut lo = 0.0;
        let mut hi = 1.0;
        let mut s = t;
        for _ in 0..24 {
            let x = bezier(x1, x2, s);
            if (x - t).abs() < 1e-5 {
                break;
            }
            if x < t {
                lo = s;
            } else {
                hi = s;
            }
            s = (lo + hi) / 2.0;
        }
        bezier(y1, y2, s)
    }
}

/// A value that goes to its target in a fixed time along a curve.
#[derive(Debug, Clone, Copy)]
pub struct Tween {
    pub from: f32,
    pub to: f32,
    pub value: f32,
    pub duration: f32,
    pub curve: Curve,
    elapsed: f32,
    moving: bool,
}

impl Tween {
    pub fn new(value: f32, duration: f32, curve: Curve) -> Self {
        Self {
            from: value,
            to: value,
            value,
            duration,
            curve,
            elapsed: 0.0,
            moving: false,
        }
    }

    pub fn moving(&self) -> bool {
        self.moving
    }

    pub fn set(&mut self, to: f32) {
        if to == self.to {
            return;
        }
        self.from = self.value;
        self.to = to;
        self.elapsed = 0.0;
        self.moving = self.duration > 0.0;
        if !self.moving {
            self.value = to;
        }
    }

    pub fn jump(&mut self, to: f32) {
        self.from = to;
        self.to = to;
        self.value = to;
        self.moving = false;
    }

    pub fn step(&mut self, dt: f32) -> bool {
        if !self.moving {
            return false;
        }
        self.elapsed += frame(dt);
        let t = (self.elapsed / self.duration).min(1.0);
        self.value = self.from + (self.to - self.from) * self.curve.at(t);
        if t >= 1.0 {
            self.moving = false;
        }
        self.moving
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_settles_on_target() {
        let mut spring = Spring::new(0.0, 190.0, 17.0);
        spring.set(100.0);
        let mut frames = 0;
        while spring.step(1.0 / 60.0) {
            frames += 1;
            assert!(frames < 600);
        }
        assert_eq!(spring.value, 100.0);
    }

    #[test]
    fn curve_ends_meet() {
        assert!(EMPHASIZED.at(0.0).abs() < 1e-3);
        assert!((EMPHASIZED.at(1.0) - 1.0).abs() < 1e-3);
        assert!(EMPHASIZED.at(0.3) > 0.5);
    }
}
