//! A row of tiles that rises from the bottom: the power menu, where what closes programs is
//! pressed twice, and what a pen is good for.

use std::time::{Duration, Instant};

use chili_gfx::{Pass, renderer::Renderer};
use chili_ipc::Request;

use crate::{
    shell::Shell,
    system::{apps, hyprland},
    ui::{
        input::{Input, Key, Keysym, LEFT, inside},
        marks::Plate,
        motion::{Spring, crisp},
        paint::Paint,
        tile::Tile,
        tube::Tube,
    },
};

type Action = (&'static str, &'static str, &'static str);

const POWER: [Action; 6] = [
    ("lock", "lock", "Lock"),
    ("sleep", "bedtime", "Sleep"),
    ("server", "dns", "Server"),
    ("logout", "logout", "Log out"),
    ("reboot", "restart_alt", "Restart"),
    ("poweroff", "power_settings_new", "Off"),
];
/// Notes and drawing on the screen, and how the pen works.
const PEN: [Action; 5] = [
    ("note", "stylus_note", "Note"),
    ("draw", "draw", "Draw"),
    ("region", "ink_selection", "Region"),
    ("only", "stylus", "Only pen"),
    ("settings", "tune", "Settings"),
];
const TILE: f32 = 112.0;
const SPACING: f32 = 8.0;

pub struct Power {
    /// The name of the panel.
    name: &'static str,
    actions: &'static [Action],
    spacing: f32,
    /// The side of a tile: less than usual on a narrow screen.
    side: f32,
    tube: Tube,
    progress: Spring,
    open: bool,
    current: usize,
    armed: Option<(usize, Instant)>,
    at: Option<[f32; 2]>,
    rect: [f32; 4],
}

impl Power {
    pub fn new() -> Self {
        Self::of("power")
    }

    pub fn pen() -> Self {
        Self::of("pen")
    }

    fn of(name: &'static str) -> Self {
        let pen = name == "pen";
        Self {
            name,
            actions: if pen { &PEN } else { &POWER },
            spacing: if pen { 2.0 } else { SPACING },
            side: TILE,
            tube: Tube::new(),
            progress: Spring::new(0.0, 420.0, 40.0).precision(0.002),
            open: false,
            current: 0,
            armed: None,
            at: None,
            rect: [0.0; 4],
        }
    }

    pub fn open(&self) -> bool {
        self.open
    }

    pub fn seen(&self) -> bool {
        self.open || self.progress.value > 0.002
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.armed.map(|(_, at)| {
            // The armed tile blinks.
            let since = at.elapsed().as_millis() as u64;
            Instant::now() + Duration::from_millis(600 - since % 600)
        })
    }

    pub fn update(&mut self, shell: &Shell, screen: &str, area: [f32; 2], bottom: f32, dt: f32) -> bool {
        let open = {
            let panels = shell.panels.borrow();
            panels.open == self.name && panels.screen == screen
        };
        if open && !self.open {
            self.current = 0;
            self.armed = None;
        }
        self.open = open;
        if self.armed.is_some_and(|(_, at)| at.elapsed() > Duration::from_secs(3)) {
            self.armed = None;
        }
        let (stiffness, damping) = if open { (420.0, 40.0) } else { (500.0, 45.0) };
        self.progress.stiffness = stiffness;
        self.progress.damping = damping;
        self.progress.set(if open { 1.0 } else { 0.0 });
        let mut busy = self.progress.step(dt);
        let p = self.progress.value.max(0.0);
        let n = self.actions.len() as f32;
        let around = (n - 1.0) * self.spacing + 24.0;
        self.side = TILE.min(((area[0] - 24.0 - around) / n).floor()).max(1.0);
        let w = n * self.side + around;
        let h = self.side + 24.0;
        let gap = 24.0 + bottom;
        self.rect = [
            ((area[0] - w) / 4.0).round() * 2.0,
            crisp(area[1] + 30.0 - (h + 30.0 + gap) * p, self.progress.moving()),
            w,
            h,
        ];
        self.tube.warm = (p * 1.15 - 0.1).clamp(0.0, 1.0);
        self.tube.place = [0.0, self.rect[1]];
        self.tube.moving = self.progress.moving();
        busy |= self.tube.step(dt, &shell.theme);
        busy || self.armed.is_some()
    }

    fn tile_rect(&self, i: usize) -> [f32; 4] {
        [self.rect[0] + 12.0 + i as f32 * (self.side + self.spacing), self.rect[1] + 12.0, self.side, self.side]
    }

    fn press(&mut self, shell: &Shell, i: usize) {
        let (action, _, _) = self.actions[i];
        let twice = self.name == "power" && !matches!(action, "lock" | "sleep" | "server");
        if twice && self.armed.map(|a| a.0) != Some(i) {
            self.armed = Some((i, Instant::now()));
            return;
        }
        self.armed = None;
        // It stays, to show what has changed.
        if action == "only" {
            crate::system::menus::only(shell);
            return;
        }
        shell.panels.borrow_mut().close();
        let systemctl = |verb: &str| apps::start(&["systemctl".into(), verb.into()], None);
        match action {
            "lock" => shell.ask(Request::Lock),
            "sleep" => systemctl("suspend"),
            "server" => shell.ask(Request::Server { server: chili_ipc::Switch::On }),
            "logout" => hyprland::run(hyprland::Do::Exit),
            "reboot" => systemctl("reboot"),
            "poweroff" => systemctl("poweroff"),
            "settings" => {
                let screen = shell.focused_screen();
                let mut panels = shell.panels.borrow_mut();
                panels.page = "pen".into();
                panels.show("settings", &screen, shell.tablet());
            }
            "note" => apps::start(&["sh".into(), "-c".into(), shell.config.pen.notes.clone()], None),
            "draw" => crate::system::tools::screenshot(chili_ipc::Area::Screen, shell.focused_screen()),
            "region" => crate::system::tools::screenshot(chili_ipc::Area::Region, shell.focused_screen()),
            _ => {}
        }
    }

    pub fn input(&mut self, shell: &Shell, input: Input) -> bool {
        match input {
            Input::Move(p) => {
                self.at = Some(p);
                if let Some(i) = (0..self.actions.len()).find(|&i| inside(self.tile_rect(i), p)) {
                    self.current = i;
                }
            }
            Input::Leave => self.at = None,
            Input::Release(LEFT) => {
                if let Some(p) = self.at {
                    if let Some(i) = (0..self.actions.len()).find(|&i| inside(self.tile_rect(i), p)) {
                        self.press(shell, i);
                    } else if !inside(self.rect, p) {
                        shell.panels.borrow_mut().close();
                    }
                }
            }
            _ => {}
        }
        true
    }

    pub fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        let n = self.actions.len();
        match key.sym {
            Keysym::Left => self.current = (self.current + n - 1) % n,
            Keysym::ISO_Left_Tab => self.current = (self.current + n - 1) % n,
            Keysym::Right | Keysym::Tab => self.current = (self.current + 1) % n,
            Keysym::Return | Keysym::KP_Enter => self.press(shell, self.current),
            _ => return false,
        }
        true
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>) {
        let theme = &shell.theme;
        let rect = self.rect;
        let current = self.current;
        let armed = self.armed;
        let (actions, spacing, side) = (self.actions, self.spacing, self.side);
        // One of the tiles of the pen is a switch: what is lit is what is on.
        let (pen, only) = (self.name == "pen", shell.config.pen.only);
        let blink = armed.is_some_and(|(_, at)| (at.elapsed().as_millis() / 600) % 2 == 1);
        self.tube.draw(paint, passes, theme, &shell.look, rect, |paint, _| {
            Plate::default().draw(paint, theme, shell.look.drift, [0.0, 0.0, rect[2], rect[3]]);
            for (i, (action, icon, title)) in actions.iter().enumerate() {
                let is_armed = armed.map(|a| a.0) == Some(i);
                Tile {
                    icon,
                    title,
                    active: if pen { *action == "only" && only } else { (i == current || is_armed) && !(is_armed && blink) },
                    hovered: pen && i == current,
                    paged: false,
                    tone: is_armed.then_some(theme.error),
                }
                .draw(
                    paint,
                    theme,
                    shell.look.drift,
                    [12.0 + i as f32 * (side + spacing), 12.0, side, side],
                );
            }
        });
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        self.tube.free(renderer);
    }
}
