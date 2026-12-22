//! What the picture is made of, and how strong it is: a page for the panels and one for the
//! wallpaper. Without some of it the computer works less.

use chili_gfx::Pass;

use super::{Part, rule};
use crate::{
    shell::{LookChange, Shell},
    ui::{
        input::{Input, LEFT, Pointer, Stroke, inside},
        marks::charge,
        motion::Spring,
        paint::Paint,
        slider::{Slid, Slider},
        text::Font,
        theme::{Effect, LETTERS, PANEL_EFFECTS, RADIUS, WALL_EFFECTS},
        toggle::{SIZE, Toggle},
    },
};

const PAGES: [(&str, &[Effect]); 2] = [("Panels", PANEL_EFFECTS), ("Wallpaper", WALL_EFFECTS)];
const ROW: f32 = 46.0;
/// A row that has room for its explanation.
const TALL: f32 = 74.0;
const TABS: f32 = 56.0;
const TOP: f32 = 102.0;
/// Percents that a turn of the wheel and the hand go by.
const STEP: f32 = 5.0;

/// How tall it is.
pub fn height() -> f32 {
    TOP + PANEL_EFFECTS.len() as f32 * ROW + 10.0
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    All,
    Page(usize),
}

pub struct Effects {
    pointer: Pointer,
    all: Toggle,
    page: usize,
    mark: Spring,
    sliders: Vec<Slider>,
    pressed: Option<Hit>,
    width: f32,
}

impl Effects {
    pub fn new() -> Self {
        Self {
            pointer: Pointer::default(),
            all: Toggle::new(),
            page: 0,
            mark: Spring::new(0.0, 420.0, 40.0).precision(0.002),
            sliders: PANEL_EFFECTS.iter().map(|_| Slider::new()).collect(),
            pressed: None,
            width: 0.0,
        }
    }

    fn rows(&self) -> &'static [Effect] {
        PAGES[self.page].1
    }

    fn tab(&self, i: usize) -> [f32; 4] {
        let wide = (self.width - 36.0) / PAGES.len() as f32;
        [18.0 + i as f32 * wide, TABS, wide, 36.0]
    }

    fn under(&self, p: [f32; 2]) -> Option<Hit> {
        if inside([self.width - SIZE[0] - 26.0, 6.0, SIZE[0] + 16.0, 36.0], p) {
            return Some(Hit::All);
        }
        (0..PAGES.len()).find(|i| inside(self.tab(*i), p)).map(Hit::Page)
    }

    fn slide(shell: &Shell, effect: &Effect, slid: Slid) {
        let most = effect.most as f32;
        let next = match slid {
            Slid::Moved(part) => (part * most / STEP).round() * STEP,
            Slid::Turned(way) => shell.theme.chosen(effect.name) as f32 + way as f32 * STEP,
            Slid::Dropped => return,
        };
        shell.change_look(LookChange::Strength(effect.name, next.clamp(0.0, most) as u32));
    }
}

impl Part for Effects {
    fn busy(&self) -> bool {
        self.sliders.iter().any(Slider::held)
    }

    fn fingers(&mut self, shell: &Shell, stroke: Stroke) -> bool {
        // The single ones wait while all of them are off.
        if !shell.theme.saved.effects {
            return false;
        }
        let rows = self.rows();
        for (slider, effect) in self.sliders.iter_mut().zip(rows) {
            let level = shell.theme.chosen(effect.name) as f32 / effect.most as f32;
            if let Some(slid) = slider.stroke(stroke, level) {
                Self::slide(shell, effect, slid);
                return true;
            }
        }
        false
    }

    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        self.mark.set(self.page as f32);
        let mut busy = self.all.step(shell.theme.saved.effects, dt) | self.mark.step(dt);
        for slider in &mut self.sliders {
            busy |= slider.step(dt);
        }
        busy
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        if shell.theme.saved.effects || self.busy() {
            let rows = self.rows();
            for (slider, effect) in self.sliders.iter_mut().zip(rows) {
                if let Some(slid) = slider.input(input) {
                    Self::slide(shell, effect, slid);
                    return true;
                }
            }
        }
        let over = self.pointer.at.and_then(|p| self.under(p));
        match input {
            Input::Press(LEFT) if over.is_some() => {
                self.pressed = over;
                true
            }
            Input::Release(LEFT) if self.pressed.is_some() => {
                if self.pressed.take() == over {
                    match over {
                        Some(Hit::All) => shell.change_look(LookChange::Effects),
                        Some(Hit::Page(page)) => self.page = page,
                        None => {}
                    }
                }
                true
            }
            Input::Move(_) | Input::Leave => true,
            _ => false,
        }
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        self.width = w;
        let on = theme.saved.effects;
        let font = Font::mono(LETTERS);
        let title = paint.measure("EFFECTS", font);
        paint.label("EFFECTS", font, 18.0, (46.0 - title[1]) / 2.0, if on { theme.text } else { theme.text_dim });
        self.all.draw(paint, theme, [w - SIZE[0] - 18.0, 14.0], on, self.pressed == Some(Hit::All), 1.0);
        rule(paint, theme, 0.0, 46.0, w, false);
        let over = self.pointer.at.and_then(|p| self.under(p));
        // The pages.
        let first = self.tab(0);
        paint.outline([first[0], first[1], first[2] * PAGES.len() as f32, first[3]], theme.field(), theme.edge(), 1.0, RADIUS);
        charge(paint, theme, shell.look.drift, [first[0] + 2.0 + self.mark.value * first[2], first[1] + 2.0, first[2] - 4.0, first[3] - 4.0], RADIUS);
        for (i, (name, _)) in PAGES.iter().enumerate() {
            let lit = i == self.page || over == Some(Hit::Page(i));
            paint.centered(&name.to_uppercase(), font, self.tab(i), if lit { theme.text } else { theme.dull() });
        }
        let fade = if on { 1.0 } else { 0.45 };
        let dim = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * fade];
        let rows = self.rows();
        let row = ((h - TOP - 10.0) / rows.len() as f32).min(TALL);
        for (i, (effect, slider)) in rows.iter().zip(&mut self.sliders).enumerate() {
            let y = TOP + i as f32 * row;
            let percent = theme.chosen(effect.name);
            let line = paint.measure("A", font)[1];
            let ink = if percent > 0 { theme.text } else { theme.text_dim };
            paint.label(&effect.title.to_uppercase(), font, 18.0, y + (ROW - line) / 2.0, dim(ink));
            let level = percent as f32 / effect.most as f32;
            slider.draw(paint, theme, [112.0, y + (ROW - 24.0) / 2.0, w - 112.0 - 84.0, 24.0], level, dim(theme.text), shell.look.time);
            let text = format!("{percent}%");
            let wide = paint.measure(&text, font)[0];
            paint.label(&text, font, w - 18.0 - wide, y + (ROW - line) / 2.0, dim(ink));
            if row >= TALL {
                paint.label(effect.detail, Font::mono(14.0), 18.0, y + ROW - 2.0, dim(theme.text_dim));
            }
        }
    }
}
