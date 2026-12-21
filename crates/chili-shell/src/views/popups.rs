use std::time::Instant;

use chili_gfx::{Pass, renderer::Renderer};

use crate::{
    parts::{self, Part},
    shell::Shell,
    ui::{
        input::{Input, LEFT, Pointer},
        marks::Plate,
        motion::{LINEAR, Spring, Tween},
        paint::Paint,
        theme::BAR_WIDTH,
        tube::Tube,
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

/// A block that floats over the windows, on a screen of its own.
struct Popup {
    name: String,
    part: Box<dyn Part>,
    size: [f32; 2],
    home: [f32; 2],
    /// Where it was when it began to leave.
    last: [f32; 2],
    across: Spring,
    down: Spring,
    warm: Tween,
    tube: Tube,
    started: bool,
    leaving: bool,
    pointer: Pointer,
    hovered: bool,
}

impl Popup {
    fn new(shell: &Shell, name: &str, room: &Room) -> Option<Self> {
        let tall = room.lower() - room.upper(shell.tablet());
        let (part, size) = parts::make(shell, name, room.width, tall)?;
        Some(Self {
            name: name.to_owned(),
            part,
            size,
            home: [0.0; 2],
            last: [0.0; 2],
            across: Spring::new(0.0, 420.0, 40.0).precision(0.05),
            down: Spring::new(0.0, 420.0, 40.0).precision(0.05),
            warm: Tween::new(0.0, 0.18, LINEAR),
            tube: Tube::new(),
            started: false,
            leaving: false,
            pointer: Pointer::default(),
            hovered: false,
        })
    }

    /// Where it comes from and where it goes: from behind the bar.
    fn off(&self) -> [f32; 2] {
        [BAR_WIDTH - self.size[0], self.last[1]]
    }

    fn rect(&self) -> [f32; 4] {
        [self.across.value, self.down.value, self.size[0], self.size[1]]
    }

    fn appear(&mut self, shell: &Shell) {
        if self.tube.warm < 0.1 {
            self.last = self.home;
            let off = self.off();
            self.across.jump((off[0] + self.home[0]) / 2.0);
            self.down.jump((off[1] + self.home[1]) / 2.0);
        }
        self.started = true;
        self.leaving = false;
        self.tube.fault = 0.7;
        self.light(0.18);
        self.tube.waves.tear(0.9, shell.theme.glitches());
    }

    fn leave(&mut self) {
        if !self.started {
            return;
        }
        self.last = [self.across.target, self.down.target];
        self.started = false;
        self.leaving = true;
        self.light(0.12);
    }

    fn light(&mut self, duration: f32) {
        self.warm.duration = duration;
        self.warm.jump(self.tube.warm);
        self.warm.set(if self.started { 1.0 } else { 0.0 });
    }

    fn gone(&self) -> bool {
        !self.started && self.tube.warm <= 0.0 && !self.warm.moving()
    }

    fn step(&mut self, shell: &Shell, dt: f32) -> bool {
        let goal = if self.started || self.leaving {
            self.home
        } else {
            self.off()
        };
        self.across.set(goal[0]);
        self.down.set(goal[1]);
        let mut busy = self.across.step(dt);
        busy |= self.down.step(dt);
        busy |= self.warm.step(dt);
        self.tube.warm = self.warm.value;
        self.tube.place = [self.across.value, self.down.value];
        self.tube.moving = self.across.moving() || self.down.moving();
        busy |= self.tube.step(dt, &shell.theme);
        // What is inside does nothing more once it leaves.
        if self.started {
            busy |= self.part.update(shell, dt);
        }
        busy || self.tube.alive() && self.tube.warm > 0.0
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
        let mut busy = false;
        for popup in &mut self.list {
            let open = here && panels.part_open(&popup.name);
            if let Some(middle) = panels.beside.get(&popup.name) {
                let tall = popup.size[1];
                let y = (middle - tall / 2.0)
                    .min(room.lower() - tall)
                    .max(room.upper(tablet))
                    .round();
                popup.home = [BAR_WIDTH + 40.0, y];
            }
            if open && !popup.started {
                popup.appear(shell);
            } else if !open && popup.started {
                popup.part.close(shell);
                popup.leave();
            }
            busy |= popup.step(shell, dt);
        }
        busy
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.list
            .iter()
            .filter(|p| p.started)
            .filter_map(|p| p.part.deadline())
            .min()
    }

    pub fn any(&self) -> bool {
        !self.list.is_empty()
    }

    pub fn open(&self) -> bool {
        self.list.iter().any(|p| p.started)
    }

    /// Takes the pointer if it is over a popup.
    pub fn input(&mut self, shell: &Shell, input: Input) -> bool {
        let mut changed = false;
        let mut over = false;
        for popup in self.list.iter_mut().rev() {
            let rect = popup.rect();
            let local = crate::ui::input::offset(input, rect[0], rect[1]);
            popup.pointer.feed(local);
            let inside = !over && popup.started && popup.pointer.over([0.0, 0.0, rect[2], rect[3]]);
            over |= inside;
            if popup.hovered != inside {
                popup.hovered = inside;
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
            .filter(|p| p.started)
            .any(|p| p.part.key(shell, key))
    }

    pub fn hovered(&self) -> bool {
        self.hovered
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>) {
        for popup in self.list.iter_mut().filter(|p| p.gone()) {
            popup.part.free(paint.renderer);
            popup.tube.free(paint.renderer);
        }
        self.list.retain(|p| !p.gone());
        for popup in &mut self.list {
            let rect = popup.rect();
            let size = popup.size;
            let part = &mut popup.part;
            let bright = popup.hovered;
            popup
                .tube
                .draw(paint, passes, &shell.theme, &shell.look, rect, |paint, passes| {
                    Plate {
                        bright,
                        ..Plate::default()
                    }
                    .draw(paint, &shell.theme, shell.look.drift, [0.0, 0.0, size[0], size[1]]);
                    part.draw(shell, paint, passes, size);
                });
        }
    }

    /// Where the popups take the pointer.
    pub fn input_region(&self) -> Vec<[i32; 4]> {
        self.list
            .iter()
            .filter(|p| p.started)
            .map(|p| {
                let r = p.rect();
                [r[0] as i32, r[1] as i32 - 10, r[2] as i32 + 10, r[3] as i32 + 10]
            })
            .collect()
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        for popup in &mut self.list {
            popup.part.free(renderer);
            popup.tube.free(renderer);
        }
    }
}
