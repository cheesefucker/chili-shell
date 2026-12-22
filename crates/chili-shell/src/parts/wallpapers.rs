//! The pictures to choose the wallpaper from, two in a row.

use chili_gfx::Pass;
use chili_ipc::{Request, SearchKind};

use super::Part;
use crate::{
    shell::Shell,
    ui::{
        input::{Input, LEFT, Pointer, inside},
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS},
    },
};

pub struct Wallpapers {
    pointer: Pointer,
    asked: bool,
    scroll: Spring,
    height: f32,
    cells: Vec<(String, [f32; 4])>,
    pressed: Option<String>,
}

impl Wallpapers {
    pub fn new() -> Self {
        Self {
            pointer: Pointer::default(),
            asked: false,
            scroll: Spring::new(0.0, 300.0, 34.0).precision(0.3),
            height: 0.0,
            cells: Vec::new(),
            pressed: None,
        }
    }

    fn under(&self, p: [f32; 2]) -> Option<String> {
        let at = [p[0], p[1] + self.scroll.value];
        self.cells.iter().find(|(_, r)| inside(*r, at)).map(|(id, _)| id.clone())
    }
}

impl Part for Wallpapers {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        if !self.asked {
            self.asked = true;
            shell.ask(Request::Search { kind: SearchKind::Wallpapers, text: String::new() });
        }
        self.scroll.step(dt)
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        match input {
            Input::Press(LEFT) => {
                self.pressed = self.pointer.at.and_then(|p| self.under(p));
                self.pressed.is_some()
            }
            Input::Release(LEFT) => {
                let over = self.pointer.at.and_then(|p| self.under(p));
                match self.pressed.take() {
                    Some(path) if over.as_ref() == Some(&path) => {
                        shell.ask(Request::Wallpaper { path });
                        true
                    }
                    _ => false,
                }
            }
            Input::Scroll { dy, fingers } => {
                let most = self.height;
                let step = crate::ui::input::scrolled(dy, fingers, 60.0);
                let next = (self.scroll.target + step).clamp(0.0, most);
                self.scroll.set(next);
                if fingers {
                    self.scroll.jump(next);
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
        let answer = shell.answers.get(&SearchKind::Wallpapers);
        let items = answer.map(|(_, items)| items.as_slice()).unwrap_or_default();
        if answer.is_some() && items.is_empty() {
            paint.centered("NO PICTURES", Font::mono(LETTERS), [0.0, 50.0, w, 30.0], theme.text_dim);
        }
        let room = w - 12.0;
        let cell_w = (room / 4.0).floor() * 2.0;
        let cell_h = (cell_w * 0.3).round() * 2.0;
        let current = shell.state.wallpaper.clone().unwrap_or_default();
        let scroll = self.scroll.value;
        let rows = items.len().div_ceil(2) as f32;
        let total = rows * cell_h + 14.0;
        self.height = (total - h).max(0.0);
        let at = self.pointer.at.map(|p| [p[0], p[1] + scroll]);
        self.cells.clear();
        let px = (cell_w * paint.scale).round() as u32;
        paint.with_clip([0.0, 0.0, w, h], |paint| {
            for (i, item) in items.iter().enumerate() {
                let x = 10.0 + (i % 2) as f32 * cell_w;
                let y = 8.0 + (i / 2) as f32 * cell_h;
                let frame = [x, y, cell_w - 8.0, cell_h - 8.0];
                self.cells.push((item.id.clone(), frame));
                let seen = [frame[0], frame[1] - scroll, frame[2], frame[3]];
                if seen[1] + seen[3] < 0.0 || seen[1] > h {
                    continue;
                }
                paint.rect(seen, theme.low, RADIUS);
                // A square picture, shown through a frame of another shape.
                if let Some(texture) = shell.icons.borrow_mut().get(&item.id, px) {
                    let part = frame[3] / frame[2];
                    paint.image_part(texture, seen, [0.0, 0.5 - part / 2.0, 1.0, 0.5 + part / 2.0], RADIUS, 1.0);
                }
                let hovered = at.is_some_and(|p| inside(frame, p));
                if hovered {
                    let band = [seen[0], seen[1] + seen[3] - 26.0, seen[2], 26.0];
                    paint.rect(band, theme.surface, 0.0);
                    paint.with_clip(band, |paint| {
                        paint.label(&item.title, Font::mono(14.0), band[0] + 6.0, band[1] + 4.0, theme.text);
                    });
                }
                let on = item.id == current;
                let line = if on { theme.accent } else if hovered { theme.text } else { theme.edge() };
                paint.outline(seen, [0.0; 4], line, if on { 3.0 } else { 1.0 }, RADIUS);
            }
        });
    }
}
