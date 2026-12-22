//! Where the keyboard stands and how large it is. A hand moves it and pulls its upper corners; the
//! place is kept for a wide screen and for a tall one apart, in parts of the screen.

use serde::{Deserialize, Serialize};

use crate::ui::theme::{read_state, write_state};

/// Nobody could type on less.
const LEAST: [f32; 2] = [480.0, 260.0];
/// How near to an edge it is at the edge.
const SNAP: f32 = 36.0;
/// The most of the height of the screen it may take.
const MOST: f32 = 0.75;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shape {
    /// The part of the width of the screen it takes.
    pub wide: f32,
    /// How tall it is beside its common height.
    pub tall: f32,
    /// Where it is, from the left end to the right one.
    pub place: f32,
    /// How far it is over the lower edge, in parts of the height of the screen. At the edge the
    /// windows make room for it, and higher it lies over them.
    pub lift: f32,
}

impl Default for Shape {
    fn default() -> Self {
        Self { wide: 1.0, tall: 1.0, place: 0.5, lift: 0.0 }
    }
}

impl Shape {
    pub fn is_full(&self) -> bool {
        self.wide >= 1.0 && self.lift <= 0.0
    }

    /// Its height, if the common one is `common`.
    pub fn height(&self, common: f32, high: f32) -> f32 {
        (common * self.tall).clamp(LEAST[1].min(high * MOST), high * MOST).round()
    }

    pub fn rect(&self, [w, h]: [f32; 2], common: f32) -> [f32; 4] {
        let wide = (w * self.wide).clamp(LEAST[0].min(w), w).round();
        let tall = self.height(common, h);
        let x = ((w - wide) * self.place.clamp(0.0, 1.0)).round();
        let y = (h - tall - h * self.lift).clamp(0.0, h - tall).round();
        [x, y, wide, tall]
    }

    /// The shape that stands there. Near the edges it is drawn to them.
    pub fn of([x, y, wide, tall]: [f32; 4], [w, h]: [f32; 2], common: f32) -> Self {
        let free = w - wide;
        let under = h - y - tall;
        Self {
            wide: if free < SNAP { 1.0 } else { wide / w },
            tall: tall / common.max(1.0),
            place: if free < SNAP {
                0.5
            } else if x < SNAP / 2.0 {
                0.0
            } else if free - x < SNAP / 2.0 {
                1.0
            } else {
                x / free
            },
            lift: if under < SNAP { 0.0 } else { under / h },
        }
    }
}

/// What a finger holds, and how far from its point it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Grab {
    Whole([f32; 2]),
    /// The upper left corner or the upper right one.
    Left([f32; 2]),
    Right([f32; 2]),
}

impl Grab {
    /// Where the board goes when the finger is at `p`.
    pub fn pull(self, p: [f32; 2], [x, y, w, h]: [f32; 4], [wide, high]: [f32; 2]) -> [f32; 4] {
        let (Self::Whole(far) | Self::Left(far) | Self::Right(far)) = self;
        let at = [p[0] - far[0], p[1] - far[1]];
        let foot = y + h;
        let top = at[1].clamp((foot - high * MOST).max(0.0), (foot - LEAST[1]).max(0.0));
        let least = LEAST[0].min(wide);
        match self {
            Self::Whole(_) => [at[0].clamp(0.0, (wide - w).max(0.0)), at[1].clamp(0.0, (high - h).max(0.0)), w, h],
            Self::Left(_) => {
                let left = at[0].clamp(0.0, (x + w - least).max(0.0));
                [left, top, x + w - left, foot - top]
            }
            Self::Right(_) => {
                let right = at[0].clamp((x + least).min(wide), wide);
                [x, top, right - x, foot - top]
            }
        }
    }
}

/// The shape it has, and the one a key brings back.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Pair {
    now: Shape,
    other: Shape,
}

impl Default for Pair {
    fn default() -> Self {
        Self { now: Shape::default(), other: Shape { wide: 0.45, place: 1.0, ..Shape::default() } }
    }
}

/// All the keyboards share it, those of the passwords as well.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Form {
    wide: Pair,
    tall: Pair,
}

impl Form {
    pub fn load() -> Self {
        read_state("keyboard.json").unwrap_or_default()
    }

    pub fn save(&self) {
        write_state("keyboard.json", self);
    }

    fn pair(&mut self, [w, h]: [f32; 2]) -> &mut Pair {
        if w > h { &mut self.wide } else { &mut self.tall }
    }

    pub fn shape(mut self, screen: [f32; 2]) -> Shape {
        self.pair(screen).now
    }

    pub fn with(mut self, screen: [f32; 2], shape: Shape) -> Self {
        self.pair(screen).now = shape;
        self
    }

    /// The whole width, or what it was before.
    pub fn turn(mut self, screen: [f32; 2]) -> Self {
        let pair = self.pair(screen);
        if !pair.now.is_full() {
            pair.other = pair.now;
            pair.now = Shape::default();
        } else if pair.other.is_full() {
            *pair = Pair { now: Pair::default().other, ..*pair };
        } else {
            pair.now = pair.other;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: [f32; 2] = [1876.0, 1080.0];
    const COMMON: f32 = 426.0;

    #[test]
    fn it_is_at_the_bottom_at_first() {
        assert_eq!(Shape::default().rect(SCREEN, COMMON), [0.0, 654.0, 1876.0, 426.0]);
    }

    #[test]
    fn a_corner_leaves_the_opposite_one() {
        let rect = Grab::Left([0.0, 0.0]).pull([900.0, 500.0], [0.0, 654.0, 1876.0, 426.0], SCREEN);
        assert_eq!(rect, [900.0, 500.0, 976.0, 580.0]);
        assert_eq!(Shape::of(rect, SCREEN, COMMON).rect(SCREEN, COMMON), rect);
        let least = Grab::Right([0.0, 0.0]).pull([0.0, 5000.0], rect, SCREEN);
        assert_eq!(least, [900.0, 820.0, LEAST[0], LEAST[1]]);
    }

    #[test]
    fn it_is_lifted_and_comes_down_to_the_edge() {
        let small = [900.0, 654.0, 800.0, 426.0];
        let up = Grab::Whole([10.0, 10.0]).pull([410.0, 310.0], small, SCREEN);
        assert_eq!(Shape::of(up, SCREEN, COMMON).rect(SCREEN, COMMON), [400.0, 300.0, 800.0, 426.0]);
        let near = Grab::Whole([0.0, 0.0]).pull([1070.0, 640.0], small, SCREEN);
        let shape = Shape::of(near, SCREEN, COMMON);
        assert_eq!((shape.lift, shape.place), (0.0, 1.0));
    }

    #[test]
    fn the_key_brings_the_shape_back() {
        let own = Shape { wide: 0.5, tall: 1.2, place: 0.3, lift: 0.1 };
        let form = Form::default().with(SCREEN, own);
        assert!(form.turn(SCREEN).shape(SCREEN).is_full());
        assert_eq!(form.turn(SCREEN).turn(SCREEN).shape(SCREEN), own);
        assert!(form.shape([1080.0, 1876.0]).is_full());
    }
}
