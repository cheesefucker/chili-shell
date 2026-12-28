//! What is turned by hand: a knob with some positions, and a roller that turns pages.

use super::{
    input::{FINGER, Input, LEFT, inside},
    marks::Marks,
    motion::Spring,
    paint::Paint,
    theme::{Color, Theme},
};

/// The way of the hand from one position to the next, up or to the right.
const STEP: f32 = 13.0;

/// The same for a page of a roller: its ribs go about as far as the hand.
const PAGE: f32 = 130.0;

/// A knob. Its positions are counted from 0; a click goes to the next one.
pub struct Knob {
    turn: Spring,
    grab: Spring,
    /// Where the hand took it, and where it stood then.
    held: Option<([f32; 2], i32)>,
    at: Option<[f32; 2]>,
    moved: bool,
    count: i32,
    rect: [f32; 4],
    started: bool,
    rest: f32,
}

impl Default for Knob {
    fn default() -> Self {
        Self {
            turn: Spring::new(0.0, 520.0, 24.0).precision(0.001),
            grab: Spring::new(0.0, 260.0, 20.0),
            held: None,
            at: None,
            moved: false,
            count: 2,
            rect: [0.0; 4],
            started: false,
            rest: 0.0,
        }
    }
}

impl Knob {
    pub fn held(&self) -> bool {
        self.held.is_some()
    }

    pub fn over(&self) -> bool {
        self.at.is_some_and(|p| inside(self.rect, p))
    }

    pub fn step(&mut self, dt: f32) -> bool {
        self.grab.set(if self.held.is_some() { 1.0 } else if self.over() { 0.5 } else { 0.0 });
        self.turn.step(dt) | self.grab.step(dt)
    }

    /// It is not there now, so no hand holds it.
    pub fn hide(&mut self) {
        self.held = None;
        self.rect = [0.0; 4];
        self.started = false;
    }

    /// Takes the pointer; returns the position it was turned to.
    pub fn input(&mut self, input: Input, now: i32) -> Option<i32> {
        let last = self.count - 1;
        let to = match input {
            Input::Move(p) => {
                self.at = Some(p);
                let (from, stood) = self.held?;
                let way = (p[0] - from[0]) - (p[1] - from[1]);
                // Many positions are closer to each other.
                let step = if self.count > 24 { STEP / 2.5 } else { STEP };
                self.moved |= way.abs() > 5.0;
                (stood + (way / step).round() as i32).clamp(0, last)
            }
            Input::Leave => {
                self.at = None;
                self.held = None;
                return None;
            }
            Input::Press(LEFT) => {
                self.moved = false;
                self.held = self.at.filter(|p| inside(self.rect, *p)).map(|p| (p, now));
                return None;
            }
            Input::Release(LEFT) => {
                self.held.take()?;
                if self.moved {
                    return None;
                }
                (now + 1).rem_euclid(self.count)
            }
            Input::Scroll { dy, fingers } if self.over() => {
                self.rest -= dy * if fingers { FINGER / 30.0 } else { 1.0 };
                let whole = self.rest.trunc();
                self.rest -= whole;
                (now + whole as i32).clamp(0, last)
            }
            _ => return None,
        };
        (to != now).then_some(to)
    }

    pub fn draw(&mut self, paint: &mut Paint, theme: &Theme, rect: [f32; 4], [at, count]: [i32; 2], fill: Color, time: f32) {
        self.rect = rect;
        self.count = count.max(1);
        let part = at as f32 / (count - 1).max(1) as f32;
        if self.started {
            self.turn.set(part);
        } else {
            self.turn.jump(part);
            self.started = true;
        }
        let (turn, grab) = (self.turn.value, self.grab.value);
        Marks::new(theme, "knob").fill(fill).draw(paint, rect, |u| {
            u.float(time).float(turn).float(count.min(25) as f32).float(grab);
        });
    }
}

/// A roller: pulled to the side it turns pages, and a click on its end turns one.
pub struct Roller {
    grab: Spring,
    held: Option<([f32; 2], i32)>,
    at: Option<[f32; 2]>,
    moved: bool,
    rect: [f32; 4],
}

impl Default for Roller {
    fn default() -> Self {
        Self { grab: Spring::new(0.0, 260.0, 20.0), held: None, at: None, moved: false, rect: [0.0; 4] }
    }
}

impl Roller {
    pub fn held(&self) -> bool {
        self.held.is_some()
    }

    pub fn step(&mut self, dt: f32) -> bool {
        self.grab.set(if self.held.is_some() { 1.0 } else if self.at.is_some_and(|p| inside(self.rect, p)) { 0.5 } else { 0.0 });
        self.grab.step(dt)
    }

    /// Returns the page it is turned to.
    pub fn input(&mut self, input: Input, now: i32) -> Option<i32> {
        match input {
            Input::Move(p) => {
                self.at = Some(p);
                let (from, stood) = self.held?;
                let way = from[0] - p[0];
                self.moved |= way.abs() > 5.0;
                let to = stood + (way / PAGE).round() as i32;
                (to != now).then_some(to)
            }
            Input::Leave => {
                self.at = None;
                self.held = None;
                None
            }
            Input::Press(LEFT) => {
                self.moved = false;
                self.held = self.at.filter(|p| inside(self.rect, *p)).map(|p| (p, now));
                None
            }
            Input::Release(LEFT) => {
                let (from, _) = self.held.take()?;
                let part = (from[0] - self.rect[0]) / self.rect[2].max(1.0);
                match part {
                    _ if self.moved => None,
                    ..0.4 => Some(now - 1),
                    0.6.. => Some(now + 1),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// `turn` is the page that is seen, also between two of them.
    pub fn draw(&mut self, paint: &mut Paint, theme: &Theme, rect: [f32; 4], turn: f32, time: f32) {
        self.rect = rect;
        let grab = self.grab.value;
        Marks::new(theme, "roller").draw(paint, rect, |u| {
            u.float(time).float(turn).float(grab);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn knob() -> Knob {
        Knob { rect: [0.0, 0.0, 50.0, 50.0], count: 5, ..Knob::default() }
    }

    #[test]
    fn a_click_is_one_position_and_a_pull_is_many() {
        let mut knob = knob();
        knob.input(Input::Move([25.0, 25.0]), 0);
        knob.input(Input::Press(LEFT), 0);
        assert_eq!(knob.input(Input::Release(LEFT), 4), Some(0));
        knob.input(Input::Press(LEFT), 1);
        assert_eq!(knob.input(Input::Move([25.0, 25.0 - 2.0 * STEP]), 1), Some(3));
        assert_eq!(knob.input(Input::Move([25.0, -900.0]), 3), Some(4));
        assert_eq!(knob.input(Input::Release(LEFT), 4), None);
    }

    #[test]
    fn the_wheel_stops_at_the_ends() {
        let mut knob = knob();
        knob.input(Input::Move([25.0, 25.0]), 0);
        assert_eq!(knob.input(Input::Scroll { dy: 1.0, fingers: false }, 0), None);
        assert_eq!(knob.input(Input::Scroll { dy: -1.0, fingers: false }, 0), Some(1));
    }
}
