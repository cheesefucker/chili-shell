//! The programs of a tablet: which come first, what stands on each ring of the menu around the
//! hand, how one is started, and the menu of a program held by a finger.

use std::time::{Duration, Instant};

use super::{found, found::{Act, Found}};
use crate::{
    settings::prefs::Prefs,
    shell::Shell,
    system::{apps::{Entry, Kind}, hyprland::{self, Do}, menus::{Item, MOST, Part}},
    ui::{
        input::inside,
        marks::Plate,
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS, STATUS_HEIGHT, alpha},
    },
};

const CHOICE: f32 = 56.0;
/// A finger that rests on a program this long calls its menu.
pub const HOLD: Duration = Duration::from_millis(450);
/// So many programs come first. The chosen ones are filled up with those used most, and with the
/// common ones if few were started yet.
const DOCK_SIZE: usize = 6;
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

/// The programs that were chosen to come first.
fn chosen(shell: &Shell) -> Vec<String> {
    let apps = shell.apps.borrow();
    shell.config.dock.apps.iter().filter_map(|id| apps.entry(id)).map(|e| e.id.clone()).collect()
}

/// The programs that come first: the chosen ones in their order, then others by name, so that they
/// change their places as seldom as can be.
fn docked(shell: &Shell) -> Vec<String> {
    let mut all = chosen(shell);
    let apps = shell.apps.borrow();
    let mut others: Vec<&Entry> = Vec::new();
    for entry in apps.usual().into_iter().chain(COMMON.iter().filter_map(|id| apps.entry(id))) {
        if all.len() + others.len() < DOCK_SIZE && !all.contains(&entry.id) && !others.iter().any(|e| e.id == entry.id) {
            others.push(entry);
        }
    }
    others.sort_by_key(|e| e.name.to_lowercase());
    all.extend(others.into_iter().map(|e| e.id.clone()));
    all
}

/// The rings with programs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ring {
    /// Those that come first.
    First(usize),
    /// The ways to those, to every kind and to the search.
    Kinds,
    Kind(Kind, usize),
}

/// What stands at a place of a ring.
pub enum Spot {
    /// Of the menu of a program or of the shell.
    Item(Item),
    /// With whether it has a window.
    App(Found, bool),
    Way { icon: &'static str, title: &'static str, to: Ring },
    Search,
    /// The way to one of the menus, with its title.
    Part(Part, String),
}

/// The part of a list that a ring with this room shows, and whether more of it follows: then one
/// place is left for the way there.
fn page<T>(all: &[T], room: usize, page: usize) -> (&[T], bool) {
    let rest = &all[(page * (room - 1)).min(all.len())..];
    if rest.len() <= room { (rest, false) } else { (&rest[..room - 1], true) }
}

pub fn ring(shell: &Shell, ring: Ring) -> Vec<Spot> {
    let runs: Vec<String> = {
        let apps = shell.apps.borrow();
        shell.hypr.clients.iter().filter_map(|c| apps.owner(&c.class)).map(|e| e.id.clone()).collect()
    };
    let shown = |ids: &[String]| -> Vec<Spot> { ids.iter().filter_map(|id| Some(Spot::App(found_app(shell, id)?, runs.contains(id)))).collect() };
    let more = |to| Spot::Way { icon: "more_horiz", title: "More", to };
    match ring {
        Ring::First(at) => {
            let all = docked(shell);
            let (ids, follows) = page(&all, MOST, at);
            let mut spots = shown(ids);
            if follows {
                spots.push(more(Ring::First(at + 1)));
            }
            spots
        }
        Ring::Kinds => {
            let apps = shell.apps.borrow();
            let kinds = Kind::ALL
                .into_iter()
                .filter(|kind| apps.list.iter().any(|e| e.kind() == *kind))
                .map(|kind| Spot::Way { icon: kind.look().0, title: kind.look().1, to: Ring::Kind(kind, 0) });
            [Spot::Way { icon: "bolt", title: "Frequent", to: Ring::First(0) }].into_iter().chain(kinds).chain([Spot::Search]).collect()
        }
        Ring::Kind(kind, at) => {
            // The list is by name already.
            let all: Vec<String> = shell.apps.borrow().list.iter().filter(|e| e.kind() == kind).map(|e| e.id.clone()).collect();
            let (ids, follows) = page(&all, MOST, at);
            let mut spots = shown(ids);
            if follows {
                spots.push(more(Ring::Kind(kind, at + 1)));
            }
            spots
        }
    }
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
    pub fn new() -> Self {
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
            let pinned = chosen(shell).contains(&id);
            choices.push((Choice::Pin(!pinned), "apps", if pinned { "Unpin" } else { "Pin to the menu" }));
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
        let above = menu.at[1] - tall - 52.0;
        let up = above > STATUS_HEIGHT + 8.0;
        let y = if up { above } else { (menu.at[1] + 52.0).min(h - tall - 10.0) }.round();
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

/// One more window of a program.
pub fn again(shell: &Shell, id: &str) {
    let mut panels = shell.panels.borrow_mut();
    panels.begun = found_app(shell, id).map(|f| (f, Instant::now()));
    panels.clear();
    drop(panels);
    found::own_place(shell);
    found::start(shell, &Act::App(id.to_owned()));
}

fn choose(shell: &Shell, screen: &str, id: &str, choice: Choice) {
    let act = Act::App(id.to_owned());
    match choice {
        Choice::New => again(shell, id),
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
            let mut all = chosen(shell);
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

#[cfg(test)]
mod tests {
    use super::page;

    #[test]
    fn every_program_is_on_one_page() {
        for count in 0..40 {
            let all: Vec<usize> = (0..count).collect();
            let mut seen = Vec::new();
            for at in 0.. {
                let (part, more) = page(&all, 8, at);
                assert!(part.len() + more as usize <= 8);
                seen.extend_from_slice(part);
                if !more {
                    break;
                }
                assert!(!part.is_empty());
            }
            assert_eq!(seen, all);
        }
    }
}
