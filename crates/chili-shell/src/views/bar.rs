use crate::{
    shell::Shell,
    system::hyprland,
    ui::{
        input::{Fingers, Input, LEFT, Lean, Pointer, Stroke},
        marks::{Plate, charge},
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{BAR_WIDTH, Color, CORNER, RADIUS},
    },
};

const CELL: f32 = 30.0;
const OPEN: f32 = 40.0;
const MAP: f32 = 30.0;
const GAP: f32 = 2.0;

#[derive(Debug, Clone, PartialEq)]
enum Hit {
    Overview,
    Workspace(i64),
    Clock,
    Layout,
    Network,
    Bluetooth,
    Battery,
    Profile(&'static str),
    Tray(String),
    Unfold,
}

/// A button of a column.
struct Small {
    icon: String,
    note: String,
    lit: bool,
    tone: Color,
    height: f32,
    hit: Hit,
}

/// The left bar, made of islands: workspaces, the tray that unfolds, the state of the system and
/// the clock.
pub struct Bar {
    pointer: Pointer,
    hits: Vec<(Hit, [f32; 4])>,
    glance: Lean,
    clock: Lean,
    head: Spring,
    tail: Spring,
    last: i64,
    lengths: Vec<Spring>,
    leans: Vec<Lean>,
    turn: f32,
    fingers: Fingers,
    /// The island of the workspaces.
    spaces: [f32; 4],
    /// The light goes with two fingers: the workspace it began on, where it is, and the one
    /// that was asked for last.
    ride: Option<(i64, f32, i64)>,
    screen: String,
    /// The tray is out.
    unfolded: bool,
    unfold: Spring,
    fold_at: Option<std::time::Instant>,
    /// The menu of an icon was out.
    menu: bool,
    tray_rect: [f32; 4],
}

impl Bar {
    pub fn new(screen: &str) -> Self {
        Self {
            pointer: Pointer::default(),
            hits: Vec::new(),
            glance: Lean::default(),
            clock: Lean::default(),
            head: Spring::new(0.0, 190.0, 17.0).precision(0.05),
            tail: Spring::new(OPEN, 190.0, 17.0).precision(0.05),
            last: 1,
            lengths: Vec::new(),
            leans: Vec::new(),
            turn: 0.0,
            fingers: Fingers::default(),
            spaces: [0.0; 4],
            ride: None,
            screen: screen.to_owned(),
            unfolded: false,
            unfold: Spring::new(0.0, 260.0, 26.0),
            fold_at: None,
            menu: false,
            tray_rect: [0.0; 4],
        }
    }

    pub fn deadline(&self) -> Option<std::time::Instant> {
        [self.fold_at, self.fingers.rest_at()].into_iter().flatten().min()
    }

    /// The light goes with the fingers, and the workspaces with the light.
    fn ride(&mut self, shell: &Shell, stroke: Stroke) {
        if stroke.done || !stroke.upright {
            self.ride = None;
            return;
        }
        let first = Self::first(shell, &self.screen);
        let last = first + Self::count(shell) as i64 - 1;
        let active = Self::active(shell, &self.screen);
        let (from, _, asked) = self.ride.unwrap_or((active, active as f32, active));
        let at = (from as f32 + stroke.far / 45.0).clamp(first as f32, last as f32);
        let next = at.round() as i64;
        if next != asked {
            hyprland::run(hyprland::Do::Workspace(next));
        }
        self.ride = Some((from, at, next));
    }

    /// It stands still, and the bar goes under it.
    pub fn pointer_moved(&mut self, at: [f32; 2]) {
        self.pointer.feed(Input::Move(at));
    }

    fn count(shell: &Shell) -> usize {
        shell.config.bar.workspaces.max(1) as usize
    }

    fn active(shell: &Shell, screen: &str) -> i64 {
        shell.hypr.monitor(screen).map_or(1, |m| m.workspace)
    }

    fn first(shell: &Shell, screen: &str) -> i64 {
        let n = Self::count(shell) as i64;
        (Self::active(shell, screen).max(1) - 1) / n * n + 1
    }

    fn length_of(shell: &Shell, screen: &str, id: i64) -> f32 {
        if id == Self::active(shell, screen) {
            OPEN + if shell.hypr.windows_of(id).is_empty() { 0.0 } else { MAP }
        } else {
            CELL
        }
    }

    pub fn step(&mut self, shell: &Shell, screen: &str, dt: f32) -> bool {
        let n = Self::count(shell);
        let active = Self::active(shell, screen);
        let first = Self::first(shell, screen);
        if active != self.last {
            let down = active > self.last;
            self.last = active;
            self.head.stiffness = if down { 200.0 } else { 420.0 };
            self.head.damping = if down { 20.0 } else { 30.0 };
            self.tail.stiffness = if down { 420.0 } else { 200.0 };
            self.tail.damping = if down { 30.0 } else { 20.0 };
        }
        if let Some(stroke) = self.fingers.rest() {
            self.ride(shell, stroke);
        }
        let start = (self.ride.map_or(active as f32, |r| r.1) - first as f32) * (CELL + GAP);
        self.head.set(start);
        self.head.hold(self.ride.is_some());
        self.tail.set(start + Self::length_of(shell, screen, active));
        if self.lengths.len() != n {
            self.lengths = (0..n)
                .map(|i| {
                    let length = Self::length_of(shell, screen, first + i as i64);
                    Spring::new(length, 240.0, 20.0).precision(0.05)
                })
                .collect();
            self.leans = vec![Lean::default(); n];
        }
        let mut moving = self.head.step(dt) | self.tail.step(dt);
        for (i, length) in self.lengths.iter_mut().enumerate() {
            length.set(Self::length_of(shell, screen, first + i as i64));
            moving |= length.step(dt);
        }
        for lean in &mut self.leans {
            moving |= lean.step(dt);
        }
        moving |= self.fold(shell);
        self.unfold.stiffness = if self.unfolded { 260.0 } else { 420.0 };
        self.unfold.damping = if self.unfolded { 26.0 } else { 38.0 };
        self.unfold.set(if self.unfolded { 1.0 } else { 0.0 });
        moving |= self.unfold.step(dt);
        moving |= self.glance.step(dt);
        moving |= self.clock.step(dt);
        moving
    }

    /// The tray folds soon after the pointer leaves it, and with the menu of its icon if that is
    /// out. Returns whether it has just begun to.
    fn fold(&mut self, shell: &Shell) -> bool {
        let menu = shell.tray_menu.borrow().open;
        let had_menu = std::mem::replace(&mut self.menu, menu);
        if !self.unfolded || menu || self.on_tray() {
            self.fold_at = None;
            return false;
        }
        let now = std::time::Instant::now();
        let at = *self.fold_at.get_or_insert(now + std::time::Duration::from_millis(150));
        if had_menu || now >= at {
            self.fold_at = None;
            self.unfolded = false;
            return true;
        }
        false
    }

    fn on_tray(&self) -> bool {
        self.pointer.at.is_some_and(|p| crate::ui::input::inside(self.tray_rect, p))
    }

    /// Nothing is pressed any more, and nothing was clicked.
    pub fn let_go(&mut self) {
        self.pointer.feed(Input::Release(LEFT));
        self.glance.press(false);
        self.clock.press(false);
        for lean in &mut self.leans {
            lean.press(false);
        }
    }

    fn workspaces_height(&self) -> f32 {
        let column: f32 = self.lengths.iter().map(|l| l.value).sum::<f32>()
            + GAP * self.lengths.len().saturating_sub(1) as f32;
        column + 8.0
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, height: f32, screen: &str) {
        self.hits.clear();
        let theme = &shell.theme;
        let drift = shell.look.drift;
        let quiet = Plate::quiet();

        // The upper column: the glance and the workspaces.
        let mut y = 20.0;
        quiet.draw(paint, theme, drift, [10.0, y, 52.0, 44.0]);
        let overview = [0.0, 0.0, BAR_WIDTH, y + 4.0 + 36.0];
        self.small(
            shell,
            paint,
            [0.0, y + 4.0, BAR_WIDTH, 36.0],
            "select_window",
            "",
            false,
            self.pointer.over(overview),
            self.glance.value(),
            theme.dull(),
        );
        self.hits.push((Hit::Overview, overview));
        y += 44.0 + 12.0;
        let spaces_top = y;
        self.draw_workspaces(shell, paint, spaces_top, screen);
        let upper_bottom = spaces_top + self.workspaces_height();
        self.spaces = [0.0, spaces_top, BAR_WIDTH, self.workspaces_height()];

        // The lower islands, from the bottom.
        let clock_h = 92.0;
        let clock_y = height - 20.0 - clock_h;
        let lean = self.clock.value();
        let clock_rect = [0.0, clock_y, BAR_WIDTH, clock_h];
        let hovered = self.pointer.over(clock_rect);
        Plate {
            bright: hovered,
            ..quiet
        }
        .draw(paint, theme, drift, [10.0 + lean, clock_y, 52.0, clock_h]);
        let digits = Font {
            bold: true,
            ..Font::mono(32.0)
        };
        let now = shell.now;
        self.digits(paint, &now.hours(), digits, 18.0 + lean, clock_y + 6.0, 40.0, theme.text);
        self.digits(paint, &now.minutes(), digits, 18.0 + lean, clock_y + 46.0, 40.0, theme.accent);
        self.hits.push((Hit::Clock, clock_rect));

        let system = &shell.system;
        let mut items = Vec::new();
        if shell.hypr.several {
            items.push(Small {
                icon: String::new(),
                note: shell.hypr.layout.clone(),
                lit: false,
                tone: theme.dull(),
                height: 36.0,
                hit: Hit::Layout,
            });
        }
        items.push(Small {
            icon: system.network_icon().into(),
            note: String::new(),
            lit: false,
            tone: theme.dull(),
            height: 36.0,
            hit: Hit::Network,
        });
        if system.bluetooth.is_some() {
            items.push(Small {
                icon: system.bluetooth_icon().into(),
                note: String::new(),
                lit: false,
                tone: theme.dull(),
                height: 36.0,
                hit: Hit::Bluetooth,
            });
        }
        if let Some(battery) = &system.battery {
            items.push(Small {
                icon: system.battery_icon(),
                note: battery.percent.to_string(),
                lit: false,
                tone: if system.battery_low() {
                    theme.error
                } else {
                    theme.dull()
                },
                height: 48.0,
                hit: Hit::Battery,
            });
        }
        let system_top = self.column(shell, paint, &items, clock_y - 12.0);

        let mut lower_top = system_top;
        if !system.profiles.is_empty() {
            let mut profiles = Vec::new();
            for (name, icon) in [
                ("power-saver", "energy_savings_leaf"),
                ("balanced", "speed"),
                ("performance", "bolt"),
            ] {
                if system.profiles.iter().any(|p| p == name) {
                    profiles.push(Small {
                        icon: icon.into(),
                        note: String::new(),
                        lit: system.profile == name,
                        tone: theme.dull(),
                        height: 36.0,
                        hit: Hit::Profile(name),
                    });
                }
            }
            lower_top = self.column(shell, paint, &profiles, system_top - 12.0);
        }

        // The tray unfolds above the arrow, its icons come up from behind it.
        let items: Vec<&crate::system::tray::TrayItem> = shell.tray.iter().filter(|i| i.status != "Passive").collect();
        if !items.is_empty() {
            let arrow_y = lower_top - 12.0 - 36.0;
            let arrow = [0.0, arrow_y, BAR_WIDTH, 36.0];
            let room = arrow_y - 12.0 - upper_bottom - 24.0;
            let unit = (room / (36.0 * items.len() as f32)).clamp(0.6, 1.0);
            let row = 36.0 * unit;
            let column = row * items.len() as f32;
            let shown = (((column + 6.0) * self.unfold.value.max(0.0)) / 2.0).round() * 2.0;
            let top = arrow_y - shown;
            self.tray_rect = [0.0, top, BAR_WIDTH, shown + 36.0];
            lower_top = top;
            quiet.draw(paint, theme, drift, [10.0, top, 52.0, shown + 36.0]);
            let hovered = self.pointer.over(arrow);
            self.small(
                shell,
                paint,
                arrow,
                if self.unfolded { "expand_more" } else { "expand_less" },
                "",
                false,
                hovered,
                0.0,
                theme.dull(),
            );
            self.hits.push((Hit::Unfold, arrow));
            if shown > 0.5 {
                let px = (44.0 * paint.scale).round() as u32;
                paint.with_clip([0.0, top, BAR_WIDTH, shown], |paint| {
                    for (i, item) in items.iter().enumerate() {
                        let y = arrow_y - 6.0 - column + i as f32 * row;
                        let rect = [0.0, y, BAR_WIDTH, row];
                        let over = self.pointer.over(rect) && y + row > top;
                        if over {
                            paint.rect([14.0, y + 2.0, 44.0, row - 4.0], theme.hover(), RADIUS);
                        }
                        let texture = match &item.pixmap {
                            Some(picture) => shell.icons.borrow_mut().put(
                                paint.renderer,
                                &format!("tray:{}:{}", item.key, picture.pixels.len()),
                                picture,
                            ),
                            None => shell.icons.borrow_mut().get_or_any(&item.icon, px),
                        };
                        let size = 22.0 * unit.max(0.8);
                        let icon = [BAR_WIDTH / 2.0 - size / 2.0, y + (row - size) / 2.0, size, size];
                        if let Some(texture) = texture {
                            crate::ui::marks::Marks::new(theme, "stamp")
                                .dot(1.0)
                                .ink(if over { theme.text } else { theme.dull() })
                                .texture(1, texture)
                                .draw(paint, icon, |_| {});
                        }
                        self.hits.push((Hit::Tray(item.key.clone()), rect));
                    }
                });
            }
        } else {
            self.tray_rect = [0.0; 4];
        }

        // A quiet island takes the rest of the room: it lies low, with a thin dim edge.
        let from = upper_bottom + 12.0;
        let filler_y = (from / 2.0).round() * 2.0;
        let filler_h = (((lower_top - 12.0 - from) / 2.0).round() * 2.0).max(0.0);
        if filler_h > 36.0 {
            Plate {
                raised: false,
                ..quiet
            }
            .draw(paint, theme, drift, [10.0, filler_y, 52.0, filler_h]);
        }
    }

    /// A quiet island of buttons that ends at `bottom`; returns its top.
    fn column(&mut self, shell: &Shell, paint: &mut Paint, items: &[Small], bottom: f32) -> f32 {
        let height: f32 = items.iter().map(|i| i.height).sum::<f32>() + 8.0;
        let top = bottom - height;
        Plate::quiet().draw(paint, &shell.theme, shell.look.drift, [10.0, top, 52.0, height]);
        let mut y = top + 4.0;
        for item in items {
            let rect = [0.0, y, BAR_WIDTH, item.height];
            let hovered = self.pointer.over(rect);
            let lean = if self.pointer.pressed(rect) { -2.0 } else { 0.0 };
            self.small(
                shell, paint, rect, &item.icon, &item.note, item.lit, hovered, lean, item.tone,
            );
            self.hits.push((item.hit.clone(), rect));
            y += item.height;
        }
        top
    }

    fn draw_workspaces(&mut self, shell: &Shell, paint: &mut Paint, top: f32, screen: &str) {
        let theme = &shell.theme;
        let drift = shell.look.drift;
        let height = self.workspaces_height();
        Plate::quiet().draw(paint, theme, drift, [10.0, top, 52.0, height]);
        let column_y = top + 4.0;
        let thin = (self.head.velocity.abs() * 0.006).round().min(5.0) * 2.0;
        let charge_y = column_y + ((self.head.value.min(self.tail.value - 18.0)) / 2.0).round() * 2.0;
        let charge_h = (((self.tail.value - self.head.value).max(18.0)) / 2.0).round() * 2.0;
        charge(paint, theme, drift, [14.0 + thin / 2.0, charge_y, 44.0 - thin, charge_h], 10.0);

        let first = Self::first(shell, screen);
        let active = Self::active(shell, screen);
        let monitor = shell.hypr.monitor(screen).cloned().unwrap_or_default();
        let mut y = column_y;
        for i in 0..self.lengths.len() {
            let workspace = first + i as i64;
            let length = self.lengths[i].value;
            let current = workspace == active;
            let rect = [0.0, y, BAR_WIDTH, length];
            let hovered = self.pointer.over(rect);
            self.leans[i].press(self.pointer.pressed(rect));
            let lean = self.leans[i].value();
            let windows = shell.hypr.windows_of(workspace);
            let newest = windows.iter().map(|w| w.focus).min().unwrap_or(999);
            let clip = [0.0, y, BAR_WIDTH, length];
            paint.with_clip(clip, |paint| {
                if hovered && !current {
                    paint.rect([14.0 + lean, y, 44.0, length], theme.hover(), 10.0);
                }
                if !current {
                    let color = if hovered || !windows.is_empty() {
                        theme.text
                    } else {
                        theme.dull()
                    };
                    let layout = paint.layout(&workspace.to_string(), Font::mono(14.0), None);
                    paint.draw_layout(&layout, 18.0 + lean, y + (CELL - layout.height) / 2.0, color);
                }
                if !current && windows.is_empty() {
                    let color = if hovered { theme.text_dim } else { theme.low };
                    paint.rect([32.0 + lean, y + 14.0, 22.0, 2.0], color, 0.0);
                }
                let count = windows.len().max(1) as f32;
                for (index, window) in windows.iter().enumerate() {
                    let share = if monitor.width > 0 {
                        let sw = monitor.width as f32;
                        let sh = monitor.height as f32;
                        let left = ((window.at[0] - monitor.x) as f32 / sw).clamp(0.0, 0.9);
                        let top = ((window.at[1] - monitor.y) as f32 / sh).clamp(0.0, 0.9);
                        [
                            left,
                            top,
                            (1.0 - left).min(window.size[0] as f32 / sw),
                            (1.0 - top).min(window.size[1] as f32 / sh),
                        ]
                    } else {
                        [index as f32 / count, 0.0, 1.0 / count, 1.0]
                    };
                    // One more than the map, for the gaps between windows.
                    let map = if current { [35.0, 23.0] } else { [23.0, 17.0] };
                    let west = (share[0] * map[0]).round();
                    let north = (share[1] * map[1]).round();
                    let w = (((share[0] + share[2]) * map[0]).round() - west - 1.0).max(2.0);
                    let h = (((share[1] + share[3]) * map[1]).round() - north - 1.0).max(2.0);
                    let x = if current { 19.0 } else { 32.0 } + west + lean;
                    let wy = y + if current { OPEN - 2.0 } else { 7.0 } + north;
                    let is_newest = window.focus == newest;
                    let color: Color = if current {
                        if is_newest {
                            theme.text
                        } else {
                            crate::ui::theme::alpha(theme.text, 0.4)
                        }
                    } else if hovered {
                        theme.text
                    } else if is_newest {
                        theme.accent
                    } else {
                        theme.text_dim
                    };
                    // What floats is seen over the rest.
                    if window.floating {
                        paint.outline([x, wy, w, h], color, theme.surface, 1.0, 0.0);
                    } else {
                        paint.rect([x, wy, w, h], color, 0.0);
                    }
                }
            });
            self.hits.push((Hit::Workspace(workspace), rect));
            y += length + GAP;
        }
        let digits = Font {
            bold: true,
            ..Font::mono(28.0)
        };
        self.digits(
            paint,
            &active.to_string(),
            digits,
            28.0,
            column_y + (self.head.value / 2.0).round() * 2.0,
            OPEN,
            theme.text,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn digits(&self, paint: &mut Paint, text: &str, font: Font, x: f32, y: f32, height: f32, color: Color) {
        let layout = paint.layout(text, font, None);
        paint.draw_layout(&layout, x, y + (height - layout.height) / 2.0, color);
    }

    #[allow(clippy::too_many_arguments)]
    fn small(
        &self,
        shell: &Shell,
        paint: &mut Paint,
        rect: [f32; 4],
        icon: &str,
        note: &str,
        lit: bool,
        hovered: bool,
        lean: f32,
        tone: Color,
    ) {
        let theme = &shell.theme;
        let [x, y, w, h] = rect;
        let plate = [x + 14.0 + lean, y + 2.0, 44.0, h - 4.0];
        if lit {
            charge(paint, theme, shell.look.drift, plate, RADIUS);
        } else if hovered {
            paint.rect(plate, theme.hover(), RADIUS);
        }
        let ink = if hovered || lit { theme.text } else { tone };
        let icon_layout = (!icon.is_empty()).then(|| paint.layout(icon, Font::icons(22.0), None));
        let note_layout = (!note.is_empty()).then(|| {
            paint.layout(
                &note.to_uppercase(),
                Font::mono(if icon.is_empty() { 16.0 } else { 12.0 }),
                None,
            )
        });
        let total = icon_layout.as_ref().map_or(0.0, |l| l.height)
            + note_layout.as_ref().map_or(0.0, |l| l.height);
        let mut cy = y + (h - total) / 2.0;
        let mid = x + w / 2.0 + lean;
        if let Some(layout) = icon_layout {
            paint.draw_layout(&layout, mid - layout.width / 2.0, cy, ink);
            cy += layout.height;
        }
        if let Some(layout) = note_layout {
            paint.draw_layout(&layout, mid - layout.width / 2.0, cy, ink);
        }
        let _ = CORNER;
    }

    /// Takes the pointer, in the coordinates of the bar; returns whether anything changed.
    pub fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        let hit = self
            .pointer
            .at
            .and_then(|p| self.hits.iter().find(|(_, r)| crate::ui::input::inside(*r, p)))
            .map(|(hit, _)| hit.clone());
        let middle = self
            .pointer
            .at
            .and_then(|p| self.hits.iter().find(|(_, r)| crate::ui::input::inside(*r, p)))
            .map_or(0.0, |(_, r)| r[1] + r[3] / 2.0);
        let screen = self.screen.clone();
        let call = |name: &str| {
            shell
                .panels
                .borrow_mut()
                .call(name, middle, &screen);
        };
        shell.tray_menu.borrow_mut().bar_hovered = self.on_tray();
        if let Input::Move(_) = input {
            match &hit {
                Some(Hit::Unfold) => self.unfolded = true,
                Some(Hit::Tray(key)) => {
                    if shell.tray.iter().any(|i| &i.key == key && i.menu.is_some()) {
                        shell.tray_menu.borrow_mut().want = Some((key.clone(), middle, self.screen.clone()));
                    }
                }
                _ => {}
            }
        }
        match input {
            Input::Press(_) => {
                match hit {
                    Some(Hit::Overview) => self.glance.press(true),
                    Some(Hit::Clock) => self.clock.press(true),
                    _ => {}
                }
            }
            Input::Release(button) => {
                self.let_go();
                if let Some(Hit::Tray(key)) = &hit {
                    let item = shell.tray.iter().find(|i| &i.key == key);
                    let menu = item.is_some_and(|i| i.menu.is_some());
                    let only_menu = item.is_some_and(|i| i.only_menu);
                    let ask = &shell.trays;
                    if button == crate::ui::input::MIDDLE {
                        let _ = ask.send(crate::system::tray::Ask::Secondary(key.clone(), 0, 0));
                    } else if menu && (button == crate::ui::input::RIGHT || only_menu) {
                        shell.tray_menu.borrow_mut().want = Some((key.clone(), middle, self.screen.clone()));
                    } else {
                        let _ = ask.send(crate::system::tray::Ask::Activate(key.clone(), 0, 0));
                    }
                    return true;
                }
                if button == LEFT {
                    match hit {
                        Some(Hit::Workspace(id)) => hyprland::run(hyprland::Do::Workspace(id)),
                        Some(Hit::Layout) => hyprland::next_layout(&shell.hypr.keyboard),
                        Some(Hit::Profile(name)) => {
                            crate::system::status::set_profile(&shell.runtime, name.to_owned());
                        }
                        Some(Hit::Clock) => call("clock"),
                        Some(Hit::Network) => call("wifi"),
                        Some(Hit::Bluetooth) => call("bluetooth"),
                        Some(Hit::Battery) => call("modes"),
                        Some(Hit::Overview) => {
                            let screen = shell.focused_screen();
                            shell.panels.borrow_mut().toggle("overview", &screen, shell.tablet());
                        }
                        _ => {}
                    }
                } else if button == crate::ui::input::RIGHT && hit == Some(Hit::Clock) {
                    shell.panels.borrow_mut().tidy();
                }
            }
            Input::Fingers(delta) => {
                // They keep the light while they go, also when it runs out from under them.
                if self.ride.is_none() && !self.pointer.over(self.spaces) {
                    self.fingers = Fingers::default();
                    return false;
                }
                if let Some(stroke) = self.fingers.feed(delta) {
                    self.ride(shell, stroke);
                }
            }
            Input::Scroll { dy, fingers } => {
                // Two fingers are not a wheel.
                if fingers {
                    return false;
                }
                if let Some(Hit::Workspace(_)) = hit {
                    self.turn += dy;
                    if self.turn.abs() >= 1.0 {
                        let next = Self::active(shell, &self.screen) + self.turn.signum() as i64;
                        self.turn = 0.0;
                        if next >= 1 {
                            hyprland::run(hyprland::Do::Workspace(next));
                        }
                    }
                }
            }
            _ => {}
        }
        true
    }
}
