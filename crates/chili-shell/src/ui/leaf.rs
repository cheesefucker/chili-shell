//! Pages in a row that go with the hand. It only counts: at 1.5 the second and the third page are
//! seen half each.

use super::{input::Stroke, motion::Spring};

#[derive(Debug, Clone, Copy)]
pub struct Leaf {
    spring: Spring,
    /// The way of the hand for one page.
    pub pitch: f32,
    pub first: f32,
    pub last: f32,
    from: f32,
    going: bool,
}

/// A little further than the hand may go, and harder and harder.
fn soft(over: f32, end: bool) -> f32 {
    (if end { 0.22 } else { 0.12 }) * (1.0 - (-over * 2.0).exp())
}

impl Leaf {
    pub fn new(current: i32, pitch: f32) -> Self {
        Self {
            spring: Spring::new(current as f32, 210.0, 29.0).precision(0.001),
            pitch,
            first: f32::MIN,
            last: f32::MAX,
            from: current as f32,
            going: false,
        }
    }

    pub fn value(&self) -> f32 {
        self.spring.value
    }

    pub fn busy(&self) -> bool {
        self.going || self.spring.moving()
    }

    pub fn jump(&mut self, current: i32) {
        self.going = false;
        self.spring.hold(false);
        self.spring.jump(current as f32);
    }

    pub fn take(&mut self) {
        self.from = self.spring.value;
        self.spring.jump(self.from);
        self.spring.hold(true);
        self.going = true;
    }

    /// The hand is this far from where it took it. One swipe turns one page: behind the ends there
    /// is nothing, and past the next page it only gives way a little.
    pub fn pull(&mut self, far: f32) {
        let to = self.from - far / self.pitch;
        let near = self.from.round();
        let low = self.first.max(near - 1.0);
        let high = self.last.min(near + 1.0);
        self.spring.set(if to > high {
            high + soft(to - high, high == self.last)
        } else if to < low {
            low - soft(low - to, low == self.first)
        } else {
            to
        });
    }

    /// Lets it go; returns the page it goes to.
    pub fn drop(&mut self, speed: f32) -> i32 {
        self.going = false;
        let near = self.from.round();
        let far = self.spring.value - speed / self.pitch * 0.18 - near;
        self.spring.hold(false);
        let way = if far > 0.35 {
            1.0
        } else if far < -0.35 {
            -1.0
        } else {
            0.0
        };
        (near + way).clamp(self.first, self.last) as i32
    }

    /// Two fingers turn it; returns the page they have chosen, when they are gone.
    pub fn stroke(&mut self, stroke: Stroke) -> Option<i32> {
        if !self.going {
            self.take();
        }
        self.pull(stroke.far);
        stroke.done.then(|| self.drop(stroke.speed))
    }

    /// Goes to the current page, if no hand has it; returns whether it moves.
    pub fn step(&mut self, current: i32, dt: f32) -> bool {
        if !self.going {
            self.spring.set(current as f32);
        }
        self.spring.step(dt) || self.going
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf() -> Leaf {
        let mut leaf = Leaf::new(1, 100.0);
        leaf.first = 0.0;
        leaf.last = 3.0;
        leaf
    }

    #[test]
    fn one_swipe_turns_one_page() {
        let mut leaf = leaf();
        leaf.take();
        leaf.pull(-1000.0);
        assert!(leaf.value() > 2.0 && leaf.value() < 2.2);
        assert_eq!(leaf.drop(0.0), 2);
    }

    #[test]
    fn a_short_pull_returns_and_a_throw_turns() {
        let mut leaf = leaf();
        leaf.take();
        leaf.pull(20.0);
        assert_eq!(leaf.drop(0.0), 1);
        leaf.jump(1);
        leaf.take();
        leaf.pull(20.0);
        assert_eq!(leaf.drop(400.0), 0);
    }

    #[test]
    fn behind_the_end_there_is_nothing() {
        let mut leaf = leaf();
        leaf.jump(0);
        leaf.take();
        leaf.pull(500.0);
        assert!(leaf.value() < 0.0 && leaf.value() > -0.23);
        assert_eq!(leaf.drop(900.0), 0);
    }
}
