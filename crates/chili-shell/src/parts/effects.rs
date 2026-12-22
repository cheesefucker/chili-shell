//! What the picture is made of. Without some of it the computer works less.

use chili_gfx::Pass;

use super::{Part, rule};
use crate::{
    shell::{LookChange, Shell},
    ui::{
        input::{Input, LEFT, Pointer, inside},
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS},
        toggle::{SIZE, Toggle},
    },
};

const ROWS: [(&str, &str, &str); 6] = [
    ("glow", "Light", "Around what shines"),
    ("motion", "Motion", "Grain, waves and streams. Costs the most"),
    ("trails", "Trails", "The hand bends the colours, panels leave a trail"),
    ("crt", "CRT", "Lines and colours of an old screen"),
    ("glitches", "Glitch", "A fault now and then"),
    ("vision", "Vision", "Frames around the things on the wallpaper"),
];

const ROW: f32 = 58.0;
const TOP: f32 = 52.0;

/// How tall it is.
pub fn height() -> f32 {
    TOP + ROWS.len() as f32 * ROW + 10.0
}

pub struct Effects {
    pointer: Pointer,
    all: Toggle,
    rows: Vec<Toggle>,
    pressed: Option<usize>,
    width: f32,
}

impl Effects {
    pub fn new() -> Self {
        Self {
            pointer: Pointer::default(),
            all: Toggle::new(),
            rows: ROWS.iter().map(|_| Toggle::new()).collect(),
            pressed: None,
            width: 0.0,
        }
    }

    /// 0 is the switch of all of them, then the rows.
    fn under(&self, p: [f32; 2]) -> Option<usize> {
        let w = self.width;
        if inside([w - SIZE[0] - 26.0, 6.0, SIZE[0] + 16.0, 36.0], p) {
            return Some(0);
        }
        (0..ROWS.len())
            .find(|i| inside([6.0, TOP + *i as f32 * ROW, w - 12.0, ROW], p))
            .map(|i| i + 1)
    }
}

impl Part for Effects {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        let theme = &shell.theme;
        let mut busy = self.all.step(theme.saved.effects, dt);
        for (toggle, (name, _, _)) in self.rows.iter_mut().zip(ROWS) {
            busy |= toggle.step(theme.chosen(name), dt);
        }
        busy
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        let over = self.pointer.at.and_then(|p| self.under(p));
        // The single ones wait while all of them are off.
        let over = over.filter(|i| *i == 0 || shell.theme.saved.effects);
        match input {
            Input::Press(LEFT) if over.is_some() => {
                self.pressed = over;
                true
            }
            Input::Release(LEFT) if self.pressed.is_some() => {
                if self.pressed.take() == over
                    && let Some(i) = over
                {
                    let name = if i == 0 { "effects" } else { ROWS[i - 1].0 };
                    shell.change_look(LookChange::Toggle(name));
                }
                true
            }
            Input::Move(_) | Input::Leave => true,
            _ => false,
        }
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, _] = size;
        self.width = w;
        let on = theme.saved.effects;
        let font = Font::mono(LETTERS);
        let title = paint.measure("EFFECTS", font);
        paint.label("EFFECTS", font, 18.0, (46.0 - title[1]) / 2.0, if on { theme.text } else { theme.text_dim });
        self.all.draw(paint, theme, [w - SIZE[0] - 18.0, 14.0], on, self.pressed == Some(0), 1.0);
        rule(paint, theme, 0.0, 46.0, w, false);
        let over = self.pointer.at.and_then(|p| self.under(p));
        let fade = if on { 1.0 } else { 0.45 };
        let dim = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * fade];
        for (i, ((name, title, detail), toggle)) in ROWS.iter().zip(&self.rows).enumerate() {
            let y = TOP + i as f32 * ROW;
            let row = [6.0, y, w - 12.0, ROW];
            if on && over == Some(i + 1) {
                paint.rect(row, theme.hover(), RADIUS);
            }
            paint.label(&title.to_uppercase(), font, 18.0, y + 8.0, dim(theme.text));
            paint.with_clip([18.0, y + 28.0, w - 18.0 - SIZE[0] - 30.0, 24.0], |paint| {
                paint.label(detail, Font::mono(14.0), 18.0, y + 31.0, dim(theme.text_dim));
            });
            let checked = theme.chosen(name);
            toggle.draw(paint, theme, [w - SIZE[0] - 18.0, y + (ROW - SIZE[1]) / 2.0], checked, self.pressed == Some(i + 1), fade);
        }
    }
}
