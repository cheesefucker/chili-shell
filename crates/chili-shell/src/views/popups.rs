use std::time::Instant;

use chili_gfx::{Pass, renderer::Renderer};

use super::block::{Block, Edge};
use crate::{
    views::wire::{self, Style, Wire},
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
        let edge = {
            let panels = shell.panels.borrow();
            if panels.beside.contains_key(name) {
                Edge::Left
            } else if name == "topics" {
                Edge::Top
            } else if crate::panels::THEMES.iter().any(|t| t.left.contains(&name)) {
                Edge::Left
            } else if crate::panels::THEMES.iter().any(|t| t.wide.contains(&name)) {
                Edge::Bottom
            } else if crate::panels::THEMES.iter().any(|t| t.right.contains(&name)) || matches!(name, "news" | "modes") {
                Edge::Right
            } else {
                Edge::Left
            }
        };
        Some(Self {
            name: name.to_owned(),
            part,
            block: Block::new(size, edge),
        })
    }
}

/// The popups of one screen.
pub struct Popups {
    list: Vec<Popup>,
    pub room: Room,
    hovered: bool,
    wires: Vec<Wire>,
    /// The middles of the buttons of the bar that called the popups beside them.
    leashes: std::collections::HashMap<String, f32>,
    /// The island of the levels beside the drawer, and whether it stands still.
    pub island: Option<([f32; 4], bool)>,
    /// The pointer, as a light for the wires.
    hand: Option<[f32; 2]>,
}

/// The blocks of the theme, each tied to the nearest one already hung, from the first one on.
fn chain(blocks: &[(String, [f32; 4])]) -> Vec<(String, String)> {
    let apart = |a: [f32; 4], b: [f32; 4]| {
        let dx = (a[0] - b[0] - b[2]).max(b[0] - a[0] - a[2]).max(0.0);
        let dy = (a[1] - b[1] - b[3]).max(b[1] - a[1] - a[3]).max(0.0);
        let cx = a[0] + a[2] / 2.0 - b[0] - b[2] / 2.0;
        let cy = a[1] + a[3] / 2.0 - b[1] - b[3] / 2.0;
        (dx * dx + dy * dy).sqrt() + 0.01 * (cx * cx + cy * cy).sqrt()
    };
    let mut hung: Vec<&(String, [f32; 4])> = blocks.iter().take(1).collect();
    let mut rest: Vec<&(String, [f32; 4])> = blocks.iter().skip(1).collect();
    let mut pairs = Vec::new();
    while !rest.is_empty() {
        let mut best: Option<(usize, usize, f32)> = None;
        for (i, from) in hung.iter().enumerate() {
            for (j, to) in rest.iter().enumerate() {
                let far = apart(from.1, to.1);
                if best.is_none_or(|b| far < b.2) {
                    best = Some((i, j, far));
                }
            }
        }
        let (i, j, _) = best.expect("there is a rest");
        pairs.push((hung[i].0.clone(), rest[j].0.clone()));
        hung.push(rest.remove(j));
    }
    pairs
}

impl Popups {
    pub fn new() -> Self {
        Self {
            list: Vec::new(),
            room: Room::default(),
            hovered: false,
            wires: Vec::new(),
            leashes: Default::default(),
            island: None,
            hand: None,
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
        // The blocks of the dashboard: the left and the right stacks, and the wide ones under them.
        let mut dash: std::collections::HashMap<String, [f32; 2]> = std::collections::HashMap::new();
        {
            let theme = ();
            let start = if tablet { 24.0 } else { BAR_WIDTH + 28.0 };
            let x = if start + 929.0 > end { 14.0_f32.max((room.width - 929.0) / 2.0) } else { start };
            let size_of = |name: &str| self.list.iter().find(|p| p.name == name).map(|p| p.block.size);
            let top = upper + 52.0 + 24.0;
            let mut stack = |names: &[&str], x: f32, mut y: f32| {
                for name in names {
                    if let Some(size) = size_of(name) {
                        dash.insert((*name).to_owned(), [x, y]);
                        y += size[1] + 24.0;
                    }
                }
                y
            };
            let _ = theme;
            for theme in crate::panels::THEMES {
                let left = stack(theme.left, x, top);
                let right_end = stack(theme.right, x + 554.0, top);
                stack(theme.wide, x, left.max(right_end));
            }
            dash.insert("topics".into(), [x, upper]);
        }
        let hub = {
            let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            for popup in self.list.iter().filter(|p| p.name != "topics") {
                if let Some(home) = dash.get(&popup.name) {
                    bounds = [
                        bounds[0].min(home[0]),
                        bounds[1].min(home[1]),
                        bounds[2].max(home[0] + popup.block.size[0]),
                        bounds[3].max(home[1] + popup.block.size[1]),
                    ];
                }
            }
            if bounds[2] > bounds[0] {
                [(bounds[0] + bounds[2]) / 2.0, (bounds[1] + bounds[3]) / 2.0]
            } else {
                [room.width / 2.0, room.height / 2.0]
            }
        };
        let mut busy = false;
        for popup in &mut self.list {
            let open = here && panels.part_open(&popup.name);
            let block = &mut popup.block;
            block.area = [room.width, room.height];
            if !panels.beside.contains_key(&popup.name)
                && let Some(home) = dash.get(&popup.name)
            {
                block.home = *home;
                block.source = (popup.name != "topics").then_some(hub);
            } else if !panels.beside.contains_key(&popup.name) {
                match popup.name.as_str() {
                    "news" => {
                        block.home = [right, upper];
                        block.source = Some(dock);
                    }
                    "modes" => {
                        block.home = [right, modes_y];
                        block.source = Some(dock);
                    }
                    "wifi" | "bluetooth" | "models" | "wallpapers" | "effects" => {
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
        busy |= self.tie(shell);
        busy
    }

    /// Which wires there are now; returns whether one of them is seen and moves.
    fn tie(&mut self, shell: &Shell) -> bool {
        let panels = shell.panels.borrow();
        let open = |name: &str| self.list.iter().any(|p| p.name == name && p.block.started);
        let spread = Style { spread: true, ..Style::default() };
        let neat = Style { spread: true, neat: true, ..Style::default() };
        let mut wanted: Vec<(String, String, Style)> = Vec::new();
        let theme = panels.current_theme();
        let blocks: Vec<(String, [f32; 4])> = theme
            .left
            .iter()
            .chain(theme.right)
            .chain(theme.wide)
            .filter_map(|name| {
                self.list
                    .iter()
                    .find(|p| p.name == *name && p.block.started && !panels.beside.contains_key(*name))
                    .map(|p| (p.name.clone(), [p.block.home[0], p.block.home[1], p.block.size[0], p.block.size[1]]))
            })
            .collect();
        for (from, to) in chain(&blocks) {
            wanted.push((from, to, spread));
        }
        if open("modes") {
            for list in crate::panels::LISTS {
                if open(list) && !panels.beside.contains_key(*list) {
                    wanted.push(("modes".into(), (*list).into(), neat));
                }
            }
        }
        if self.island.is_some() && open("news") && !panels.beside.contains_key("news") {
            wanted.push(("island".into(), "news".into(), neat));
        }
        if open("news") && open("modes") && !panels.beside.contains_key("news") && !panels.beside.contains_key("modes") {
            wanted.push(("news".into(), "modes".into(), neat));
        }
        for (name, middle) in &panels.beside {
            self.leashes.insert(name.clone(), *middle);
        }
        // A leash holds until its popup is gone.
        self.leashes.retain(|name, _| self.list.iter().any(|p| &p.name == name && !p.block.gone()));
        for name in self.leashes.keys() {
            wanted.push((String::new(), name.clone(), Style { leash: true, ..Style::default() }));
        }
        let mut wires = std::mem::take(&mut self.wires);
        self.wires = wanted
            .into_iter()
            .map(|(from, to, style)| {
                match wires.iter().position(|w| w.from == from && w.to == to) {
                    Some(at) => {
                        let mut wire = wires.swap_remove(at);
                        wire.style = style;
                        wire
                    }
                    None => Wire::new(&from, &to, style),
                }
            })
            .collect();
        let seen = self.wires.iter().any(|w| {
            let lit = |name: &str| name.is_empty() || name == "island" || self.list.iter().any(|p| p.name == name && p.block.tube.warm > 0.0);
            lit(&w.from) && lit(&w.to)
        });
        seen && (shell.theme.motion() || self.wires.iter().any(Wire::coming))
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
        match input {
            Input::Move(p) => {
                self.hand = Some(p);
                // The light on the wires follows it.
                changed |= !self.wires.is_empty();
            }
            Input::Leave => {
                changed |= self.hand.take().is_some() && !self.wires.is_empty();
            }
            _ => {}
        }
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
        for wire in &mut self.wires {
            let find = |name: &str| self.list.iter().find(|p| p.name == name);
            let Some(to) = find(&wire.to) else { continue };
            let island = self.island;
            let (from_rect, from_open, from_settled, from_lit) = if wire.from == "island" {
                let Some((rect, settled)) = island else { continue };
                (rect, true, settled, 1.0)
            } else if wire.from.is_empty() {
                let middle = self.leashes.get(&wire.to).copied().unwrap_or(0.0);
                ([BAR_WIDTH, middle, 0.0, 0.0], true, true, 1.0)
            } else {
                let Some(from) = find(&wire.from) else { continue };
                (from.block.rect(), from.block.started, from.block.settled(), from.block.tube.warm)
            };
            let open = from_open && to.block.started;
            let come = wire.come(open, from_settled && to.block.settled());
            let share = from_lit.min(to.block.tube.warm);
            let tone = if to.block.hovered { shell.theme.accent } else { shell.theme.text_dim };
            let route = wire::path(from_rect, to.block.rect(), wire.style);
            wire::draw(shell, paint, &route, tone, share * come, self.hand);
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
