//! A piece of paper to try the pen on: the line is as thick as the pressure says.

use chili_gfx::Pass;

use super::{Part, words};
use crate::{
    shell::Shell,
    ui::{
        input::{Input, LEFT, inside},
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS, alpha},
    },
};

/// Old lines go when there are more points than this.
const MOST: usize = 3000;
const THICK: f32 = 14.0;

/// What the pen does now.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Touch {
    /// Its tip is on the screen.
    pub down: bool,
    /// From 0 to 1.
    pub pressure: f32,
    pub eraser: bool,
}

struct Dot {
    at: [f32; 2],
    size: f32,
}

#[derive(Default)]
pub struct Pad {
    at: Option<[f32; 2]>,
    size: [f32; 2],
    down: bool,
    last: Option<Dot>,
    dots: Vec<Dot>,
    clear: [f32; 4],
}

impl Pad {
    fn go(&mut self, shell: &Shell, to: [f32; 2]) {
        let touch = shell.pen.get();
        if touch.eraser && touch.down {
            self.dots.retain(|d| (d.at[0] - to[0]).hypot(d.at[1] - to[1]) > 18.0);
            return;
        }
        // A finger and a mouse do not press.
        let pressure = if touch.down { touch.pressure } else { 0.35 };
        let size = 1.5 + THICK * pressure;
        let from = self.last.take().unwrap_or(Dot { at: to, size });
        let far = (to[0] - from.at[0]).hypot(to[1] - from.at[1]);
        let steps = (far / (size * 0.3).max(1.0)).ceil().clamp(1.0, 200.0);
        for step in 1..=steps as usize {
            let t = step as f32 / steps;
            let mix = |a: f32, b: f32| a + (b - a) * t;
            self.dots.push(Dot { at: [mix(from.at[0], to[0]), mix(from.at[1], to[1])], size: mix(from.size, size) });
        }
        if self.dots.len() > MOST {
            self.dots.drain(..self.dots.len() - MOST);
        }
        self.last = Some(Dot { at: to, size });
    }
}

impl Part for Pad {
    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        match input {
            Input::Move(p) => {
                self.at = Some(p);
                if self.down {
                    self.go(shell, p);
                }
                self.down
            }
            Input::Press(LEFT) => {
                let Some(p) = self.at else { return false };
                if inside(self.clear, p) {
                    self.dots.clear();
                } else {
                    self.down = true;
                    self.last = None;
                    self.go(shell, p);
                }
                true
            }
            Input::Release(LEFT) => std::mem::take(&mut self.down),
            Input::Leave => {
                self.at = None;
                self.down = false;
                false
            }
            _ => false,
        }
    }

    fn busy(&self) -> bool {
        self.down
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        self.size = size;
        let rect = [16.0, 8.0, size[0] - 32.0, size[1] - 16.0];
        paint.outline(rect, alpha(theme.surface, 0.8), theme.edge(), 1.0, RADIUS);
        let touch = shell.pen.get();
        let line = if touch.down {
            let what = if touch.eraser { "Eraser" } else { "Pen" };
            format!("{what} {}%", (touch.pressure * 100.0).round())
        } else {
            "Try the pen here".into()
        };
        words(paint, &line, LETTERS, rect[0] + 14.0, rect[1] + 12.0, theme.text_dim);
        paint.with_clip(rect, |paint| {
            for dot in &self.dots {
                let half = dot.size / 2.0;
                paint.rect([dot.at[0] - half, dot.at[1] - half, dot.size, dot.size], theme.text, half);
            }
        });
        // The pressure, along the lower edge.
        if touch.down {
            paint.rect([rect[0] + 8.0, rect[1] + rect[3] - 8.0, (rect[2] - 16.0) * touch.pressure.clamp(0.0, 1.0), 3.0], theme.accent, 1.5);
        }
        self.clear = [rect[0] + rect[2] - 52.0, rect[1] + 6.0, 46.0, 46.0];
        if !self.dots.is_empty() {
            paint.centered("delete", Font::icons(20.0), self.clear, alpha(theme.text, 0.8));
        }
    }
}
