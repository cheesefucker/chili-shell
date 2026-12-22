//! A switch with a block that snaps between its ends: it gets longer on its way and runs a little
//! too far.

use super::{
    motion::Spring,
    paint::Paint,
    theme::Theme,
};

pub const SIZE: [f32; 2] = [38.0, 19.0];

pub struct Toggle {
    knob: Spring,
    started: bool,
    /// What it shows, for those that step it apart from the drawing.
    goal: bool,
}

impl Toggle {
    pub fn new() -> Self {
        Self {
            knob: Spring::new(0.0, 620.0, 27.0).precision(0.002),
            started: false,
            goal: false,
        }
    }

    /// Remembers what it shows; `step_kept` goes there.
    pub fn keep(&mut self, checked: bool) {
        if !self.started {
            self.started = true;
            self.knob.jump(if checked { 1.0 } else { 0.0 });
        }
        self.goal = checked;
    }

    pub fn step_kept(&mut self, dt: f32) -> bool {
        let goal = self.goal;
        self.knob.set(if goal { 1.0 } else { 0.0 });
        self.knob.step(dt)
    }

    pub fn step(&mut self, checked: bool, dt: f32) -> bool {
        let goal = if checked { 1.0 } else { 0.0 };
        if !self.started {
            self.started = true;
            self.knob.jump(goal);
        }
        self.knob.set(goal);
        self.knob.step(dt)
    }

    /// Draws it with its upper left corner at `at`.
    pub fn draw(&self, paint: &mut Paint, theme: &Theme, at: [f32; 2], checked: bool, pressed: bool, opacity: f32) {
        let fade = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * opacity];
        let [w, h] = SIZE;
        let rect = [at[0], at[1], w, h];
        paint.outline(
            rect,
            fade(if checked { theme.text } else { theme.surface }),
            fade(if checked { theme.text } else { theme.text_dim }),
            1.0,
            h / 2.0,
        );
        let run = w - 19.0;
        let width = 11.0 + (self.knob.velocity.abs() * 0.9).min(9.0) + if pressed { 3.0 } else { 0.0 };
        let x = (4.0 + run * self.knob.value - (width - 11.0) / 2.0).clamp(3.0, w - width - 3.0);
        paint.rect(
            [at[0] + x, at[1] + 4.0, width, 11.0],
            fade(if checked { theme.surface } else { theme.text_dim }),
            5.5,
        );
    }
}
