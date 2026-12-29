use std::time::Instant;

use chili_gfx::{Pass, renderer::Renderer, shaders};

use super::{
    badges::{self, Badge},
    block::{Block, Edge},
};
use crate::{
    dash::{Column, kind_of},
    views::wire::{self, Style, Wire},
    parts::{self, Part},
    shell::Shell,
    ui::{
        input::{Fingers, Input, LEFT, Stroke},
        leaf::Leaf,
        motion::{Curve, Spring, Tween},
        paint::{Paint, Uniforms},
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
/// From the bar to the popups it calls.
const BESIDE: f32 = 88.0;

struct Popup {
    name: String,
    part: Box<dyn Part>,
    block: Block,
    /// The part knows of the pointer, and has to hear when it leaves.
    felt: bool,
    /// It is on a page of the dashboard, and can be edited there.
    widget: bool,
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
            } else if matches!(name, "news" | "modes") {
                Edge::Right
            } else {
                match panels.dash.tabs().iter().find_map(|t| t.column_of(name)) {
                    Some(Column::Wide) => Edge::Bottom,
                    Some(Column::Right) => Edge::Right,
                    _ => Edge::Left,
                }
            }
        };
        let mut block = Block::new(size, edge);
        block.retreats = name == "topics";
        block.calm = part.calm();
        if matches!(kind_of(name), "slips" | "paper") {
            block.turns = 0.2;
        }
        Some(Self { name: name.to_owned(), part, block, felt: false, widget: false })
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>) {
        let size = self.block.size;
        let part = &mut self.part;
        let edited = shell.panels.borrow().editing && self.widget;
        let (name, pointer) = (&self.name, self.block.pointer.at.filter(|_| self.block.hovered));
        self.block.draw(shell, paint, passes, |paint, passes| {
            part.draw(shell, paint, passes, size);
            if edited {
                badges::draw(shell, paint, name, size, shell.rounding(), pointer);
            }
        });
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
    screen: String,
    /// Where the blocks of the dashboard stand, by name.
    homes: std::collections::HashMap<String, [f32; 4]>,
    /// The room the blocks may be dropped in.
    floor: [f32; 4],
    grab: Option<Grab>,
    /// The button of the edit mode that went down, and on which widget.
    pressed: Option<(String, Badge)>,
    /// The one that was clicked last hears the keys before the others.
    chosen: String,
    /// The outline of where the block in the hand would land glides from place to place.
    outline: Option<[Spring; 2]>,
    /// The themes of the dashboard are pages.
    leaf: Leaf,
    /// The grid under the blocks, while the dashboard or the drawer is open.
    canvas: Tween,
    tug: Spring,
    /// The hand that pushes the drawer back shrinks its blocks where they stand.
    backing: Spring,
    fingers: Fingers,
    stroke: Option<Taken>,
    /// A press beside the blocks.
    ground: Option<Ground>,
}

/// What two fingers over the popups do. The popup under the pointer tells it.
#[derive(Clone, PartialEq)]
enum Taken {
    /// It is not for the popups: the lists scroll.
    Nothing,
    /// The themes of the dashboard turn.
    Themes,
    /// What a button of the bar has called goes home.
    Shove(String),
    /// The drawer goes back behind its edge.
    Drawer,
    /// The part itself has it.
    Part(String),
}

fn crosses(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// The hand beside the blocks: a click closes them, and a pull to the side turns the themes.
struct Ground {
    from: f32,
    past: f32,
    at: Instant,
    speed: f32,
    turning: bool,
}

/// From one theme to the next: far enough to be out of the screen.
const APART: f32 = 60.0;
/// The themes are wide, and the fingers turn them calmly.
const PITCH: f32 = 460.0;
/// `Easing.OutCubic`.
const OUT_CUBIC: Curve = Curve([0.33, 1.0, 0.68, 1.0]);

/// In the edit mode a block of the dashboard goes with the hand.
struct Grab {
    name: String,
    /// Where the hand went down, and where the block stood then.
    from: [f32; 2],
    base: [f32; 2],
    armed: bool,
}

const GRID: f32 = 16.0;

/// The nearest point of the grid where a block of this size stands inside the room and a cell
/// away from the others: the wanted point itself, or one beside an edge of another block.
fn clear(wanted: [f32; 2], size: [f32; 2], room: [f32; 4], taken: &[[f32; 4]]) -> [f32; 2] {
    let right = room[0] + room[2];
    let bottom = room[1] + room[3];
    let most = [room[0].max(right - size[0]), room[1].max(bottom - size[1])];
    let start = [
        ((wanted[0] / GRID).round() * GRID).clamp(room[0], most[0]),
        ((wanted[1] / GRID).round() * GRID).clamp(room[1], most[1]),
    ];
    if room[2] < size[0] || room[3] < size[1] {
        return start;
    }
    let free = |x: f32, y: f32| {
        taken.iter().all(|b| {
            x + size[0] + GRID <= b[0] || b[0] + b[2] + GRID <= x || y + size[1] + GRID <= b[1] || b[1] + b[3] + GRID <= y
        })
    };
    let mut xs = vec![start[0]];
    let mut ys = vec![start[1]];
    for b in taken {
        xs.push(((b[0] - GRID - size[0]) / GRID).floor() * GRID);
        xs.push(((b[0] + b[2] + GRID) / GRID).ceil() * GRID);
        ys.push(((b[1] - GRID - size[1]) / GRID).floor() * GRID);
        ys.push(((b[1] + b[3] + GRID) / GRID).ceil() * GRID);
    }
    let mut best: Option<([f32; 2], f32)> = None;
    for &x in &xs {
        for &y in &ys {
            let far = (x - wanted[0]).hypot(y - wanted[1]);
            let inside = x >= room[0] && x <= most[0] && y >= room[1] && y <= most[1];
            if inside && best.is_none_or(|b| far < b.1) && free(x, y) {
                best = Some(([x, y], far));
            }
        }
    }
    best.map_or(start, |b| b.0)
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
            screen: String::new(),
            homes: Default::default(),
            floor: [0.0; 4],
            grab: None,
            pressed: None,
            chosen: String::new(),
            outline: None,
            leaf: Leaf::new(0, PITCH),
            canvas: Tween::new(0.0, 0.28, OUT_CUBIC),
            tug: Spring::new(0.0, 520.0, 21.0).precision(0.05),
            backing: Spring::new(0.0, 900.0, 45.0).precision(0.002),
            fingers: Fingers::default(),
            stroke: None,
            ground: None,
        }
    }

    /// The width of the drawer of the right edge.
    pub fn drawer(width: f32) -> f32 {
        475.0_f32.min(width - 60.0)
    }

    /// The dashboard or the drawer is open here: it has the whole screen.
    fn floored(&self, shell: &Shell) -> bool {
        let panels = shell.panels.borrow();
        panels.parts_screen == self.screen && !panels.hovering && (panels.board(&self.screen) || panels.drawer_open())
    }

    /// Turns the themes with the hand, and chooses the one it leaves them at.
    fn turn_to(&mut self, shell: &Shell, page: Option<i32>) {
        if let Some(page) = page {
            let name = shell.panels.borrow().themes().nth(page.max(0) as usize).map(|t| t.id.clone());
            if let Some(name) = name {
                shell.panels.borrow_mut().choose(&name);
            }
        }
    }

    /// Follows what is open; returns whether something moves.
    pub fn update(&mut self, shell: &Shell, screen: &str, dt: f32) -> bool {
        self.screen = screen.to_owned();
        // The next frame after the hand went down it is taken.
        if let Some(grab) = self.grab.as_mut()
            && !grab.armed
            && let Some(at) = self.list.iter().position(|p| p.name == grab.name)
        {
            grab.armed = true;
            // It lies over the others, and what was pressed inside is let go.
            let mut popup = self.list.remove(at);
            popup.part.input(shell, Input::Leave);
            popup.block.carried = Some(grab.base);
            popup.block.tube.fault = 0.5;
            popup.block.tube.waves.tear(0.7, shell.theme.glitches());
            self.list.push(popup);
            shell.panels.borrow_mut().hold();
        }
        if let Some(stroke) = self.fingers.rest() {
            self.follow(shell, stroke);
        }
        let mut busy = false;
        {
            let mut panels = shell.panels.borrow_mut();
            let current = panels.theme_index() as i32;
            self.leaf.first = 0.0;
            self.leaf.last = panels.themes().count() as f32 - 1.0;
            if panels.board(screen) {
                busy |= self.leaf.step(current, dt);
                panels.leaf = self.leaf.value();
            } else {
                self.leaf.jump(current);
                if panels.parts_screen != screen || !self.open() {
                    panels.leaf = current as f32;
                }
            }
        }
        let floored = self.floored(shell);
        let panels = shell.panels.borrow();
        let here = panels.parts_screen == screen;
        let tablet = shell.tablet();
        let board = panels.board(screen);
        let page = self.room.width + APART;
        let leaf = self.leaf.value();
        // How far the page of a block is from the one that is seen, in pages.
        let sheet = |name: &str| {
            let bound = board && !panels.beside.contains_key(name);
            panels.page_of(name).filter(|_| bound).map(|at| at as f32 - leaf)
        };
        let tug = panels.tugged("dashboard", screen);
        self.tug.hold(tug.is_some());
        self.tug.set(tug.unwrap_or(0.0));
        busy |= self.tug.step(dt);
        let pushed_back = panels.pulled("control", screen).filter(|_| here && panels.drawer_open());
        self.backing.set(pushed_back.map_or(0.0, |pull| 0.6 * (1.0 - pull).clamp(0.0, 1.0)));
        busy |= self.backing.step(dt);
        self.canvas.set(match (self.carrying(), floored) {
            (true, _) => 1.0,
            (_, true) => 0.9,
            _ => 0.0,
        });
        busy |= self.canvas.step(dt);
        // Only the themes of the dashboard come with the fingers, the blocks jump out on release.
        let pulled = panels.pulled("dashboard", screen);
        let gather = panels.taken("dashboard", screen).map_or(0.0, |t| 0.4 * t.min(1.0));
        let topics = pulled.map(|_| "topics".to_owned());
        // The page beside the one that is chosen comes with the hand.
        let beside: Vec<String> = panels
            .themes()
            .filter(|_| board)
            .flat_map(|t| t.widgets())
            .filter(|name| panels.exists(name) && sheet(name).is_some_and(|far| far.abs() < 0.98))
            .cloned()
            .collect();
        for name in panels.parts.iter().filter(|_| here).chain(&topics).chain(&beside) {
            if !self.list.iter().any(|p| &p.name == name)
                && let Some(popup) = Popup::new(shell, name, &self.room)
            {
                self.list.push(popup);
            }
        }
        // The sheet of the edit mode lies over the others.
        if let Some(at) = self.list.iter().position(|p| p.name == "sheet").filter(|at| at + 1 < self.list.len()) {
            let sheet = self.list.remove(at);
            self.list.push(sheet);
        }
        let mut lost: Vec<String> = Vec::new();
        let room = self.room;
        let upper = room.upper(tablet);
        let lower = room.lower();
        let end = room.width - shell.thickness() - 24.0;
        let drawer = Self::drawer(room.width);
        let modes_tall = parts::modes::height(shell);
        let right = end - drawer;
        let modes_y = upper.max(lower - modes_tall);
        // The news and the modes jump out of their common middle.
        let dock = [right + drawer / 2.0, (upper + lower) / 2.0];
        // The blocks of the dashboard: the left and the right stacks, and the wide ones under them.
        let mut dash: std::collections::HashMap<String, [f32; 2]> = std::collections::HashMap::new();
        {
            let start = if tablet { 24.0 } else { shell.bar_edge() + 28.0 };
            // The group for the top edge is in the middle, on the lines of the grid.
            let x = if panels.central || pulled.is_some() || start + 929.0 > end {
                (((room.width - 929.0) / 2.0 / GRID).round() * GRID).max(14.0)
            } else {
                start
            };
            let size_of = |name: &str| self.list.iter().find(|p| p.name == name).map(|p| p.block.size);
            let top = upper + 52.0 + 24.0;
            let mut stack = |names: &[String], x: f32, mut y: f32| {
                for name in names {
                    if let Some(size) = size_of(name) {
                        dash.insert(name.clone(), [x, y]);
                        y += size[1] + 24.0;
                    }
                }
                y
            };
            for theme in panels.dash.tabs() {
                let left = stack(&theme.left, x, top);
                let right_end = stack(&theme.right, x + 554.0, top);
                stack(&theme.wide, x, left.max(right_end));
            }
            // The page of the notes is wider than the others, and the list is the narrow one.
            let notes = panels.dash.tabs().iter().any(|t| t.left == ["slips"] && t.right == ["paper"]);
            if notes && let (Some(slips), Some(paper)) = (size_of("slips"), size_of("paper")) {
                let wide = slips[0] + 24.0 + paper[0];
                let x = (((room.width - wide) / 2.0 / GRID).round() * GRID).max(start);
                dash.insert("slips".into(), [x, top]);
                dash.insert("paper".into(), [x + slips[0] + 24.0, top]);
            }
            dash.insert("topics".into(), [x, upper]);
            // The blocks go anywhere inside of the frame, beside the bar, on the lines of the grid.
            let up = |at: f32| (at / GRID).ceil() * GRID;
            let down = |at: f32| (at / GRID).floor() * GRID;
            let left = up(if tablet { shell.thickness() } else { shell.bar_edge() } + 12.0);
            let top = up(room.top + 12.0);
            let floor = [left, top, down(room.width - shell.thickness() - 12.0) - left, down(lower) - top];
            self.floor = floor;
            // Where the hand put them comes first, and the others make room for them.
            for theme in panels.dash.tabs() {
                let names: Vec<&str> = theme.widgets().map(String::as_str).filter(|n| dash.contains_key(*n)).collect();
                let rects: Vec<[f32; 4]> = names.iter().map(|n| {
                    let size = size_of(n).unwrap_or([0.0; 2]);
                    [dash[*n][0], dash[*n][1], size[0], size[1]]
                }).collect();
                let within = |r: &[f32; 4]| r[0] >= 0.0 && r[0] + r[2] <= room.width && r[1] + r[3] <= lower + 2.0;
                let neat = rects.iter().enumerate().all(|(i, r)| within(r) && rects[..i].iter().all(|o| !crosses(*r, *o)));
                let (mut moved, mut rest): (Vec<&str>, Vec<&str>) = names.into_iter().partition(|n| panels.spot(screen, n).is_some());
                // A small one finds a place beside a large one, and not the other way.
                let area = |n: &&str| std::cmp::Reverse(size_of(n).map_or(0, |s| (s[0] * s[1]) as i64));
                moved.sort_by_key(area);
                rest.sort_by_key(area);
                if moved.is_empty() && neat {
                    continue;
                }
                let mut taken = vec![[x, upper, 929.0, 52.0]];
                let mut homes = Vec::new();
                for name in moved.into_iter().chain(rest) {
                    let size = size_of(name).unwrap_or([0.0; 2]);
                    let at = clear(panels.spot(screen, name).unwrap_or(dash[name]), size, floor, &taken);
                    // On a screen too small for all of them the last ones are left out.
                    if taken.iter().any(|t| crosses([at[0], at[1], size[0], size[1]], *t)) || size[1] > floor[3] || size[0] > floor[2] {
                        lost.push(name.to_owned());
                        continue;
                    }
                    homes.push((name.to_owned(), at));
                    taken.push([at[0], at[1], size[0], size[1]]);
                }
                dash.extend(homes);
            }
        }
        self.homes = dash
            .iter()
            .filter_map(|(name, home)| {
                let size = self.list.iter().find(|p| &p.name == name)?.block.size;
                Some((name.clone(), [home[0], home[1], size[0], size[1]]))
            })
            .collect();
        let hub = {
            let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            let theme = panels.current_theme();
            let shown = |name: &str| name == "topics" || theme.has(name);
            for popup in self.list.iter().filter(|p| shown(&p.name)) {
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
        let tug = self.tug.value;
        let backing = self.backing.value;
        let settled = panels.fresh.as_ref().filter(|_| here).and_then(|id| {
            let home = self.homes.get(id)?;
            Some((!lost.contains(id)).then_some([home[0], home[1]]))
        });
        for popup in &mut self.list {
            popup.widget = panels.page_of(&popup.name).is_some() && !panels.beside.contains_key(&popup.name);
            let called = panels.beside.contains_key(&popup.name);
            let far = sheet(&popup.name);
            let mut open = match far {
                Some(far) => far.abs() < 0.98 && panels.exists(&popup.name),
                None => here && panels.part_open(&popup.name),
            };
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
                    "sheet" => {
                        let [wide, tall] = block.size;
                        block.home = [((room.width - wide) / 2.0).round(), (upper + 76.0).min((lower - tall).max(0.0)).round()];
                    }
                    // In the middle of the screen, or beside what it was called from.
                    name if crate::panels::LISTS.contains(&name) => {
                        let [wide, tall] = block.size;
                        let first = if panels.beside.contains_key("modes") { shell.bar_edge() + BESIDE + drawer + 60.0 } else { 24.0 };
                        let last = if panels.drawer_open() { right - 184.0 } else { end };
                        let x = ((room.width - wide) / 2.0).min(last - wide).max(first);
                        block.home = [x.round(), (upper + (lower - upper - tall).max(0.0) / 2.0).round()];
                    }
                    _ => {}
                }
            }
            // The buttons of the bar are low, but what they call stands in the middle of the height.
            if called {
                let tall = block.size[1];
                block.home = [shell.bar_edge() + BESIDE, (upper + (lower - upper - tall).max(0.0) / 2.0).round()];
            }
            // What does not fit on a low screen is left out.
            if !called && (lost.contains(&popup.name) || dash.contains_key(&popup.name) && block.home[1] + block.size[1] > lower + 2.0) {
                open = false;
            }
            let order = panels.group(panels.group_of(&popup.name)).and_then(|all| all.iter().position(|n| *n == popup.name)).unwrap_or(0) as f32;
            let slab = !called && dash.contains_key(&popup.name);
            block.delay = match (called, slab) {
                (true, _) => 0.0,
                (_, true) => order * 0.018,
                _ => order * 0.045,
            };
            block.aside = far.map_or(0.0, |far| far * page);
            block.away = far.map(f32::abs);
            block.sag = if slab { tug } else { 0.0 };
            if !open && block.started {
                popup.part.close(shell);
            }
            block.pulled = pulled.filter(|_| popup.name == "topics");
            block.gather = match popup.name.as_str() {
                "news" | "modes" if !called => backing,
                "topics" => 0.0,
                _ if block.source.is_some() => gather,
                _ => 0.0,
            };
            block.gaze = self.hand;
            block.set_open(shell, open);
            busy |= block.step(shell, dt);
        }
        let landing = self.grab.as_ref().filter(|g| g.armed).and_then(|grab| {
            let held = self.list.iter().find(|p| p.name == grab.name)?.block.carried?;
            Some((self.landing(shell, &grab.name, held), grab.base))
        });
        match landing {
            Some((at, from)) => {
                let outline = self.outline.get_or_insert_with(|| from.map(|v| Spring::new(v, 520.0, 44.0).precision(0.05)));
                for (spring, to) in outline.iter_mut().zip(at) {
                    spring.set(to);
                    busy |= spring.step(dt);
                }
            }
            None => self.outline = None,
        }
        drop(panels);
        // What is inside does nothing more once it leaves.
        for popup in self.list.iter_mut().filter(|p| p.block.started || p.block.pulled.is_some()) {
            busy |= popup.part.update(shell, dt);
        }
        busy |= self.tie(shell);
        if here && board {
            let mut panels = shell.panels.borrow_mut();
            let theme = panels.current_theme();
            let of: Vec<String> = lost.into_iter().filter(|l| theme.has(l)).collect();
            if panels.lost != of {
                panels.lost = of;
            }
            if let Some(at) = settled {
                panels.settle(screen, at);
                busy = true;
            }
        }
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
            .widgets()
            .filter_map(|name| {
                self.list
                    .iter()
                    .find(|p| p.name == *name && p.block.started && p.block.gather == 0.0 && !panels.beside.contains_key(name))
                    .map(|p| (p.name.clone(), [p.block.home[0], p.block.home[1], p.block.size[0], p.block.size[1]]))
            })
            .collect();
        // What is in the hand is tied to nothing until it lands.
        let held = self.grab.as_ref().filter(|g| g.armed).map(|g| g.name.as_str());
        for (from, to) in chain(&blocks) {
            if held != Some(from.as_str()) && held != Some(to.as_str()) {
                wanted.push((from, to, spread));
            }
        }
        if self.backing.value == 0.0 && open("modes") {
            for list in crate::panels::LISTS {
                if open(list) && !panels.beside.contains_key(*list) {
                    wanted.push(("modes".into(), (*list).into(), neat));
                }
            }
        }
        // The hand that pushes the drawer back cuts its wires.
        let whole = self.backing.value == 0.0;
        if whole && self.island.is_some() && open("news") && !panels.beside.contains_key("news") {
            wanted.push(("island".into(), "news".into(), neat));
        }
        if whole && open("news") && open("modes") && !panels.beside.contains_key("news") && !panels.beside.contains_key("modes") {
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
                        wire.leaving = false;
                        wire
                    }
                    None => Wire::new(&from, &to, style),
                }
            })
            .collect();
        // The others go out where they are.
        for mut wire in wires {
            if !wire.gone() {
                wire.leaving = true;
                self.wires.push(wire);
            }
        }
        let seen = self.wires.iter().any(|w| {
            let lit = |name: &str| name.is_empty() || name == "island" || self.list.iter().any(|p| p.name == name && p.block.tube.warm > 0.0);
            lit(&w.from) && lit(&w.to)
        });
        seen && (shell.theme.motion() > 0.0 || self.wires.iter().any(Wire::coming))
    }

    /// Two fingers over the popups; returns whether they are for them.
    pub fn fingers(&mut self, shell: &Shell, delta: Option<[f32; 2]>) -> bool {
        match self.fingers.feed(delta) {
            Some(stroke) => self.follow(shell, stroke),
            None => false,
        }
    }

    /// Two fingers hold something here, also when it has run out from under them.
    pub fn going(&self) -> bool {
        self.stroke.as_ref().is_some_and(|taken| *taken != Taken::Nothing)
    }

    /// Whose a new stroke is. The empty ground belongs to the themes, or to the drawer.
    fn whose(&mut self, shell: &Shell, stroke: Stroke) -> Taken {
        let screen = self.screen.clone();
        let Some(popup) = self.list.iter_mut().rev().find(|p| p.block.hovered) else {
            let panels = shell.panels.borrow();
            return match stroke.upright {
                false if panels.board(&screen) => Taken::Themes,
                false if panels.drawer_open() && panels.parts_screen == screen => Taken::Drawer,
                _ => Taken::Nothing,
            };
        };
        if popup.part.fingers(shell, stroke) {
            return Taken::Part(popup.name.clone());
        }
        let panels = shell.panels.borrow();
        if popup.name == "topics" {
            return Taken::Themes;
        }
        if stroke.upright {
            return Taken::Nothing;
        }
        if panels.beside.contains_key(&popup.name) {
            return Taken::Shove(popup.name.clone());
        }
        if panels.board(&screen) && panels.page_of(&popup.name).is_some() {
            return Taken::Themes;
        }
        if panels.drawer_open() && matches!(popup.name.as_str(), "news" | "modes") {
            return Taken::Drawer;
        }
        Taken::Nothing
    }

    fn follow(&mut self, shell: &Shell, stroke: Stroke) -> bool {
        let fresh = self.stroke.is_none();
        let taken = match self.stroke.take() {
            Some(taken) => taken,
            None => self.whose(shell, stroke),
        };
        match &taken {
            Taken::Nothing => {}
            Taken::Themes => {
                let page = self.leaf.stroke(stroke);
                self.turn_to(shell, page);
            }
            Taken::Drawer => {
                let width = Self::drawer(self.room.width);
                shell.panels.borrow_mut().reel(&self.screen, width, stroke);
            }
            Taken::Shove(name) => {
                if let Some(popup) = self.list.iter_mut().find(|p| &p.name == name) {
                    let far = stroke.far;
                    let by = if far < 0.0 { far * 1.6 } else { 24.0 * (1.0 - (-far / 60.0).exp()) };
                    popup.block.pushed_by = (!stroke.done).then_some(by);
                    if stroke.done && by + stroke.speed * 0.25 < -popup.block.size[0] * 0.3 {
                        shell.panels.borrow_mut().shut(name);
                    }
                }
            }
            Taken::Part(name) => {
                if !fresh && let Some(popup) = self.list.iter_mut().find(|p| &p.name == name) {
                    popup.part.fingers(shell, stroke);
                }
            }
        }
        let ours = taken != Taken::Nothing;
        if !stroke.done {
            self.stroke = Some(taken);
        }
        ours
    }

    /// The hand beside the blocks: a click closes them, and a pull to the side turns the themes,
    /// one to one with the cursor.
    fn beside(&mut self, shell: &Shell, input: Input) {
        let gain = PITCH / (self.room.width + APART);
        let board = shell.panels.borrow().board(&self.screen);
        let Some(ground) = self.ground.as_mut() else {
            return;
        };
        match input {
            Input::Move([x, _]) => {
                let now = Instant::now();
                let dt = now.duration_since(ground.at).as_secs_f32().max(0.001);
                ground.speed += ((x - ground.past) / dt - ground.speed) * 0.5;
                ground.past = x;
                ground.at = now;
                if !ground.turning && board && (x - ground.from).abs() > 12.0 {
                    ground.turning = true;
                    self.leaf.take();
                }
                if ground.turning {
                    self.leaf.pull((x - ground.from) * gain);
                }
            }
            Input::Release(LEFT) | Input::Leave => {
                let still = ground.at.elapsed() > std::time::Duration::from_millis(90);
                let speed = if still { 0.0 } else { ground.speed * gain };
                let turning = ground.turning;
                self.ground = None;
                if turning {
                    let page = self.leaf.drop(speed);
                    self.turn_to(shell, Some(page));
                } else if input != Input::Leave {
                    let mut panels = shell.panels.borrow_mut();
                    // The edit mode is left by its button, or a hand that misses would end it.
                    if panels.sheet.is_some() {
                        panels.close_sheet();
                    } else if !panels.editing {
                        panels.close();
                    }
                }
            }
            _ => {}
        }
    }

    /// Where the block would stand if it was dropped at `at`.
    fn landing(&self, shell: &Shell, name: &str, at: [f32; 2]) -> [f32; 2] {
        let size = self.homes.get(name).map_or([0.0; 2], |r| [r[2], r[3]]);
        let panels = shell.panels.borrow();
        let theme = panels.dash.tabs().iter().find(|t| t.has(name));
        let mut taken: Vec<[f32; 4]> = theme
            .map(|t| t.widgets().filter(|n| *n != name && !panels.lost.contains(n)).filter_map(|n| self.homes.get(n).copied()).collect())
            .unwrap_or_default();
        taken.extend(self.homes.get("topics").copied());
        clear(at, size, self.floor, &taken)
    }

    /// The block in the hand is put down: it lands on the grid away from the others, and they
    /// give way for a moment.
    fn drop_grab(&mut self, shell: &Shell, grab: Grab) {
        let Some(popup) = self.list.iter_mut().find(|p| p.name == grab.name) else { return };
        let Some(held) = popup.block.carried.take() else { return };
        let size = popup.block.size;
        if !popup.block.started || (held[0] - grab.base[0]).hypot(held[1] - grab.base[1]) < 8.0 {
            return;
        }
        popup.block.tube.waves.tear(0.6, shell.theme.glitches());
        let at = self.landing(shell, &grab.name, held);
        shell.panels.borrow_mut().place(&self.screen, &grab.name, at);
        let middle = [at[0] + size[0] / 2.0, at[1] + size[1] / 2.0];
        for other in self.list.iter_mut().filter(|p| p.name != grab.name) {
            other.block.bump(middle, 0.6);
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.list
            .iter()
            .filter(|p| p.block.started)
            .filter_map(|p| p.part.deadline())
            .chain(self.fingers.rest_at())
            .min()
    }

    /// A block is in the hand, and nothing on its way takes the pointer.
    pub fn carrying(&self) -> bool {
        self.grab.as_ref().is_some_and(|g| g.armed)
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
        // What is in the hand goes with it, and nothing under it is touched.
        if let Some(grab) = self.grab.as_mut() {
            match input {
                Input::Move(p) => {
                    if grab.armed {
                        let at = [grab.base[0] + p[0] - grab.from[0], grab.base[1] + p[1] - grab.from[1]];
                        if let Some(popup) = self.list.iter_mut().find(|q| q.name == grab.name) {
                            popup.block.carried = Some(at);
                        }
                        return true;
                    }
                }
                Input::Release(LEFT) | Input::Leave => {
                    let grab = self.grab.take().expect("it is there");
                    if grab.armed {
                        self.drop_grab(shell, grab);
                        return true;
                    }
                }
                _ => {}
            }
        }
        let editing = shell.panels.borrow().editing;
        let mut badge: Option<(String, Badge)> = None;
        let mut over = false;
        let mut taken: Option<Grab> = None;
        for popup in self.list.iter_mut().rev() {
            let block = &mut popup.block;
            let rect = block.rect();
            let local = crate::ui::input::offset(input, rect[0], rect[1]);
            let held = block.pointer.button.is_some();
            block.pointer.feed(local);
            let inside = !over && block.started && block.pointer.over([0.0, 0.0, rect[2], rect[3]]);
            over |= inside;
            if block.hovered != inside {
                block.hovered = inside;
                changed = true;
            }
            // The part is told when the pointer has left it. A button that went down in it keeps it
            // until it is let go, and that presses nothing out here.
            if !inside && popup.felt && block.pointer.button.is_none() {
                popup.felt = false;
                popup.part.input(shell, Input::Leave);
                if held {
                    popup.part.input(shell, Input::Release(LEFT));
                }
                changed = true;
            }
            if inside {
                popup.felt = true;
                if let Input::Press(LEFT) = input {
                    shell.panels.borrow_mut().hold();
                    self.chosen.clone_from(&popup.name);
                }
                // A widget that is edited does nothing itself.
                if editing && popup.widget {
                    changed = true;
                    let under = popup.block.pointer.at.and_then(|p| badges::under(shell, &popup.name, rect[2], p));
                    match (input, under) {
                        (Input::Press(LEFT), Some(under)) => self.pressed = Some((popup.name.clone(), under)),
                        (Input::Press(LEFT), None) => {
                            taken = self.hand.map(|from| Grab { name: popup.name.clone(), from, base: [rect[0], rect[1]], armed: false });
                        }
                        (Input::Release(LEFT), under) => {
                            badge = self.pressed.take().filter(|(name, was)| *name == popup.name && Some(*was) == under);
                        }
                        _ => {}
                    }
                } else {
                    changed |= popup.part.input(shell, local);
                }
            }
        }
        if let Some((name, badge)) = badge {
            badges::run(shell, &name, badge);
        }
        if taken.is_some() {
            self.grab = taken;
        }
        if self.ground.is_some() {
            self.beside(shell, input);
            changed = true;
        } else if let (Input::Press(LEFT), Some([x, _])) = (input, self.hand)
            && !over
            && self.floored(shell)
        {
            self.ground = Some(Ground { from: x, past: x, at: Instant::now(), speed: 0.0, turning: false });
        }
        self.hovered = over;
        changed
    }

    /// The popup that was clicked last has the key, or else the newest one that takes it.
    pub fn key(&mut self, shell: &Shell, key: &crate::ui::input::Key) -> bool {
        let editing = shell.panels.borrow().editing;
        let mut hears: Vec<&mut Popup> = self.list.iter_mut().rev().filter(|p| p.block.started && !(editing && p.widget)).collect();
        // What lies over the others hears first.
        hears.sort_by_key(|p| (p.name != "sheet", p.name != self.chosen));
        hears.into_iter().any(|p| p.part.key(shell, key)) || self.turn_by_key(shell, key)
    }

    /// Escape ends what is written in a popup, before it closes them all.
    pub fn escape(&mut self, shell: &Shell) -> bool {
        self.list.iter_mut().rev().filter(|p| p.block.started).any(|p| p.part.escape(shell))
    }

    /// The arrows and Tab go through the themes.
    fn turn_by_key(&self, shell: &Shell, key: &crate::ui::input::Key) -> bool {
        use crate::ui::input::Keysym;
        let step = match key.sym {
            Keysym::Left | Keysym::ISO_Left_Tab => -1,
            Keysym::Right | Keysym::Tab => 1,
            _ => return false,
        };
        let mut panels = shell.panels.borrow_mut();
        let board = panels.board(&self.screen);
        if board {
            panels.turn(step);
        }
        board
    }

    /// The blocks have the whole screen for themselves.
    pub fn takes_all(&self, shell: &Shell) -> bool {
        self.floored(shell) || self.going() || self.ground.is_some()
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
        if self.canvas.value > 0.0 {
            let area = [self.room.width, self.room.height];
            let mut u = Uniforms::new(self.canvas.value);
            u.vec2(area).vec4(shell.theme.surface).vec4(shell.theme.text_dim);
            paint.effect("grid", shaders::GRID_FRAG, [0.0, 0.0, area[0], area[1]], &mut u, [None; 4]);
        }
        let held = self.grab.as_ref().filter(|g| g.armed).map(|g| g.name.clone());
        for popup in self.list.iter_mut().filter(|p| Some(&p.name) != held.as_ref() && p.name != "sheet") {
            popup.draw(shell, paint, passes);
        }
        // Where what is held would land, and its edges over the whole screen.
        if let Some(grab) = self.grab.as_ref().filter(|g| g.armed)
            && let Some(popup) = self.list.iter().find(|p| p.name == grab.name)
            && let Some(held) = popup.block.carried
        {
            let theme = &shell.theme;
            let size = popup.block.size;
            let at = self.outline.map_or(held, |springs| springs.map(|s| s.value));
            let ghost = [at[0], at[1], size[0], size[1]];
            paint.outline(ghost, crate::ui::theme::alpha(theme.accent, 0.08 * 0.7), crate::ui::theme::alpha(theme.accent, 0.7), 2.0, shell.rounding());
            let line = crate::ui::theme::alpha(theme.accent, 0.25);
            let [w, h] = [self.room.width, self.room.height];
            paint.rect([held[0], 0.0, 1.0, h], line, 0.0);
            paint.rect([held[0] + size[0] - 1.0, 0.0, 1.0, h], line, 0.0);
            paint.rect([0.0, held[1], w, 1.0], line, 0.0);
            paint.rect([0.0, held[1] + size[1] - 1.0, w, 1.0], line, 0.0);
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
                ([shell.bar_edge(), middle, 0.0, 0.0], true, true, 1.0)
            } else {
                let Some(from) = find(&wire.from) else { continue };
                (from.block.seen_rect(), from.block.started, from.block.settled(), from.block.tube.warm)
            };
            let open = from_open && to.block.started;
            let come = wire.come(open, from_settled && to.block.settled());
            let share = from_lit.min(to.block.tube.warm);
            let tone = if to.block.hovered { shell.theme.accent } else { shell.theme.text_dim };
            let route = wire::path(from_rect, to.block.seen_rect(), wire.style);
            wire::draw(shell, paint, &route, tone, share * come, self.hand);
        }
        if let Some(sheet) = self.list.iter_mut().find(|p| p.name == "sheet") {
            sheet.draw(shell, paint, passes);
        }
        // What is in the hand is over everything.
        if let Some(popup) = held.and_then(|name| self.list.iter_mut().find(|p| p.name == name)) {
            popup.draw(shell, paint, passes);
        }
    }

    /// Where the popups take the pointer.
    pub fn input_region(&self, shell: &Shell) -> Vec<[i32; 4]> {
        if self.takes_all(shell) {
            return vec![[0, 0, self.room.width as i32, self.room.height as i32]];
        }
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
