//! A level to drag along, drawn by the `level` shader.

use super::{
    input::{Input, LEFT, Stroke, inside},
    marks::Marks,
    motion::Spring,
    paint::Paint,
    theme::{Color, Theme},
};

pub enum Slid {
    Moved(f32),
    Dropped,
    Turned(i32),
}

pub struct Slider {
    grab: Spring,
    held: bool,
    at: Option<[f32; 2]>,
    /// Where it was last drawn.
    rect: [f32; 4],
    margin: f32,
    /// Where the level was when two fingers took it.
    from: Option<f32>,
}

impl Slider {
    pub fn new() -> Self {
        Self {
            grab: Spring::new(0.0, 260.0, 20.0),
            held: false,
            at: None,
            rect: [0.0; 4],
            margin: 14.0,
            from: None,
        }
    }

    pub fn over(&self, p: [f32; 2]) -> bool {
        super::input::inside(self.rect, p)
    }

    pub fn held(&self) -> bool {
        self.held
    }

    pub fn step(&mut self, dt: f32) -> bool {
        self.grab.set(if self.held { 1.0 } else { 0.0 });
        self.grab.step(dt)
    }

    fn part(&self, x: f32) -> f32 {
        ((x - self.rect[0]) / self.rect[2]).clamp(0.0, 1.0)
    }

    /// Takes the pointer, in the coordinates it was drawn in.
    pub fn input(&mut self, input: Input) -> Option<Slid> {
        let [x, y, w, h] = self.rect;
        let felt = [x - self.margin, y, w + 2.0 * self.margin, h];
        match input {
            Input::Move(p) => {
                self.at = Some(p);
                if self.held {
                    return Some(Slid::Moved(self.part(p[0])));
                }
            }
            Input::Leave => self.at = None,
            Input::Press(LEFT) => {
                if let Some(p) = self.at.filter(|p| inside(felt, *p)) {
                    self.held = true;
                    return Some(Slid::Moved(self.part(p[0])));
                }
            }
            Input::Release(LEFT) => {
                if self.held {
                    self.held = false;
                    return Some(Slid::Dropped);
                }
            }
            Input::Scroll { dy, fingers: false } => {
                if self.at.is_some_and(|p| inside(felt, p)) {
                    return Some(Slid::Turned(if dy < 0.0 { 1 } else { -1 }));
                }
            }
            _ => {}
        }
        None
    }

    /// Two fingers to the side move the level on from where it is. The first stroke is asked
    /// where the pointer is; returns `None` if it is not for this one.
    pub fn stroke(&mut self, stroke: Stroke, level: f32) -> Option<Slid> {
        if self.from.is_none() {
            let [x, y, w, h] = self.rect;
            let felt = [x - self.margin, y, w + 2.0 * self.margin, h];
            if stroke.upright || stroke.done || !self.at.is_some_and(|p| inside(felt, p)) {
                return None;
            }
            self.from = Some(level);
            self.held = true;
        }
        if stroke.done {
            self.from = None;
            self.held = false;
            return Some(Slid::Dropped);
        }
        let from = self.from?;
        Some(Slid::Moved((from + stroke.far * 1.3 / self.rect[2].max(1.0)).clamp(0.0, 1.0)))
    }

    pub fn draw(&mut self, paint: &mut Paint, theme: &Theme, rect: [f32; 4], level: f32, fill: Color, time: f32) {
        self.rect = rect;
        let grab = self.grab.value;
        Marks::new(theme, "level").fill(fill).draw(paint, rect, |u| {
            u.float(level.clamp(0.0, 1.0)).float(grab).float(time);
        });
    }
}
