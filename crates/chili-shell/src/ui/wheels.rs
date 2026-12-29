//! Three wheels with days, hours and minutes, as a timer has them.

use std::time::Instant;

use super::{
    input::{FINGER, Input, Key, Keysym, LEFT, inside},
    motion::Spring,
    paint::Paint,
    text::Font,
    theme::{Color, RADIUS, Theme, mix},
};

const COUNT: [i32; 3] = [61, 24, 60];
const WORTH: [i32; 3] = [24 * 60, 60, 1];
const UNITS: [&str; 3] = ["d", "h", "min"];
/// From one number to the next.
pub const ROW: f32 = 30.0;
/// The furthest that a throw goes.
const FAR: f32 = 30.0;

struct Held {
    wheel: usize,
    from: f32,
    stood: f32,
    moved: bool,
    /// Where the hand was last, and how fast it went in pixels of a second.
    last: (Instant, f32),
    speed: f32,
}

pub struct Wheels {
    turns: [Spring; 3],
    at: Option<[f32; 2]>,
    held: Option<Held>,
    /// The one that the keys turn.
    active: usize,
    /// The next digit begins a new number.
    fresh: bool,
    /// Something was chosen since the last reminder.
    pub dialed: bool,
    rest: f32,
    rect: [f32; 4],
}

impl Default for Wheels {
    fn default() -> Self {
        let turn = |at: f32| Spring::new(at, 190.0, 26.0).precision(0.004);
        Self { turns: [turn(0.0), turn(0.0), turn(15.0)], at: None, held: None, active: 2, fresh: true, dialed: false, rest: 0.0, rect: [0.0; 4] }
    }
}

/// The days have an end, the others go round.
fn within(wheel: usize, at: f32) -> f32 {
    if wheel == 0 { at.clamp(0.0, (COUNT[0] - 1) as f32) } else { at }
}

impl Wheels {
    pub fn held(&self) -> bool {
        self.held.is_some()
    }

    fn number(&self, wheel: usize) -> i32 {
        (self.turns[wheel].target.round() as i32).rem_euclid(COUNT[wheel])
    }

    pub fn minutes(&self) -> i32 {
        (0..3).map(|i| self.number(i) * WORTH[i]).sum()
    }

    /// It became a reminder.
    pub fn taken(&mut self) {
        (self.dialed, self.fresh) = (false, true);
    }

    fn turn(&mut self, wheel: usize, to: f32) {
        self.turns[wheel].set(within(wheel, to).round());
        (self.active, self.dialed) = (wheel, true);
    }

    /// To a number by the shorter way.
    fn choose(&mut self, wheel: usize, number: i32) {
        let count = COUNT[wheel];
        let by = number - self.number(wheel);
        let by = if wheel == 0 { by } else { (by + count / 2).rem_euclid(count) - count / 2 };
        self.turn(wheel, self.turns[wheel].target.round() + by as f32);
    }

    pub fn step(&mut self, dt: f32) -> bool {
        self.turns.iter_mut().fold(false, |moves, turn| moves | turn.step(dt))
    }

    fn under(&self) -> Option<usize> {
        let p = self.at.filter(|p| inside(self.rect, *p))?;
        Some((((p[0] - self.rect[0]) / self.rect[2] * 3.0) as usize).min(2))
    }

    pub fn input(&mut self, input: Input) {
        match input {
            Input::Move(p) => {
                self.at = Some(p);
                let Some(held) = &mut self.held else { return };
                let way = held.from - p[1];
                held.moved |= way.abs() > 4.0;
                let past = held.last.0.elapsed().as_secs_f32();
                if past > 0.004 {
                    held.speed = held.speed * 0.4 + (held.last.1 - p[1]) / past * 0.6;
                    held.last = (Instant::now(), p[1]);
                }
                if held.moved {
                    let (wheel, to) = (held.wheel, held.stood + way / ROW);
                    self.turns[wheel].jump(within(wheel, to));
                    (self.active, self.dialed, self.fresh) = (wheel, true, true);
                }
            }
            Input::Press(LEFT) => {
                if let (Some(wheel), Some(p)) = (self.under(), self.at) {
                    let stood = self.turns[wheel].value;
                    self.turns[wheel].jump(stood);
                    self.held = Some(Held { wheel, from: p[1], stood, moved: false, last: (Instant::now(), p[1]), speed: 0.0 });
                }
            }
            Input::Release(LEFT) | Input::Leave => {
                if let Some(held) = self.held.take() {
                    let value = self.turns[held.wheel].value;
                    let to = if held.moved {
                        // A hand that rested before it let go throws nothing.
                        let speed = if held.last.0.elapsed().as_millis() < 60 { held.speed } else { 0.0 };
                        value + (speed / ROW * 0.2).clamp(-FAR, FAR)
                    } else {
                        // A click takes the number that is there.
                        value.round() + ((held.from - self.rect[1] - self.rect[3] / 2.0) / ROW).round()
                    };
                    self.turn(held.wheel, to);
                    self.fresh = true;
                }
                if input == Input::Leave {
                    self.at = None;
                }
            }
            Input::Scroll { dy, fingers } => {
                if let Some(wheel) = self.under() {
                    self.rest += dy * if fingers { FINGER / ROW } else { 1.0 };
                    let steps = self.rest.trunc();
                    self.rest -= steps;
                    if steps != 0.0 {
                        self.turn(wheel, self.turns[wheel].target.round() + steps);
                        self.fresh = true;
                    }
                }
            }
            _ => {}
        }
    }

    /// Digits write the number, and the arrows go to another one. Returns whether the key was for it.
    pub fn key(&mut self, key: &Key) -> bool {
        let wheel = self.active;
        match key.sym {
            Keysym::Left | Keysym::Right => {
                self.active = if key.sym == Keysym::Left { wheel.saturating_sub(1) } else { (wheel + 1).min(2) };
                self.fresh = true;
            }
            Keysym::Up | Keysym::Down => {
                self.turn(wheel, self.turns[wheel].target.round() + if key.sym == Keysym::Up { 1.0 } else { -1.0 });
                self.fresh = true;
            }
            Keysym::BackSpace => {
                self.choose(wheel, 0);
                self.fresh = true;
            }
            _ => {
                let Some(digit) = key.text.as_deref().and_then(|text| text.parse::<i32>().ok()).filter(|n| (0..10).contains(n)) else { return false };
                let longer = self.number(wheel) * 10 + digit;
                self.choose(wheel, if self.fresh || longer >= COUNT[wheel] { digit } else { longer });
                self.fresh = false;
            }
        }
        true
    }

    pub fn draw(&mut self, paint: &mut Paint, theme: &Theme, rect: [f32; 4], tone: Color) {
        self.rect = rect;
        let middle = rect[1] + rect[3] / 2.0;
        let under = self.under();
        paint.outline([rect[0], middle - ROW / 2.0, rect[2], ROW], theme.field(), theme.edge(), 1.0, RADIUS);
        let one = rect[2] / 3.0;
        paint.with_clip(rect, |paint| {
            for (i, turn) in self.turns.iter().enumerate() {
                let x = rect[0] + one * i as f32;
                let near = turn.value.round() as i32;
                for at in near - 2..=near + 2 {
                    if i == 0 && !(0..COUNT[0]).contains(&at) {
                        continue;
                    }
                    let off = at as f32 - turn.value;
                    let main = off.abs() < 0.5;
                    let color = if main { if i == self.active { tone } else { theme.text } } else { mix(theme.text, theme.low, if under == Some(i) { 0.45 } else { 0.7 }) };
                    let place = [x, middle + off * ROW - ROW / 2.0, one * 0.62, ROW];
                    paint.centered(&at.rem_euclid(COUNT[i]).to_string(), Font::mono(if main { 20.0 } else { 14.0 }), place, color);
                }
                paint.centered(UNITS[i], Font::mono(13.0), [x + one * 0.58, middle - ROW / 2.0, 28.0, ROW], theme.dull());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wheels() -> Wheels {
        Wheels { rect: [0.0, 0.0, 300.0, 90.0], ..Wheels::default() }
    }

    fn typed(wheels: &mut Wheels, keys: &str) {
        for c in keys.chars() {
            let sym = match c {
                '<' => Keysym::Left,
                '^' => Keysym::Up,
                _ => Keysym::NoSymbol,
            };
            assert!(wheels.key(&Key { sym, text: Some(c.to_string()), ctrl: false, shift: false, alt: false }));
        }
    }

    #[test]
    fn digits_and_arrows_choose_a_time() {
        let mut wheels = wheels();
        assert_eq!((wheels.minutes(), wheels.dialed), (15, false));
        typed(&mut wheels, "18<2<1");
        assert_eq!((wheels.minutes(), wheels.dialed), (24 * 60 + 2 * 60 + 18, true));
        typed(&mut wheels, "^");
        assert_eq!(wheels.minutes(), 2 * 24 * 60 + 2 * 60 + 18);
        // There is no 99th day, so the second digit begins again.
        typed(&mut wheels, "99");
        assert_eq!(wheels.minutes() / (24 * 60), 9);
    }

    #[test]
    fn a_hand_turns_the_wheel_under_it() {
        let mut wheels = wheels();
        wheels.input(Input::Move([250.0, 45.0]));
        wheels.input(Input::Scroll { dy: 3.0, fingers: false });
        assert_eq!(wheels.minutes(), 18);
        wheels.input(Input::Scroll { dy: -19.0, fingers: false });
        assert_eq!(wheels.minutes(), 59);
        // The days stop at their first.
        wheels.input(Input::Move([50.0, 45.0]));
        wheels.input(Input::Scroll { dy: -2.0, fingers: false });
        assert_eq!(wheels.minutes(), 59);
        wheels.input(Input::Move([50.0, 75.0]));
        wheels.input(Input::Press(LEFT));
        wheels.input(Input::Release(LEFT));
        assert_eq!(wheels.minutes(), 24 * 60 + 59);
    }
}
