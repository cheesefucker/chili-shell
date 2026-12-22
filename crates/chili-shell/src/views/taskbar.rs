//! The bar at the bottom of a tablet: back, home and the open programs on the left, the programs
//! that are kept or run in the middle, all of them and the keyboard on the right. A program held
//! by a finger shows its menu, here and everywhere else.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use chili_ipc::{Request, Visibility};

use super::{found, found::{Act, Found}, launcher::Launcher};
use crate::{
    settings::prefs::Prefs,
    shell::Shell,
    system::hyprland::{self, Do},
    ui::{
        input::inside,
        marks::Plate,
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{LETTERS, NAV_HEIGHT, RADIUS, STATUS_HEIGHT, TASKBAR, alpha, mix},
    },
};

const CELL: f32 = 64.0;
const ICON: f32 = 40.0;
const CHOICE: f32 = 56.0;
/// A finger that rests on a program this long calls its menu.
pub const HOLD: Duration = Duration::from_millis(450);
/// The dock has so many programs until some are chosen, the common ones if few were started yet.
const DOCK_SIZE: usize = 5;
const COMMON: &[&str] = &[
    "firefox",
    "google-chrome",
    "chromium",
    "org.telegram.desktop",
    "org.gnome.Nautilus",
    "org.kde.dolphin",
    "thunar",
    "kitty",
    "foot",
    "Alacritty",
    "org.gnome.Settings",
];

/// The programs of the dock: those that were chosen, or those used most until some are.
pub fn docked(shell: &Shell) -> Vec<String> {
    let apps = shell.apps.borrow();
    let chosen: Vec<String> = shell.config.dock.apps.iter().filter_map(|id| apps.entry(id)).map(|e| e.id.clone()).collect();
    if !chosen.is_empty() {
        return chosen;
    }
    let mut all: Vec<String> = apps.usual().into_iter().take(DOCK_SIZE).map(|e| e.id.clone()).collect();
    for id in COMMON.iter().filter_map(|id| apps.entry(id)).map(|e| e.id.clone()) {
        if all.len() < DOCK_SIZE && !all.contains(&id) {
            all.push(id);
        }
    }
    all
}

/// The programs that run and are not in the dock, in the order of their workspaces.
fn running(shell: &Shell, dock: &[String]) -> Vec<String> {
    let apps = shell.apps.borrow();
    let mut windows: Vec<_> = shell.hypr.clients.iter().collect();
    windows.sort_by(|a, b| (a.workspace, &a.address).cmp(&(b.workspace, &b.address)));
    let mut all: Vec<String> = Vec::new();
    for window in windows {
        if let Some(entry) = apps.owner(&window.class)
            && !dock.contains(&entry.id)
            && !all.contains(&entry.id)
        {
            all.push(entry.id.clone());
        }
    }
    all
}

pub fn found_app(shell: &Shell, id: &str) -> Option<Found> {
    let apps = shell.apps.borrow();
    let entry = apps.entry(id)?;
    Some(Found {
        title: entry.name.clone(),
        image: if entry.icon.is_empty() { entry.id.clone() } else { entry.icon.clone() },
        open: Some(Act::App(entry.id.clone())),
        ..Found::default()
    })
}

/// Goes to the program, or starts it on a workspace of its own.
pub fn launch(shell: &Shell, item: &Found) {
    shell.services.hub.leave_field();
    let new = match &item.open {
        Some(Act::App(id)) => found::window_of(shell, id).is_none(),
        Some(Act::Run(..)) => true,
        _ => false,
    };
    let mut panels = shell.panels.borrow_mut();
    if new {
        panels.begun = Some((item.clone(), Instant::now()));
    }
    panels.clear();
    drop(panels);
    if let Some(act) = &item.open {
        found::open(shell, act);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Key {
    Back,
    Home,
    Rooms,
    Pen,
    Apps,
    Keys,
    App(String),
}

/// What the menu of a program can do.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Choice {
    New,
    Beside,
    Pin(bool),
    Quit,
}

struct Menu {
    id: String,
    title: String,
    at: [f32; 2],
    choices: Vec<(Choice, &'static str, &'static str)>,
    rect: [f32; 4],
    leaving: bool,
}

/// The menu of a program, over everything.
pub struct AppMenu {
    menu: Option<Menu>,
    out: Spring,
    pressed: Option<Choice>,
    /// A finger went down on it: the one that called it only lets go.
    touched: bool,
}

impl AppMenu {
    fn new() -> Self {
        Self { menu: None, out: Spring::new(0.0, 560.0, 42.0).precision(0.004), pressed: None, touched: false }
    }

    pub fn open(&self) -> bool {
        self.menu.as_ref().is_some_and(|m| !m.leaving)
    }

    fn leave(&mut self) {
        if let Some(menu) = &mut self.menu {
            menu.leaving = true;
        }
    }

    pub fn update(&mut self, shell: &Shell, screen: &str, dt: f32) -> bool {
        let asked = {
            let mut panels = shell.panels.borrow_mut();
            if shell.focused_screen() == screen { panels.menu.take() } else { None }
        };
        if let Some((id, at)) = asked
            && let Some(item) = found_app(shell, &id)
        {
            let mut choices = Vec::new();
            let runs = found::window_of(shell, &id).is_some();
            if runs {
                choices.push((Choice::New, "open_in_new", "New window"));
            }
            if !shell.deserted(screen) {
                choices.push((Choice::Beside, "splitscreen_left", "Open beside"));
            }
            let pinned = docked(shell).contains(&id);
            choices.push((Choice::Pin(!pinned), "apps", if pinned { "Take from the bar" } else { "Keep in the bar" }));
            if runs {
                choices.push((Choice::Quit, "close", "Close"));
            }
            self.menu = Some(Menu { id, title: item.title, at, choices, rect: [0.0; 4], leaving: false });
            self.out.jump(0.0);
            self.touched = false;
        }
        self.out.set(if self.open() { 1.0 } else { 0.0 });
        let busy = self.out.step(dt);
        if !self.open() && self.out.value <= 0.004 {
            self.menu = None;
        }
        busy
    }

    fn choice(&self, p: [f32; 2]) -> Option<Choice> {
        let menu = self.menu.as_ref()?;
        let [x, y, w, _] = menu.rect;
        let at = (0..menu.choices.len()).find(|i| inside([x, y + 56.0 + *i as f32 * CHOICE, w, CHOICE], p))?;
        Some(menu.choices[at].0)
    }

    pub fn press(&mut self, p: [f32; 2]) {
        self.touched = true;
        self.pressed = self.choice(p);
    }

    pub fn release(&mut self, shell: &Shell, screen: &str, p: [f32; 2]) {
        if !std::mem::take(&mut self.touched) {
            return;
        }
        let pressed = self.pressed.take();
        let chosen = self.choice(p);
        if chosen.is_none() && self.menu.as_ref().is_some_and(|m| inside(m.rect, p)) {
            return;
        }
        if chosen == pressed
            && let (Some(choice), Some(menu)) = (chosen, &self.menu)
        {
            choose(shell, screen, &menu.id, choice);
        }
        self.leave();
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        let out = self.out.value.clamp(0.0, 1.0);
        let pressed = self.pressed;
        let Some(menu) = &mut self.menu else { return };
        let wide = 300.0;
        let tall = 56.0 + menu.choices.len() as f32 * CHOICE + 6.0;
        let x = (menu.at[0] - wide / 2.0).clamp(12.0, (w - wide - 12.0).max(12.0)).round();
        let floor = h - shell.floor();
        let above = menu.at[1].min(floor) - tall - if menu.at[1] > floor { 10.0 } else { 52.0 };
        let up = above > STATUS_HEIGHT + 8.0;
        let y = if up { above } else { (menu.at[1] + 52.0).min(floor - tall - 10.0) }.round();
        paint.rect([0.0, 0.0, w, h], alpha(theme.surface, 0.5 * out), 0.0);
        // It grows out of the finger.
        let far = (1.0 - out) * if up { 22.0 } else { -22.0 };
        let rect = [x, y + far, wide, tall];
        menu.rect = rect;
        Plate { opacity: out, ..Plate::default() }.draw(paint, theme, shell.look.drift, rect);
        let line = paint.measure("A", Font::mono(LETTERS))[1];
        let title = paint.elided(&menu.title, Font::mono(LETTERS), wide - 40.0);
        paint.label(&title, Font::mono(LETTERS), x + 20.0, rect[1] + (54.0 - line) / 2.0, alpha(theme.text_dim, out));
        paint.rect([x + 2.0, rect[1] + 53.0, wide - 4.0, 1.0], alpha(theme.edge(), out), 0.0);
        for (i, (choice, icon, words)) in menu.choices.iter().enumerate() {
            let row = [x + 4.0, rect[1] + 56.0 + i as f32 * CHOICE, wide - 8.0, CHOICE];
            if pressed == Some(*choice) {
                paint.rect(row, alpha(theme.hover(), out), RADIUS);
            }
            let ink = alpha(if *choice == Choice::Quit { theme.error } else { theme.text }, out);
            paint.centered(icon, Font::icons(20.0), [row[0] + 8.0, row[1], 44.0, CHOICE], ink);
            paint.label(words, Font::mono(LETTERS), row[0] + 60.0, row[1] + (CHOICE - line) / 2.0, ink);
        }
    }
}

fn choose(shell: &Shell, screen: &str, id: &str, choice: Choice) {
    let act = Act::App(id.to_owned());
    match choice {
        Choice::New => {
            let mut panels = shell.panels.borrow_mut();
            panels.begun = found_app(shell, id).map(|f| (f, Instant::now()));
            panels.clear();
            drop(panels);
            found::own_place(shell);
            found::start(shell, &act);
        }
        Choice::Beside => {
            shell.panels.borrow_mut().clear();
            let place = shell.hypr.monitor(screen).map(|m| m.workspace);
            match (found::window_of(shell, id), place) {
                (Some(window), Some(place)) => {
                    let window = format!("address:{}", window.address);
                    hyprland::run(Do::Move { window: window.clone(), workspace: place.to_string() });
                    hyprland::run(Do::Focus(window));
                }
                _ => found::start(shell, &act),
            }
        }
        Choice::Pin(on) => {
            let mut all = docked(shell);
            all.retain(|one| one != id);
            if on {
                all.push(id.to_owned());
            }
            Prefs::put(&shell.config, "dock.apps", toml::Value::Array(all.into_iter().map(toml::Value::String).collect()));
        }
        Choice::Quit => {
            let apps = shell.apps.borrow();
            let Some(entry) = apps.entry(id) else { return };
            for window in shell.hypr.clients.iter().filter(|c| entry.owns(&c.class)) {
                hyprland::run(Do::Close(format!("address:{}", window.address)));
            }
        }
    }
}

struct Icon {
    x: Spring,
    size: Spring,
    item: Option<Found>,
    here: bool,
}

pub struct Taskbar {
    pub menu: AppMenu,
    hits: Vec<(Key, [f32; 4])>,
    icons: HashMap<String, Icon>,
    sink: HashMap<&'static str, Spring>,
    divider: Option<f32>,
}

impl Taskbar {
    pub fn new() -> Self {
        Self { menu: AppMenu::new(), hits: Vec::new(), icons: HashMap::new(), sink: HashMap::new(), divider: None }
    }

    pub fn hit(&self, p: [f32; 2]) -> Option<Key> {
        self.hits.iter().find(|(_, r)| inside(*r, p)).map(|(k, _)| k.clone())
    }

    /// Lays the programs out; new ones grow in, and the others make room for them.
    pub fn update(&mut self, shell: &Shell, screen: &str, wide: f32, dt: f32) -> bool {
        let mut busy = self.menu.update(shell, screen, dt);
        let dock = docked(shell);
        let most = (((wide - 2.0 * (3.0 * CELL + 24.0)) / CELL).floor() as usize).max(1);
        let runs = running(shell, &dock);
        let kept = dock.len().min(most.saturating_sub(runs.len().min(3)));
        let runs: Vec<String> = runs.into_iter().take(most - kept).collect();
        let gap = if kept > 0 && !runs.is_empty() { 20.0 } else { 0.0 };
        let mut x = (wide - (kept + runs.len()) as f32 * CELL - gap) / 2.0;
        self.divider = None;
        for icon in self.icons.values_mut() {
            icon.here = false;
        }
        let first = self.icons.is_empty();
        for (i, id) in dock[..kept].iter().chain(&runs).enumerate() {
            if i == kept && gap > 0.0 {
                self.divider = Some(x + gap / 2.0);
                x += gap;
            }
            let icon = self.icons.entry(id.clone()).or_insert_with(|| Icon {
                x: Spring::new(x, 420.0, 40.0).precision(0.1),
                size: Spring::new(if first { 1.0 } else { 0.0 }, 420.0, 34.0).precision(0.004),
                item: None,
                here: true,
            });
            icon.here = true;
            if icon.item.is_none() {
                icon.item = found_app(shell, id);
            }
            icon.x.set(x);
            x += CELL;
        }
        for icon in self.icons.values_mut() {
            icon.size.set(if icon.here { 1.0 } else { 0.0 });
            busy |= icon.x.step(dt) | icon.size.step(dt);
        }
        self.icons.retain(|_, i| i.here || i.size.value > 0.01);
        busy
    }

    pub fn tap(&self, shell: &Shell, screen: &str, key: Key) {
        match key {
            Key::Back => super::tablet::back(shell),
            Key::Home => {
                let mut panels = shell.panels.borrow_mut();
                if panels.at_home {
                    panels.drawer = false;
                    panels.changed = true;
                } else if shell.deserted(screen) {
                    panels.close();
                } else {
                    panels.show("launcher", screen, true);
                }
            }
            Key::Rooms => shell.panels.borrow_mut().toggle("overview", screen, true),
            Key::Apps => {
                let mut panels = shell.panels.borrow_mut();
                if panels.drawer {
                    panels.drawer = false;
                } else {
                    if !panels.at_home {
                        panels.show("launcher", screen, true);
                    }
                    panels.drawer = true;
                }
                panels.changed = true;
            }
            Key::Pen => shell.panels.borrow_mut().toggle("pen", screen, true),
            Key::Keys => shell.ask(Request::Keyboard { keyboard: Visibility::Toggle }),
            Key::App(id) => {
                let current = shell.hypr.clients.iter().min_by_key(|c| c.focus);
                let apps = shell.apps.borrow();
                let own: Vec<_> = apps.entry(&id).map(|e| shell.hypr.clients.iter().filter(|c| e.owns(&c.class)).collect()).unwrap_or_default();
                let covered = shell.panels.borrow().open.is_empty() && !shell.deserted(screen);
                // The program in front shows its next window, if it has another one.
                if covered && current.is_some_and(|c| own.iter().any(|o| o.address == c.address)) {
                    if own.len() > 1
                        && let Some(next) = own.iter().max_by_key(|c| c.focus)
                    {
                        shell.services.hub.leave_field();
                        hyprland::run(Do::Focus(format!("address:{}", next.address)));
                    }
                    return;
                }
                drop(apps);
                if let Some(item) = found_app(shell, &id) {
                    launch(shell, &item);
                }
            }
        }
    }

    /// `height` is how much of the bar is out: under the keyboard only a strip of it stays.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, [w, h]: [f32; 2], height: f32, ground: f32, pressed: Option<&Key>, swipe: f32, dt: f32) -> bool {
        let theme = &shell.theme;
        self.hits.clear();
        let top = h - height;
        paint.rect([0.0, top, w, height], alpha(theme.surface, ground), 0.0);
        let fade = ((height - NAV_HEIGHT) / (TASKBAR - NAV_HEIGHT)).clamp(0.0, 1.0);
        if fade < 1.0 {
            let ink = alpha(theme.text, 0.8 * (1.0 - fade));
            paint.rect([((w - 200.0) / 2.0).round(), h - (NAV_HEIGHT + 4.0) / 2.0, 200.0, 4.0], ink, 2.0);
        }
        if fade <= 0.01 {
            return false;
        }
        // The bar leans after a finger that pulls it up.
        let top = top - (swipe * 0.12).clamp(0.0, 14.0);
        let mut busy = false;
        let (open, home, drawer) = {
            let panels = shell.panels.borrow();
            (panels.open.clone(), panels.at_home, panels.drawer)
        };
        let mut button = |paint: &mut Paint, name: &'static str, icon: &str, key: Key, x: f32, on: bool| {
            let rect = [x, top, CELL, TASKBAR];
            let sink = self.sink.entry(name).or_insert_with(|| Spring::new(0.0, 700.0, 40.0).precision(0.01));
            sink.set(if pressed == Some(&key) { 1.0 } else { 0.0 });
            busy |= sink.step(dt);
            let s = sink.value.clamp(0.0, 1.0);
            let side = 48.0 - 4.0 * s;
            let round = [x + (CELL - side) / 2.0, top + (TASKBAR - side) / 2.0, side, side];
            if s > 0.01 {
                paint.rect(round, alpha(theme.text, 0.18 * s * fade), side / 2.0);
            }
            let ink = if on { theme.accent } else { theme.text };
            paint.centered(icon, Font::icons(20.0), rect, alpha(ink, fade));
            self.hits.push((key, rect));
        };
        button(paint, "back", "arrow_back", Key::Back, 12.0, false);
        button(paint, "home", "radio_button_unchecked", Key::Home, 12.0 + CELL, home && !drawer);
        button(paint, "rooms", "check_box_outline_blank", Key::Rooms, 12.0 + 2.0 * CELL, open == "overview");
        button(paint, "keys", "keyboard", Key::Keys, w - 12.0 - CELL, false);
        button(paint, "apps", "apps", Key::Apps, w - 12.0 - 2.0 * CELL, drawer);
        // Its tools are here while a pen is in use.
        if shell.state.pen {
            button(paint, "pen", "stylus", Key::Pen, w - 12.0 - 3.0 * CELL, open == "pen");
        }
        if let Some(x) = self.divider {
            paint.rect([x - 1.0, top + 18.0, 2.0, TASKBAR - 36.0], alpha(theme.text_dim, 0.5 * fade), 1.0);
        }
        let front = shell.hypr.clients.iter().min_by_key(|c| c.focus).filter(|_| open.is_empty() && !home).map(|c| c.class.clone());
        let apps = shell.apps.borrow();
        for (id, icon) in &mut self.icons {
            let Some(item) = &icon.item else { continue };
            let grown = icon.size.value.clamp(0.0, 1.1);
            let down = if pressed == Some(&Key::App(id.clone())) { 0.88 } else { 1.0 };
            let side = ICON * grown * down;
            let cell = [icon.x.value, top, CELL, TASKBAR];
            let rect = [cell[0] + (CELL - side) / 2.0, top + (TASKBAR - 6.0 - side) / 2.0, side, side];
            Launcher::emblem_as(shell, paint, rect, ICON, item, alpha(theme.text, fade * grown.min(1.0)));
            let entry = apps.entry(id);
            let runs = entry.is_some_and(|e| shell.hypr.clients.iter().any(|c| e.owns(&c.class)));
            if runs {
                let now = front.as_ref().is_some_and(|c| entry.is_some_and(|e| e.owns(c)));
                let wide = if now { 22.0 } else { 6.0 };
                let tone = if now { theme.accent } else { mix(theme.text_dim, theme.text, 0.4) };
                paint.rect([cell[0] + (CELL - wide) / 2.0, top + TASKBAR - 9.0, wide, 4.0], alpha(tone, fade), 2.0);
            }
            if icon.here {
                self.hits.push((Key::App(id.clone()), cell));
            }
        }
        if fade < 0.9 {
            self.hits.clear();
        }
        busy
    }
}
