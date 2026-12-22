//! A finger over something long: the first direction decides whether it scrolls, and what was
//! thrown goes on by itself.

use std::time::Instant;

use super::input::{FINGER, Input, LEFT};

/// The finger has to go this far until it is clear where to.
const DECIDES: f32 = 12.0;
/// How fast a thrown list comes to rest, in parts a second.
const FRICTION: f32 = 2.8;
const SLOW: f32 = 24.0;

/// The speed of a finger, which does not come evenly.
#[derive(Debug, Clone, Copy)]
pub struct Pace {
    pub speed: f32,
    at: f32,
    last: Instant,
}

impl Pace {
    pub fn new(at: f32) -> Self {
        Self { speed: 0.0, at, last: Instant::now() }
    }

    pub fn go(&mut self, at: f32) {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32().clamp(0.004, 0.1);
        self.speed += ((at - self.at) / dt - self.speed) * 0.5;
        self.at = at;
        self.last = now;
    }

    /// What is left of it when the finger is lifted.
    pub fn end(&self) -> f32 {
        if self.last.elapsed().as_millis() > 90 { 0.0 } else { self.speed }
    }
}

/// Slows a throw down by a frame; returns how far it went.
pub fn glide(speed: &mut f32, dt: f32) -> f32 {
    let dt = super::motion::frame(dt);
    let way = *speed * dt;
    *speed *= (-FRICTION * dt).exp();
    if speed.abs() < SLOW {
        *speed = 0.0;
    }
    way
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    /// Not clear yet.
    Unknown,
    Scrolls,
    /// Takes the whole panel away.
    Pushes,
    /// To the side: it is for whatever is under it.
    Theirs,
}

/// What a finger does to a panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Told {
    Input(Input),
    /// The panel is pushed to its edge so far, in pixels.
    Push(f32),
    /// It was let go at this distance, with this speed.
    Pushed(f32, f32),
}

/// Turns a finger over a panel into scrolling. What does not scroll gets the finger as it is.
#[derive(Debug, Default)]
pub struct Flick {
    press: Option<([f32; 2], Way)>,
    at: [f32; 2],
    pace: Option<Pace>,
    /// The way of the finger to the edge the panel came from.
    away: [f32; 2],
    push: Option<Pace>,
    thrown: f32,
    /// The finger was lifted, but what it threw still needs to know what is under it.
    left: bool,
}

impl Flick {
    /// `scrolls` tells whether there is something to scroll under a point.
    pub fn feed(&mut self, input: Input, scrolls: impl FnMut([f32; 2]) -> bool) -> Vec<Told> {
        self.feed_to(input, [0.0, -1.0], scrolls, |_| true)
    }

    /// The same for a panel that goes `away` in this direction, if it `pushes` from the point.
    pub fn feed_to(
        &mut self,
        input: Input,
        away: [f32; 2],
        mut scrolls: impl FnMut([f32; 2]) -> bool,
        pushes: impl Fn([f32; 2]) -> bool,
    ) -> Vec<Told> {
        match input {
            Input::Press(LEFT) => {
                self.thrown = 0.0;
                self.left = false;
                self.press = Some((self.at, Way::Unknown));
                self.pace = Some(Pace::new(self.at[1]));
                self.away = away;
                self.push = Some(Pace::new(self.along(self.at)));
                vec![Told::Input(input)]
            }
            Input::Move(p) => {
                let before = self.at;
                self.at = p;
                let Some((from, way)) = self.press else { return vec![Told::Input(input)] };
                if let Some(pace) = &mut self.pace {
                    pace.go(p[1]);
                }
                let along = self.along(p);
                if let Some(push) = &mut self.push {
                    push.go(along);
                }
                let far = [p[0] - from[0], p[1] - from[1]];
                match way {
                    Way::Scrolls => vec![Told::Input(Input::Scroll { dy: (before[1] - p[1]) / FINGER, fingers: true })],
                    Way::Pushes => vec![Told::Push(self.along(far))],
                    Way::Theirs => vec![Told::Input(input)],
                    Way::Unknown if far[0].hypot(far[1]) < DECIDES => vec![Told::Input(input)],
                    Way::Unknown => {
                        let aside = far[0].abs() > far[1].abs();
                        let way = if !aside && scrolls(from) {
                            Way::Scrolls
                        } else if aside == (self.away[0] != 0.0) && self.along(far) > 0.0 && pushes(from) {
                            Way::Pushes
                        } else {
                            Way::Theirs
                        };
                        self.press = Some((from, way));
                        if way == Way::Theirs {
                            return vec![Told::Input(input)];
                        }
                        // What was pressed is let go without a click.
                        vec![Told::Input(Input::Leave), Told::Input(Input::Release(LEFT)), Told::Input(Input::Move(from))]
                    }
                }
            }
            Input::Release(LEFT) => {
                let speed = self.pace.take().map_or(0.0, |p| p.end());
                let push = self.push.take().map_or(0.0, |p| p.end());
                match self.press.take() {
                    Some((_, Way::Scrolls)) => {
                        self.thrown = -speed;
                        Vec::new()
                    }
                    Some((from, Way::Pushes)) => vec![Told::Pushed(self.along(self.at) - self.along(from), push)],
                    _ => vec![Told::Input(input)],
                }
            }
            Input::Leave if self.thrown != 0.0 => {
                self.left = true;
                Vec::new()
            }
            other => vec![Told::Input(other)],
        }
    }

    /// Where the finger went down.
    pub fn from(&self) -> Option<[f32; 2]> {
        self.press.map(|(from, _)| from)
    }

    fn along(&self, v: [f32; 2]) -> f32 {
        v[0] * self.away[0] + v[1] * self.away[1]
    }

    /// The throw goes on.
    pub fn step(&mut self, dt: f32) -> Vec<Input> {
        if self.thrown == 0.0 {
            return Vec::new();
        }
        let mut told = vec![Input::Scroll { dy: glide(&mut self.thrown, dt) / FINGER, fingers: true }];
        if self.thrown == 0.0 && std::mem::take(&mut self.left) {
            told.push(Input::Leave);
        }
        told
    }

    pub fn moving(&self) -> bool {
        self.thrown != 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(flick: &mut Flick, at: [f32; 2], scrolls: bool) {
        flick.feed(Input::Move(at), |_| scrolls);
        flick.feed(Input::Press(LEFT), |_| scrolls);
    }

    #[test]
    fn a_tap_stays_a_tap() {
        let mut flick = Flick::default();
        press(&mut flick, [10.0, 10.0], true);
        flick.feed(Input::Move([13.0, 14.0]), |_| true);
        assert_eq!(flick.feed(Input::Release(LEFT), |_| true), [Told::Input(Input::Release(LEFT))]);
    }

    #[test]
    fn a_finger_scrolls_without_a_click() {
        let mut flick = Flick::default();
        press(&mut flick, [10.0, 100.0], true);
        let told = flick.feed(Input::Move([10.0, 80.0]), |_| true);
        assert_eq!(told[0], Told::Input(Input::Leave));
        let told = flick.feed(Input::Move([10.0, 65.0]), |_| true);
        assert_eq!(told, [Told::Input(Input::Scroll { dy: 1.0, fingers: true })]);
        assert!(flick.feed(Input::Release(LEFT), |_| true).is_empty());
    }

    #[test]
    fn what_does_not_scroll_is_pushed_away() {
        let mut flick = Flick::default();
        press(&mut flick, [10.0, 100.0], false);
        flick.feed(Input::Move([10.0, 80.0]), |_| false);
        assert_eq!(flick.feed(Input::Move([10.0, 40.0]), |_| false), [Told::Push(60.0)]);
        assert!(matches!(flick.feed(Input::Release(LEFT), |_| false)[..], [Told::Pushed(far, _)] if far == 60.0));
    }

    #[test]
    fn a_panel_from_the_side_goes_back_there() {
        let mut flick = Flick::default();
        let away = [1.0, 0.0];
        let mut feed = |input, pushes: bool| flick.feed_to(input, away, |_| true, |_| pushes);
        feed(Input::Move([100.0, 10.0]), true);
        feed(Input::Press(LEFT), true);
        feed(Input::Move([120.0, 10.0]), true);
        assert_eq!(feed(Input::Move([150.0, 10.0]), true), [Told::Push(50.0)]);
        assert!(matches!(feed(Input::Release(LEFT), true)[..], [Told::Pushed(far, _)] if far == 50.0));
        feed(Input::Press(LEFT), false);
        let aside = Input::Move([190.0, 10.0]);
        assert_eq!(feed(aside, false), [Told::Input(aside)]);
    }
}
