use std::time::{Duration, Instant};

use super::motion::Spring;

pub const LEFT: u32 = 0x110;
pub const RIGHT: u32 = 0x111;
pub const MIDDLE: u32 = 0x112;

/// Pixels of a touchpad in a line of `Input::Scroll`.
pub const FINGER: f32 = 15.0;

/// What the pointer did, in the coordinates of whoever is told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Input {
    Move([f32; 2]),
    Leave,
    Press(u32),
    Release(u32),
    /// Lines of a wheel; `fingers` is true for a touchpad, and then a line is `FINGER` pixels.
    Scroll { dy: f32, fingers: bool },
    /// Two fingers went this far over the touchpad, to the right and down, or were lifted.
    Fingers(Option<[f32; 2]>),
}

pub use smithay_client_toolkit::seat::keyboard::Keysym;

/// A key that went down, or repeats.
#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    pub sym: Keysym,
    /// What it types, if anything.
    pub text: Option<String>,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// How far a list goes, in pixels: `line` for a step of a wheel, and as far as two fingers went.
pub fn scrolled(dy: f32, fingers: bool, line: f32) -> f32 {
    dy * if fingers { FINGER } else { line }
}

/// Where the pointer is and which button is held.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pointer {
    pub at: Option<[f32; 2]>,
    pub button: Option<u32>,
    /// Where the button went down.
    pub from: Option<[f32; 2]>,
}

impl Pointer {
    pub fn feed(&mut self, input: Input) {
        match input {
            Input::Move(at) => self.at = Some(at),
            Input::Leave => {
                self.at = None;
                self.button = None;
                self.from = None;
            }
            Input::Press(button) => {
                self.button = Some(button);
                self.from = self.at;
            }
            Input::Release(_) => {
                self.button = None;
                self.from = None;
            }
            Input::Scroll { .. } | Input::Fingers(_) => {}
        }
    }

    pub fn over(&self, rect: [f32; 4]) -> bool {
        self.at.is_some_and(|p| inside(rect, p))
    }

    pub fn pressed(&self, rect: [f32; 4]) -> bool {
        self.button.is_some() && self.from.is_some_and(|p| inside(rect, p))
    }
}

pub fn inside(rect: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= rect[0] && p[1] >= rect[1] && p[0] < rect[0] + rect[2] && p[1] < rect[1] + rect[3]
}

pub fn offset(input: Input, dx: f32, dy: f32) -> Input {
    match input {
        Input::Move([x, y]) => Input::Move([x - dx, y - dy]),
        other => other,
    }
}

/// What two fingers over the touchpad do, once it is clear which way they go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub upright: bool,
    /// The way since the beginning, along the direction.
    pub far: f32,
    /// The same to the right and down, for what goes any way.
    pub way: [f32; 2],
    /// In pixels a second, along the direction.
    pub speed: f32,
    pub done: bool,
}

/// A swipe of two fingers. The first direction decides whose it is.
#[derive(Debug, Clone, Copy, Default)]
pub struct Fingers {
    way: [f32; 2],
    speed: [f32; 2],
    upright: Option<bool>,
    last: Option<Instant>,
}

impl Fingers {
    /// The end is not told when the pointer has left the surface.
    const REST: Duration = Duration::from_millis(800);

    pub fn feed(&mut self, delta: Option<[f32; 2]>) -> Option<Stroke> {
        let Some([dx, dy]) = delta else {
            return self.finish();
        };
        let now = Instant::now();
        let dt = self.last.map_or(0.1, |last| now.duration_since(last).as_secs_f32()).clamp(0.004, 0.1);
        for (speed, delta) in self.speed.iter_mut().zip([dx, dy]) {
            *speed += (delta / dt - *speed) * 0.4;
        }
        self.last = Some(now);
        self.way = [self.way[0] + dx, self.way[1] + dy];
        let [x, y] = self.way;
        if self.upright.is_none() && x.abs() + y.abs() >= 5.0 {
            self.upright = Some(y.abs() > x.abs());
        }
        self.stroke(false)
    }

    fn stroke(&self, done: bool) -> Option<Stroke> {
        let upright = self.upright?;
        let along = usize::from(upright);
        Some(Stroke { upright, far: self.way[along], way: self.way, speed: self.speed[along], done })
    }

    fn finish(&mut self) -> Option<Stroke> {
        // They have stopped before they were lifted.
        if self.last.is_some_and(|last| last.elapsed() > Duration::from_millis(90)) {
            self.speed = [0.0; 2];
        }
        let stroke = self.stroke(true);
        *self = Self::default();
        stroke
    }

    /// When silent fingers count as lifted.
    pub fn rest_at(&self) -> Option<Instant> {
        self.last.map(|at| at + Self::REST)
    }

    pub fn rest(&mut self) -> Option<Stroke> {
        if self.rest_at().is_some_and(|at| at <= Instant::now()) {
            return self.finish();
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_direction_of_two_fingers_decides() {
        let mut fingers = Fingers::default();
        assert_eq!(fingers.feed(Some([1.0, 2.0])), None);
        let told = |stroke: Option<Stroke>| stroke.map(|s| (s.upright, s.far, s.done));
        let stroke = fingers.feed(Some([0.0, 6.0]));
        assert!(stroke.is_some_and(|s| s.speed > 0.0));
        assert_eq!(told(stroke), Some((true, 8.0, false)));
        let aslant = fingers.feed(Some([40.0, 1.0]));
        assert_eq!(told(aslant), Some((true, 9.0, false)));
        assert_eq!(aslant.map(|s| s.way), Some([41.0, 9.0]));
        assert_eq!(told(fingers.feed(None)), Some((true, 9.0, true)));
        assert_eq!(fingers.feed(None), None);
        assert_eq!(fingers.rest_at(), None);
    }
}

/// Something that moves away from a press, by whole dots.
#[derive(Debug, Clone, Copy)]
pub struct Lean {
    spring: Spring,
}

impl Default for Lean {
    fn default() -> Self {
        Self {
            spring: Spring::new(0.0, 500.0, 12.0),
        }
    }
}

impl Lean {
    pub fn press(&mut self, pressed: bool) {
        self.spring.set(if pressed { 1.0 } else { 0.0 });
    }

    pub fn step(&mut self, dt: f32) -> bool {
        self.spring.step(dt)
    }

    pub fn value(&self) -> f32 {
        -(self.spring.value * 3.0).round() * 2.0
    }
}
