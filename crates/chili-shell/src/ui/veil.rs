//! Black over a whole screen, for what comes before and after: the logo of the start and the login
//! screen go through it, and so do the login screen and the desktop.

use std::time::{Duration, Instant};

use super::{
    motion::{Curve, Tween},
    paint::Paint,
};

const RISES: f32 = 0.7;
const FALLS: f32 = 0.25;
/// A picture that does not come must not keep the screen dark.
const PATIENCE: Duration = Duration::from_millis(1500);

pub struct Veil {
    dark: Tween,
    since: Option<Instant>,
}

impl Veil {
    /// With `closed` the screen is dark at first.
    pub fn new(closed: bool) -> Self {
        Self {
            dark: Tween::new(if closed { 1.0 } else { 0.0 }, RISES, Curve([0.33, 0.0, 0.2, 1.0])),
            since: closed.then(Instant::now),
        }
    }

    /// It goes once what is behind it is ready.
    pub fn update(&mut self, ready: bool, dt: f32) -> bool {
        if self.since.is_some_and(|since| ready || since.elapsed() > PATIENCE) {
            self.since = None;
            self.dark.set(0.0);
            // The time until now is not a part of the way.
            return true;
        }
        self.dark.step(dt) || self.since.is_some()
    }

    /// Dark again. Says how long that takes.
    pub fn close(&mut self) -> Duration {
        self.since = None;
        self.dark.duration = FALLS;
        self.dark.set(1.0);
        Duration::from_secs_f32(FALLS)
    }

    pub fn draw(&self, paint: &mut Paint, size: [f32; 2]) {
        if self.dark.value > 0.0 {
            paint.rect([0.0, 0.0, size[0], size[1]], [0.0, 0.0, 0.0, self.dark.value], 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_waits_goes_and_comes_back() {
        let mut veil = Veil::new(true);
        assert!(veil.update(false, 0.016));
        assert_eq!(veil.dark.value, 1.0);
        while veil.update(true, 0.016) {}
        assert_eq!(veil.dark.value, 0.0);
        veil.close();
        while veil.update(true, 0.016) {}
        assert_eq!(veil.dark.value, 1.0);
    }

    #[test]
    fn without_it_nothing_moves() {
        let mut veil = Veil::new(false);
        assert!(!veil.update(false, 0.016));
        assert_eq!(veil.dark.value, 0.0);
    }
}
