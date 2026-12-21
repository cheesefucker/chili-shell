use super::motion::Spring;

pub const LEFT: u32 = 0x110;
pub const RIGHT: u32 = 0x111;
pub const MIDDLE: u32 = 0x112;

/// What the pointer did, in the coordinates of whoever is told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Input {
    Move([f32; 2]),
    Leave,
    Press(u32),
    Release(u32),
    /// Lines of a wheel; `fingers` is true for a touchpad.
    Scroll { dy: f32, fingers: bool },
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
            Input::Scroll { .. } => {}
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
