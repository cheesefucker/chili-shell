//! The levels at the right edge: the volume and the brightness, shown when they change, when the
//! pointer rests on the edge, and beside an open drawer.

use std::time::{Duration, Instant};

use chili_gfx::{Pass, renderer::Renderer};
use chili_ipc::Request;

use crate::{
    panels::CARDS,
    shell::Shell,
    system::audio::Ask,
    ui::{
        input::{Fingers, Input, LEFT, Stroke, inside},
        marks::{Marks, Plate},
        motion::{Spring, crisp},
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS},
        tube::Tube,
    },
};

const HANDLE: f32 = 26.0;
const COLUMN: f32 = 46.0;
const SPACING: f32 = 8.0;
/// So much farther from the edge the pointer opens them where it would go over the edge to another
/// computer: the space beside the windows, and nothing of the windows.
const BEFORE: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Volume,
    Brightness,
}

struct Column {
    kind: Kind,
    mark: Spring,
    grab: Spring,
    /// What the hand asked, until the system answers.
    asked: Option<(f32, Instant)>,
}

impl Column {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            mark: Spring::new(0.0, 400.0, 36.0).precision(0.0005),
            grab: Spring::new(0.0, 260.0, 20.0),
            asked: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Handle,
    Field(usize),
    Icon(usize),
}

/// What two fingers over the island do.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Taken {
    Nothing,
    /// The drawer comes out of the edge, or goes back.
    Drawer,
    /// A level goes on from where it was; the way is short beside the island.
    Column { index: usize, from: f32, way: f32 },
}

/// The hand on the handle: a click opens the drawer, and a pull takes it out.
struct Handle {
    from: f32,
    /// It was open when it was taken.
    back: bool,
    /// Taken beside the handle, at the edge or at the rim of the island: only a pull counts.
    bare: bool,
    moved: bool,
    past: f32,
    at: Instant,
    speed: f32,
}

pub struct Levels {
    tube: Tube,
    out: Spring,
    give: Spring,
    shift: Spring,
    columns: [Column; 2],
    hovered: bool,
    over: bool,
    flash_until: Option<Instant>,
    leave_at: Option<Instant>,
    ready_at: Instant,
    seen: Option<(String, f32, bool, Option<u8>)>,
    at: Option<[f32; 2]>,
    held: Option<usize>,
    handle: Option<Handle>,
    fingers: Fingers,
    stroke: Option<Taken>,
    strain: f32,
    sent_brightness: Option<u8>,
    island: [f32; 4],
    field_height: f32,
    area: [f32; 2],
    margin: f32,
    /// Another computer stands behind this edge.
    pub passes: bool,
}

pub fn volume_icon(volume: f32, muted: bool) -> &'static str {
    if muted {
        "volume_off"
    } else if volume < 0.01 {
        "volume_mute"
    } else if volume < 0.5 {
        "volume_down"
    } else {
        "volume_up"
    }
}

impl Levels {
    pub fn new() -> Self {
        Self {
            tube: Tube::new(),
            out: Spring::new(0.0, 420.0, 38.0),
            give: Spring::new(0.0, 520.0, 13.0).precision(0.05),
            shift: Spring::new(0.0, 420.0, 40.0).precision(0.05),
            columns: [Column::new(Kind::Volume), Column::new(Kind::Brightness)],
            hovered: false,
            over: false,
            flash_until: None,
            leave_at: None,
            ready_at: Instant::now() + Duration::from_millis(1500),
            seen: None,
            at: None,
            held: None,
            handle: None,
            fingers: Fingers::default(),
            stroke: None,
            strain: 0.0,
            sent_brightness: None,
            island: [0.0; 4],
            field_height: 0.0,
            area: [0.0; 2],
            margin: 0.0,
            passes: false,
        }
    }

    fn shown_columns(&self, shell: &Shell) -> Vec<usize> {
        let mut shown = Vec::new();
        if shell.audio.sink.is_some() {
            shown.push(0);
        }
        if shell.state.brightness.is_some() {
            shown.push(1);
        }
        shown
    }

    fn level(&self, shell: &Shell, kind: Kind) -> (f32, bool) {
        match kind {
            Kind::Volume => shell
                .audio
                .sink
                .as_ref()
                .map_or((0.0, false), |s| (s.volume.max(0.0), s.muted)),
            Kind::Brightness => (shell.state.brightness.unwrap_or(0) as f32 / 100.0, false),
        }
    }

    fn drawn(shell: &Shell, screen: &str) -> bool {
        let panels = shell.panels.borrow();
        panels.drawer_open() && panels.parts_screen == screen
    }

    fn pulled(shell: &Shell, screen: &str) -> Option<f32> {
        shell.panels.borrow().pulled("control", screen).filter(|_| !shell.tablet())
    }

    fn open(&self, shell: &Shell, screen: &str) -> bool {
        self.hovered
            || self.flash_until.is_some()
            || self.held.is_some()
            || self.going()
            || Self::drawn(shell, screen)
            || Self::pulled(shell, screen).is_some()
    }

    fn holds(&self, index: usize) -> bool {
        self.held == Some(index) || matches!(self.stroke, Some(Taken::Column { index: i, .. }) if i == index)
    }

    /// Two fingers hold something here, also when it has run out from under them.
    pub fn going(&self) -> bool {
        self.stroke.is_some_and(|taken| taken != Taken::Nothing)
    }

    /// Two fingers over the island: to the side they pull the drawer, up and down they are for
    /// the levels. Returns whether they are for it.
    pub fn fingers(&mut self, shell: &Shell, screen: &str, delta: Option<[f32; 2]>) -> bool {
        match self.fingers.feed(delta) {
            Some(stroke) => self.follow(shell, screen, stroke),
            None => false,
        }
    }

    fn whose(&self, shell: &Shell, stroke: Stroke) -> Taken {
        if !stroke.upright {
            return if shell.tablet() { Taken::Nothing } else { Taken::Drawer };
        }
        let Some(p) = self.at else {
            return Taken::Nothing;
        };
        if let Some(Hit::Field(index)) = self.hit(shell, p) {
            return Taken::Column { index, from: self.columns[index].mark.value, way: self.field_height / 1.3 };
        }
        // Beside the island they are for the sound.
        if p[0] >= self.island[0] + self.island[2] && shell.audio.sink.is_some() {
            return Taken::Column { index: 0, from: self.columns[0].mark.value, way: 300.0 };
        }
        Taken::Nothing
    }

    fn follow(&mut self, shell: &Shell, screen: &str, stroke: Stroke) -> bool {
        let taken = self.stroke.take().unwrap_or_else(|| self.whose(shell, stroke));
        match taken {
            Taken::Nothing => {}
            Taken::Drawer => {
                let width = super::popups::Popups::drawer(self.area[0]);
                shell.panels.borrow_mut().reel(screen, width, stroke);
            }
            Taken::Column { index, from, way } => self.ask(shell, index, from - stroke.far / way.max(1.0)),
        }
        if !stroke.done {
            self.stroke = Some(taken);
        }
        taken != Taken::Nothing
    }

    /// The hand has let the handle go.
    fn drop_handle(&mut self, shell: &Shell, screen: &str) {
        let Some(handle) = self.handle.take() else {
            return;
        };
        let mut panels = shell.panels.borrow_mut();
        if handle.moved {
            let still = handle.at.elapsed() > Duration::from_millis(90);
            panels.let_go(handle.back, if still { 0.0 } else { -handle.speed });
        } else if handle.bare {
            // A click there means nothing.
        } else if handle.back {
            panels.close();
        } else {
            panels.show_group("control", screen);
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        [self.flash_until, self.leave_at, self.fingers.rest_at(), (Instant::now() < self.ready_at).then_some(self.ready_at)]
            .into_iter()
            .flatten()
            .min()
    }

    pub fn update(&mut self, shell: &Shell, screen: &str, area: [f32; 2], insets: [f32; 2], dt: f32) -> bool {
        if let Some(stroke) = self.fingers.rest() {
            self.follow(shell, screen, stroke);
        }
        let now = Instant::now();
        let focused = shell.hypr.focused().map_or(true, |m| m.name == screen);
        let sink = shell.audio.sink.as_ref();
        let seen = (
            sink.map(|s| s.name.clone()).unwrap_or_default(),
            sink.map_or(-1.0, |s| (s.volume * 100.0).round()),
            sink.is_some_and(|s| s.muted),
            shell.state.brightness,
        );
        if let Some(before) = &self.seen
            && *before != seen
        {
            if before.0 != seen.0 {
                self.ready_at = now + Duration::from_millis(1500);
            } else if now >= self.ready_at && focused && !shell.state.locked {
                self.flash_until = Some(now + Duration::from_millis(1600));
            }
        }
        self.seen = Some(seen);
        // The cards of a tablet have levels of their own.
        if shell.tablet() && {
            let open = &shell.panels.borrow().open;
            open == "settings" || CARDS.contains(&open.as_str())
        } {
            self.flash_until = None;
        }
        if self.flash_until.is_some_and(|t| now >= t) {
            self.flash_until = None;
        }
        if self.leave_at.is_some_and(|t| now >= t) {
            self.leave_at = None;
            self.hovered = false;
        }
        let drawn = Self::drawn(shell, screen);
        let open = self.open(shell, screen);
        self.area = area;
        self.margin = shell.thickness() + 14.0;
        let shown = self.shown_columns(shell);
        let width = HANDLE + shown.len() as f32 * COLUMN + shown.len().saturating_sub(1) as f32 * SPACING + 12.0;
        let height = 400.0_f32.min(area[1] - insets[0] - insets[1] - 40.0);
        let far = super::popups::Popups::drawer(area[0]) + 34.0;
        let pulled = Self::pulled(shell, screen);
        self.out.set(if open { 1.0 } else { 0.0 });
        // Beside the drawer it appears and goes where it stands, and does not run through it.
        if self.out.value < 0.02 && pulled.is_none() {
            self.shift.hold(false);
            self.shift.jump(if drawn { far } else { 0.0 });
        }
        self.shift.set(match pulled {
            Some(pulled) => pulled * far,
            None if drawn => far,
            None if open => 0.0,
            None => self.shift.target,
        });
        self.shift.hold(pulled.is_some());
        self.give.hold(self.held.is_some());
        self.give.set(if self.held.is_some() { self.strain } else { 0.0 });
        let mut busy = self.out.step(dt) | self.shift.step(dt) | self.give.step(dt);
        let beside = (self.shift.value / far).clamp(0.0, 1.0);
        let run = (width + self.margin + 20.0) * (1.0 - beside) + 48.0 * beside;
        self.island = [
            crisp(area[0] - self.margin - width - self.shift.value + (1.0 - self.out.value) * run, self.out.moving() || self.shift.moving()),
            crisp((insets[0] + area[1] - insets[1] - height) / 2.0 + self.give.value, self.give.moving()),
            width,
            height,
        ];
        self.field_height = ((height - 24.0 - 32.0 - 42.0) / 2.0).floor() * 2.0;
        for i in 0..2 {
            let kind = self.columns[i].kind;
            let (level, _) = self.level(shell, kind);
            let held = self.holds(i);
            let column = &mut self.columns[i];
            if column.asked.is_some_and(|(_, t)| !held && now.duration_since(t) > Duration::from_millis(800)) {
                column.asked = None;
            }
            column.mark.hold(held);
            column.mark.set(column.asked.map_or(level.min(1.0), |(a, _)| a));
            column.grab.set(if held { 1.0 } else { 0.0 });
            busy |= column.mark.step(dt) | column.grab.step(dt);
        }
        self.tube.warm = (self.out.value * 1.2).clamp(0.0, 1.0);
        self.tube.place = [self.island[0], self.island[1]];
        self.tube.moving = self.out.moving() || self.shift.moving() || self.give.moving();
        busy |= self.tube.step(dt, &shell.theme);
        busy || self.out.value > 0.001
    }

    fn hit(&self, shell: &Shell, p: [f32; 2]) -> Option<Hit> {
        let [x, y, w, h] = self.island;
        if !inside(self.island, p) {
            return None;
        }
        let local = [p[0] - x, p[1] - y];
        if local[0] < HANDLE {
            return Some(Hit::Handle);
        }
        let shown = self.shown_columns(shell);
        for (n, &i) in shown.iter().enumerate() {
            let cx = HANDLE + n as f32 * (COLUMN + SPACING);
            if local[0] >= cx && local[0] < cx + COLUMN {
                if local[1] >= 12.0 + 32.0 && local[1] < 12.0 + 32.0 + self.field_height {
                    return Some(Hit::Field(i));
                }
                if local[1] >= h - 12.0 - 34.0 && local[1] < h - 12.0 {
                    return Some(Hit::Icon(i));
                }
            }
        }
        let _ = w;
        None
    }

    fn edge(&self, shell: &Shell, p: [f32; 2]) -> bool {
        p[0] >= self.area[0] - self.hot(shell)
    }

    /// How wide the edge is that opens them.
    fn hot(&self, shell: &Shell) -> f32 {
        let before = if self.passes && !shell.tablet() { BEFORE } else { 0.0 };
        shell.thickness().max(2.0) + before
    }

    /// The pointer belongs to the levels.
    pub fn hovered(&self) -> bool {
        self.over || self.held.is_some() || self.handle.is_some() || self.going()
    }

    fn part(&mut self, i: usize, y: f32) -> f32 {
        let top = self.island[1] + 12.0 + 32.0;
        let local = y - top;
        let over = if local < 0.0 { local } else { (local - self.field_height).max(0.0) };
        self.strain = over.signum() * 22.0 * (1.0 - (-over.abs() / 90.0).exp());
        let _ = i;
        (1.0 - local / self.field_height).clamp(0.0, 1.0)
    }

    fn ask(&mut self, shell: &Shell, i: usize, part: f32) {
        let part = part.clamp(0.0, 1.0);
        self.columns[i].asked = Some((part, Instant::now()));
        match self.columns[i].kind {
            Kind::Volume => {
                if let Some(sink) = &shell.audio.sink {
                    if sink.muted {
                        let _ = shell.sound.send(Ask::Mute { sink: true, name: sink.name.clone(), muted: false });
                    }
                    let _ = shell.sound.send(Ask::Volume {
                        sink: true,
                        name: sink.name.clone(),
                        channels: sink.channels.0,
                        volume: part,
                    });
                }
            }
            Kind::Brightness => {
                let percent = ((part * 100.0).round() as u8).max(1);
                if self.sent_brightness != Some(percent) {
                    self.sent_brightness = Some(percent);
                    shell.ask(Request::Brightness { percent });
                }
            }
        }
    }

    fn pick(&mut self, shell: &Shell, i: usize) {
        match self.columns[i].kind {
            Kind::Volume => {
                if let Some(sink) = &shell.audio.sink {
                    let _ = shell.sound.send(Ask::Mute { sink: true, name: sink.name.clone(), muted: !sink.muted });
                }
            }
            Kind::Brightness => {}
        }
    }

    pub fn input(&mut self, shell: &Shell, screen: &str, input: Input) -> bool {
        match input {
            Input::Move(p) => self.at = Some(p),
            Input::Leave => self.at = None,
            _ => {}
        }
        let open = self.out.value > 0.01 && self.open(shell, screen);
        let hit = self.at.filter(|_| open).and_then(|p| self.hit(shell, p));
        let on_edge = self.at.is_some_and(|p| self.edge(shell, p)) && !Self::drawn(shell, screen);
        let was = self.over;
        self.over = hit.is_some() || (on_edge && self.hovered) || (self.at.is_some_and(|p| inside(self.island, p)) && open);
        if on_edge && !self.hovered {
            self.hovered = true;
        }
        if self.over || self.held.is_some() || self.handle.is_some() {
            self.leave_at = None;
        } else if self.hovered && self.leave_at.is_none() {
            self.leave_at = Some(Instant::now() + Duration::from_millis(400));
        }
        let mut changed = was != self.over;
        match input {
            Input::Press(LEFT) => match hit {
                Some(Hit::Field(i)) => {
                    self.held = Some(i);
                    let part = self.part(i, self.at.map_or(0.0, |p| p[1]));
                    self.ask(shell, i, part);
                    changed = true;
                }
                Some(Hit::Icon(i)) => {
                    self.pick(shell, i);
                    changed = true;
                }
                Some(Hit::Handle) => {
                    let x = self.at.map_or(0.0, |p| p[0]);
                    let back = Self::drawn(shell, screen);
                    self.handle = Some(Handle { from: x, back, bare: false, moved: false, past: x, at: Instant::now(), speed: 0.0 });
                    changed = true;
                }
                None if (on_edge || self.over) && !shell.tablet() => {
                    let x = self.at.map_or(0.0, |p| p[0]);
                    let back = Self::drawn(shell, screen);
                    self.handle = Some(Handle { from: x, back, bare: true, moved: false, past: x, at: Instant::now(), speed: 0.0 });
                    changed = true;
                }
                None => {}
            },
            Input::Move(p) => {
                if let Some(handle) = self.handle.as_mut() {
                    let now = Instant::now();
                    let dt = now.duration_since(handle.at).as_secs_f32().max(0.001);
                    handle.speed += ((p[0] - handle.past) / dt - handle.speed) * 0.5;
                    handle.past = p[0];
                    handle.at = now;
                    handle.moved |= (p[0] - handle.from).abs() > 4.0 && !shell.tablet();
                    if handle.moved {
                        let far = super::popups::Popups::drawer(self.area[0]) + 34.0;
                        let from = if handle.back { 1.0 } else { 0.0 };
                        shell.panels.borrow_mut().drag("control", screen, from - (p[0] - handle.from) / far);
                    }
                    changed = true;
                }
                if let Some(i) = self.held {
                    let part = self.part(i, p[1]);
                    self.ask(shell, i, part);
                    changed = true;
                }
            }
            Input::Release(LEFT) => {
                if self.handle.is_some() {
                    self.drop_handle(shell, screen);
                    // The hand has gone far from the edge with it.
                    self.hovered &= self.over || on_edge;
                    changed = true;
                }
                if self.held.take().is_some() {
                    self.strain = 0.0;
                    changed = true;
                }
            }
            Input::Scroll { dy, fingers: false } => {
                if let Some(Hit::Field(i)) = hit {
                    let target = self.columns[i].mark.target;
                    self.ask(shell, i, target + if dy < 0.0 { 0.03 } else { -0.03 });
                    changed = true;
                }
            }
            _ => {}
        }
        changed
    }

    /// The island, while the drawer stands beside it: an end of the wire to the news.
    pub fn island(&self) -> Option<([f32; 4], bool)> {
        (self.shift.target > 0.0 && self.out.value > 0.5).then(|| (self.island, !self.tube.moving))
    }

    pub fn draw(&mut self, shell: &Shell, screen: &str, paint: &mut Paint, passes: &mut Vec<Pass>) {
        if self.out.value <= 0.001 && !self.open(shell, screen) {
            return;
        }
        let shown = self.shown_columns(shell);
        let theme = &shell.theme;
        let drawn = Self::drawn(shell, screen);
        let at = self.at.map(|p| [p[0] - self.island[0], p[1] - self.island[1]]);
        let hit = self.at.and_then(|p| self.hit(shell, p));
        let bright = self.over;
        let [_, _, w, h] = self.island;
        let field_height = self.field_height;
        let levels: Vec<(usize, f32, bool, f32, f32)> = shown
            .iter()
            .map(|&i| {
                let (level, off) = self.level(shell, self.columns[i].kind);
                let _ = level;
                (i, self.columns[i].mark.value.clamp(0.0, 1.0), off, self.columns[i].grab.value, level)
            })
            .collect();
        let _ = at;
        self.tube.draw(paint, passes, theme, &shell.look, self.island, |paint, _| {
            Plate {
                bright,
                ..Plate::default()
            }
            .draw(paint, theme, shell.look.drift, [0.0, 0.0, w, h]);
            let handle_hover = hit == Some(Hit::Handle);
            if handle_hover {
                paint.rect([6.0, (h - 64.0) / 2.0, 18.0, 64.0], theme.hover(), RADIUS);
            }
            paint.centered(
                if drawn { "chevron_right" } else { "chevron_left" },
                Font::icons(20.0),
                [3.0, 0.0, 22.0, h],
                if handle_hover { theme.text } else { theme.dull() },
            );
            for (n, (i, mark, off, grab, level)) in levels.into_iter().enumerate() {
                let x = HANDLE + n as f32 * (COLUMN + SPACING);
                let ink = if off { theme.text_dim } else { theme.text };
                paint.centered(
                    &format!("{}", (mark * 100.0).round() as i32),
                    Font::mono(LETTERS),
                    [x, 12.0, COLUMN, 26.0],
                    ink,
                );
                Marks::new(theme, "level_up").fill(ink).draw(
                    paint,
                    [x, 12.0 + 32.0, COLUMN, field_height],
                    |u| {
                        u.float(mark).float(grab).float(shell.look.time);
                    },
                );
                let icon_rect = [x + (COLUMN - 34.0) / 2.0, h - 12.0 - 34.0, 34.0, 34.0];
                if hit == Some(Hit::Icon(i)) {
                    paint.rect(icon_rect, theme.hover(), RADIUS);
                }
                let icon = match i {
                    0 => volume_icon(level, off),
                    _ => "light_mode",
                };
                paint.centered(icon, Font::icons(20.0), icon_rect, if off { theme.error } else { theme.text });
            }
        });
    }

    pub fn input_region(&self, shell: &Shell, screen: &str) -> Vec<[i32; 4]> {
        let mut region = Vec::new();
        if self.passes && !Self::drawn(shell, screen) {
            let hot = self.hot(shell).ceil();
            region.push([(self.area[0] - hot) as i32, 0, hot as i32, self.area[1] as i32]);
        }
        let open = self.open(shell, screen);
        if open && self.out.value > 0.01 {
            let [x, y, w, h] = self.island;
            region.push([(x - 4.0) as i32, y as i32, (w + 8.0) as i32, h as i32]);
        }
        if self.hovered && !Self::drawn(shell, screen) {
            let edge = shell.thickness().max(2.0);
            region.push([
                (self.area[0] - self.margin - 4.0) as i32,
                0,
                (self.margin + 4.0 - edge) as i32 + edge as i32,
                self.area[1] as i32,
            ]);
        }
        if self.held.is_some() || self.handle.is_some() || self.going() {
            region.push([0, 0, self.area[0] as i32, self.area[1] as i32]);
        }
        region
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        self.tube.free(renderer);
    }
}
