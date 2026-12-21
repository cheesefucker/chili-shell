use std::time::Instant;

use chili_gfx::{Pass, renderer::Renderer};

use super::block::{Block, Edge};
use crate::{
    parts::{self, Part},
    shell::Shell,
    ui::{
        input::{Input, LEFT},
        paint::Paint,
        theme::BAR_WIDTH,
    },
};

/// Where the popups may be: between the insets of the frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Room {
    pub width: f32,
    pub height: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Room {
    pub fn upper(&self, tablet: bool) -> f32 {
        self.top
            + if tablet {
                16.0
            } else if self.height < 820.0 {
                14.0
            } else {
                34.0
            }
    }

    pub fn lower(&self) -> f32 {
        self.height - self.bottom - 14.0
    }
}

/// A popup: a block with a part inside.
struct Popup {
    name: String,
    part: Box<dyn Part>,
    block: Block,
}

impl Popup {
    fn new(shell: &Shell, name: &str, room: &Room) -> Option<Self> {
        let tall = room.lower() - room.upper(shell.tablet());
        let (part, size) = parts::make(shell, name, room.width, tall)?;
        Some(Self {
            name: name.to_owned(),
            part,
            block: Block::new(size, if matches!(name, "news" | "modes") { Edge::Right } else { Edge::Left }),
        })
    }
}

/// The popups of one screen.
pub struct Popups {
    list: Vec<Popup>,
    pub room: Room,
    hovered: bool,
}

impl Popups {
    pub fn new() -> Self {
        Self {
            list: Vec::new(),
            room: Room::default(),
            hovered: false,
        }
    }

    /// Follows what is open; returns whether something moves.
    pub fn update(&mut self, shell: &Shell, screen: &str, dt: f32) -> bool {
        let panels = shell.panels.borrow();
        let here = panels.parts_screen == screen;
        let tablet = shell.tablet();
        for name in panels.parts.iter().filter(|_| here) {
            if !self.list.iter().any(|p| &p.name == name)
                && let Some(popup) = Popup::new(shell, name, &self.room)
            {
                self.list.push(popup);
            }
        }
        let room = self.room;
        let upper = room.upper(tablet);
        let lower = room.lower();
        let end = room.width - shell.thickness() - 24.0;
        let drawer = 475.0_f32.min(room.width - 60.0);
        let modes_tall = parts::modes::height(shell);
        let right = end - drawer;
        let modes_y = upper.max(lower - modes_tall);
        // The news and the modes jump out of their common middle.
        let dock = [right + drawer / 2.0, (upper + lower) / 2.0];
        let mut busy = false;
        for popup in &mut self.list {
            let open = here && panels.part_open(&popup.name);
            let block = &mut popup.block;
            block.area = [room.width, room.height];
            if !panels.beside.contains_key(&popup.name) {
                match popup.name.as_str() {
                    "news" => {
                        block.home = [right, upper];
                        block.source = Some(dock);
                    }
                    "modes" => {
                        block.home = [right, modes_y];
                        block.source = Some(dock);
                    }
                    "wifi" | "bluetooth" => {
                        let tall = block.size[1];
                        block.home = [(right - 160.0 - block.size[0] - 24.0).max(24.0), upper.max(modes_y.min(lower - tall))];
                    }
                    _ => {}
                }
            }
            if let Some(middle) = panels.beside.get(&popup.name) {
                let tall = block.size[1];
                let y = (middle - tall / 2.0)
                    .min(room.lower() - tall)
                    .max(room.upper(tablet))
                    .round();
                block.home = [BAR_WIDTH + 40.0, y];
            }
            if !open && block.started {
                popup.part.close(shell);
            }
            block.set_open(shell, open);
            busy |= block.step(shell, dt);
            // What is inside does nothing more once it leaves.
            if block.started {
                busy |= popup.part.update(shell, dt);
            }
        }
        busy
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.list
            .iter()
            .filter(|p| p.block.started)
            .filter_map(|p| p.part.deadline())
            .min()
    }

    pub fn any(&self) -> bool {
        !self.list.is_empty()
    }

    pub fn open(&self) -> bool {
        self.list.iter().any(|p| p.block.started)
    }

    /// Takes the pointer if it is over a popup.
    pub fn input(&mut self, shell: &Shell, input: Input) -> bool {
        let mut changed = false;
        let mut over = false;
        for popup in self.list.iter_mut().rev() {
            let block = &mut popup.block;
            let rect = block.rect();
            let local = crate::ui::input::offset(input, rect[0], rect[1]);
            block.pointer.feed(local);
            let inside = !over && block.started && block.pointer.over([0.0, 0.0, rect[2], rect[3]]);
            over |= inside;
            if block.hovered != inside {
                block.hovered = inside;
                changed = true;
            }
            if inside {
                if let Input::Press(LEFT) = input {
                    shell.panels.borrow_mut().hold();
                }
                changed |= popup.part.input(shell, local);
            }
        }
        self.hovered = over;
        changed
    }

    /// The newest popup that takes the key has it.
    pub fn key(&mut self, shell: &Shell, key: &crate::ui::input::Key) -> bool {
        self.list
            .iter_mut()
            .rev()
            .filter(|p| p.block.started)
            .any(|p| p.part.key(shell, key))
    }

    pub fn hovered(&self) -> bool {
        self.hovered
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>) {
        for popup in self.list.iter_mut().filter(|p| p.block.gone()) {
            popup.part.free(paint.renderer);
            popup.block.free(paint.renderer);
        }
        self.list.retain(|p| !p.block.gone());
        for popup in &mut self.list {
            let size = popup.block.size;
            let part = &mut popup.part;
            popup
                .block
                .draw(shell, paint, passes, |paint, passes| part.draw(shell, paint, passes, size));
        }
    }

    /// Where the popups take the pointer.
    pub fn input_region(&self) -> Vec<[i32; 4]> {
        self.list
            .iter()
            .filter(|p| p.block.started)
            .map(|p| {
                let r = p.block.rect();
                [r[0] as i32, r[1] as i32 - 10, r[2] as i32 + 10, r[3] as i32 + 10]
            })
            .collect()
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        for popup in &mut self.list {
            popup.part.free(renderer);
            popup.block.free(renderer);
        }
    }
}
