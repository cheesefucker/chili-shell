use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ui::theme::{read_state, write_state};

/// A theme of the dashboard: two columns of popups, and wide ones under them.
pub struct DashTheme {
    pub name: &'static str,
    pub icon: &'static str,
    pub left: &'static [&'static str],
    pub right: &'static [&'static str],
    pub wide: &'static [&'static str],
}

pub const THEMES: &[DashTheme] = &[
    DashTheme {
        name: "today",
        icon: "calendar_month",
        left: &["clock", "passed"],
        right: &["calendar", "host"],
        wide: &["battery"],
    },
    DashTheme {
        name: "media",
        icon: "music_note",
        left: &["player"],
        right: &["sound", "mixer"],
        wide: &["devices"],
    },
    DashTheme {
        name: "system",
        icon: "memory",
        left: &["processor", "network"],
        right: &["memory", "graphics", "storage"],
        wide: &["processes"],
    },
    DashTheme {
        name: "models",
        icon: "neurology",
        left: &["model", "shelf"],
        right: &["engine", "events"],
        wide: &[],
    },
];

/// These share a place.
pub const LISTS: &[&str] = &["wifi", "bluetooth", "models", "wallpapers", "effects"];

#[allow(dead_code)] // for dragging the blocks of the dashboard, still to come
/// Panels that take the screen, as opposed to popups.
pub const PANELS: &[&str] = &["launcher", "overview", "power", "pen", "settings", "shade"];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    spots: BTreeMap<String, [f32; 2]>,
}

/// A swipe of fingers over the touchpad: it pulls a panel out, or takes away the one open.
struct Swipe {
    /// By the time it began, which tells it from the next.
    id: f64,
    at: f64,
    panel: String,
    /// The panel open when it began, which the swipe takes away (or only tugs, its own).
    shown: String,
    amount: f64,
    over: bool,
}

/// How far the fingers pull until the panel is at its place.
const ENOUGH: f64 = 0.6;

/// What is open: a panel that takes the screen, or popups that live beside each other.
#[allow(dead_code)] // for dragging the blocks of the dashboard, still to come
pub struct Panels {
    pub open: String,
    pub screen: String,
    /// Tab of the launcher.
    pub tab: String,
    /// Page of the settings.
    pub page: String,
    /// Names of the open popups.
    pub parts: Vec<String>,
    /// Popups that were called from the bar hang beside it, at the height of their buttons.
    pub beside: BTreeMap<String, f32>,
    pub parts_screen: String,
    /// The group for the top edge is in the middle, the popups of the bar are beside it.
    pub central: bool,
    /// Something was opened by the pointer, and goes away after it.
    pub hovering: bool,
    pub edge_hovered: bool,
    pub theme: &'static str,
    /// What exists on this machine.
    pub llama: bool,
    pub has_battery: bool,
    pub has_sink: bool,
    pub has_gpu: bool,
    pub wallpapers: bool,
    /// The page of a mode shown inside the shade of a tablet, in place of the news.
    pub shade_page: Option<String>,
    /// The swipe of fingers over the touchpad that goes on now.
    swipe: Option<Swipe>,
    saved: Saved,
    /// Something changed that the screens have to see.
    pub changed: bool,
}

impl Panels {
    pub fn new() -> Self {
        Self {
            open: String::new(),
            screen: String::new(),
            tab: "all".into(),
            page: "appearance".into(),
            parts: Vec::new(),
            beside: BTreeMap::new(),
            parts_screen: String::new(),
            central: false,
            hovering: false,
            edge_hovered: false,
            theme: "today",
            llama: false,
            has_battery: false,
            has_sink: true,
            has_gpu: false,
            wallpapers: true,
            shade_page: None,
            swipe: None,
            saved: read_state("dashboard.json").unwrap_or_default(),
            changed: true,
        }
    }

    pub fn themes(&self) -> impl Iterator<Item = &'static DashTheme> + '_ {
        THEMES
            .iter()
            .filter(|t| t.name != "models" || self.llama)
    }

    pub fn current_theme(&self) -> &'static DashTheme {
        self.themes()
            .find(|t| t.name == self.theme)
            .unwrap_or(&THEMES[0])
    }

    pub fn theme_index(&self) -> usize {
        self.themes().position(|t| t.name == self.theme).unwrap_or(0)
    }

    fn themed(&self) -> Vec<&'static str> {
        self.themes()
            .flat_map(|t| t.left.iter().chain(t.right).chain(t.wide).copied())
            .collect()
    }

    pub fn group(&self, name: &str) -> Option<Vec<&'static str>> {
        match name {
            "control" => Some(vec!["news", "modes"]),
            "dashboard" => {
                let t = self.current_theme();
                let mut all = vec!["topics"];
                all.extend(t.left.iter().chain(t.right).chain(t.wide));
                Some(all)
            }
            _ => None,
        }
    }

    fn names(&self) -> Vec<&'static str> {
        let mut all = vec!["news", "modes", "topics"];
        all.extend(self.themed());
        all.extend(LISTS);
        all
    }

    pub fn exists(&self, part: &str) -> bool {
        match part {
            "sound" => self.has_sink,
            "wallpapers" => self.wallpapers,
            "battery" => self.has_battery,
            "graphics" => self.has_gpu,
            "model" | "engine" | "shelf" | "events" | "models" => self.llama,
            _ => true,
        }
    }

    pub fn group_of(&self, part: &str) -> &'static str {
        if part == "topics" || self.themed().contains(&part) {
            "dashboard"
        } else {
            "control"
        }
    }

    pub fn part_open(&self, part: &str) -> bool {
        self.parts.iter().any(|p| p == part) || self.shade_page.as_deref() == Some(part)
    }

    #[allow(dead_code)] // for dragging the blocks of the dashboard, still to come
    pub fn busy(&self) -> bool {
        !self.open.is_empty() || !self.parts.is_empty()
    }

    /// Something of the group for the right edge is at its place.
    pub fn drawer_open(&self) -> bool {
        self.parts
            .iter()
            .any(|p| (p == "news" || p == "modes") && !self.beside.contains_key(p))
    }

    #[allow(dead_code)] // for dragging the blocks of the dashboard, still to come
    pub fn beside_open(&self) -> bool {
        self.parts.iter().any(|p| self.beside.contains_key(p))
    }

    pub fn choose(&mut self, name: &'static str) {
        if name == self.theme {
            return;
        }
        let old = self.group("dashboard").unwrap_or_default();
        self.theme = name;
        self.parts
            .retain(|p| p == "topics" || !old.contains(&p.as_str()));
        let screen = self.parts_screen.clone();
        self.add(&self.group("dashboard").unwrap_or_default(), &screen);
    }

    pub fn turn(&mut self, step: i32) {
        let themes: Vec<_> = self.themes().collect();
        let at = self.theme_index() as i32 + step;
        if at >= 0 && (at as usize) < themes.len() {
            self.choose(themes[at as usize].name);
        }
    }

    /// Opens popups beside the ones that are there.
    pub fn add(&mut self, wanted: &[&str], screen: &str) {
        self.open.clear();
        if self.parts_screen != screen {
            self.parts.clear();
            self.parts_screen = screen.to_owned();
        }
        let list = wanted.iter().any(|p| LISTS.contains(p));
        self.parts
            .retain(|p| !list || !LISTS.contains(&p.as_str()));
        for part in wanted {
            if self.exists(part) && !self.part_open(part) {
                self.parts.push((*part).to_owned());
            }
        }
        self.forget();
        self.changed = true;
    }

    /// Only what is open belongs to a button.
    fn forget(&mut self) {
        let parts = self.parts.clone();
        self.beside.retain(|k, _| parts.contains(k));
    }

    /// Opens or closes one popup.
    pub fn part(&mut self, name: &str, screen: &str) {
        if self.part_open(name) && !self.hovering {
            self.shut(name);
            return;
        }
        if !self.parts.iter().any(|p| self.group_of(p) == "dashboard") {
            self.central = false;
        }
        self.hovering = false;
        self.add(&[name], screen);
    }

    /// Opens or closes a popup beside the button of the bar. There is one at a time.
    pub fn call(&mut self, name: &str, middle: f32, screen: &str) {
        if self.part_open(name) && !self.hovering && self.beside.contains_key(name) {
            self.shut(name);
            return;
        }
        let beyond: &[&str] = if self.beside.contains_key("modes") { LISTS } else { &[] };
        let beside = self.beside.clone();
        self.parts.retain(|p| {
            p == name || (!beside.contains_key(p) && !beyond.contains(&p.as_str()))
        });
        self.beside.insert(name.to_owned(), middle);
        self.hovering = false;
        self.add(&[name], screen);
    }

    pub fn shut(&mut self, name: &str) {
        // The list that was opened from the modes goes with them.
        let led: &[&str] = if name == "modes" && self.beside.contains_key("modes") {
            LISTS
        } else {
            &[]
        };
        self.parts
            .retain(|p| p != name && !led.contains(&p.as_str()));
        self.beside.remove(name);
        self.changed = true;
    }

    #[allow(dead_code)] // for dragging the blocks of the dashboard, still to come
    /// Where a block of the dashboard was dragged to on a screen.
    pub fn spot(&self, screen: &str, name: &str) -> Option<[f32; 2]> {
        self.saved.spots.get(&format!("{screen}/{name}")).copied()
    }

    #[allow(dead_code)] // for dragging the blocks of the dashboard, still to come
    pub fn place(&mut self, screen: &str, name: &str, at: [f32; 2]) {
        self.saved.spots.insert(format!("{screen}/{name}"), at);
        write_state("dashboard.json", &self.saved);
        self.changed = true;
    }

    /// Everything returns to its place.
    pub fn tidy(&mut self) {
        if let Some((last, at)) = self.beside.iter().next_back().map(|(k, v)| (k.clone(), *v)) {
            self.beside.clear();
            self.beside.insert(last, at);
        }
        self.saved.spots.clear();
        write_state("dashboard.json", &self.saved);
        self.hovering = false;
        self.changed = true;
    }

    pub fn show_group(&mut self, group: &str, screen: &str) {
        self.central = true;
        self.parts.clear();
        self.forget();
        if let Some(parts) = self.group(group) {
            self.add(&parts, screen);
        }
    }

    pub fn show(&mut self, wanted: &str, screen: &str, tablet: bool) {
        let panel = known(wanted, tablet);
        self.hovering = false;
        if self.group(panel).is_some() {
            self.show_group(panel, screen);
            return;
        }
        if self.names().contains(&panel) {
            self.add(&[panel], screen);
            return;
        }
        // The clipboard and emoji are tabs of the launcher.
        let inside = panel == "clipboard" || panel == "emoji";
        self.tab = if inside { panel.into() } else { "all".into() };
        self.screen = screen.to_owned();
        self.parts.clear();
        self.open = if inside { "launcher".into() } else { panel.into() };
        self.changed = true;
    }

    /// Opened by the pointer at an edge.
    pub fn hover(&mut self, panel: &str, screen: &str) {
        if !self.open.is_empty() || !self.parts.is_empty() {
            return;
        }
        // The dashboard and the launcher stay until a click beside their blocks.
        self.hovering = panel != "dashboard" && panel != "launcher";
        if self.group(panel).is_some() {
            self.show_group(panel, screen);
            return;
        }
        self.tab = "all".into();
        self.screen = screen.to_owned();
        self.open = panel.to_owned();
        self.changed = true;
    }

    /// Keeps what was opened by the pointer until it is closed.
    pub fn hold(&mut self) {
        self.hovering = false;
    }

    /// Fingers over the touchpad pull a panel. Anything else that is open is closed by the
    /// swipe, and only the next one brings the panel.
    pub fn pull(&mut self, panel: &str, amount: f64, id: f64, at: f64) {
        let old = self.swipe.as_ref().map_or(f64::MIN, |s| s.id);
        // The clock of the touchpad may begin anew, and then a swipe far older is new.
        let fresh = id > old || id < old - 600_000.0;
        if !fresh {
            match self.swipe.as_mut() {
                Some(s) if s.id == id && !s.over && at >= s.at => {
                    s.at = at;
                    s.amount = amount;
                }
                _ => {}
            }
            return;
        }
        let shown = if self.parts.iter().any(|p| p == "topics") {
            "dashboard".to_owned()
        } else if self.open == "launcher" || self.open == "overview" && panel != "launcher" {
            self.open.clone()
        } else {
            String::new()
        };
        let closes = shown.is_empty() && (!self.open.is_empty() || !self.parts.is_empty());
        self.swipe = Some(Swipe { id, at, panel: panel.to_owned(), shown, amount, over: closes });
        if closes {
            self.close();
        }
    }

    /// The fingers are gone: the panel opens if they brought it far enough, or the open one goes.
    pub fn drop_swipe(&mut self, speed: f64, id: f64, screen: &str, tablet: bool) {
        let Some(swipe) = self.swipe.as_mut().filter(|s| s.id == id && !s.over) else {
            return;
        };
        swipe.over = true;
        let far = speed > -5000.0 && (swipe.amount >= ENOUGH || swipe.amount > 0.1 && speed > 600.0);
        let (panel, shown) = (swipe.panel.clone(), swipe.shown.clone());
        if !far || shown == panel {
            return;
        }
        if !shown.is_empty() {
            self.close();
        } else {
            self.tab = "all".into();
            self.show(&panel, screen, tablet);
        }
    }

    pub fn close(&mut self) {
        self.open.clear();
        self.shade_page = None;
        self.parts.clear();
        self.forget();
        self.hovering = false;
        self.changed = true;
    }

    pub fn toggle(&mut self, wanted: &str, screen: &str, tablet: bool) {
        let panel = known(wanted, tablet);
        if let Some(group) = self.group(panel) {
            if self.parts.iter().any(|p| group.contains(&p.as_str())) {
                self.close();
            } else {
                self.show(panel, screen, tablet);
            }
            return;
        }
        if self.names().contains(&panel) {
            self.part(panel, screen);
            return;
        }
        let inside = panel == "clipboard" || panel == "emoji";
        let target = if inside { "launcher" } else { panel };
        let same = self.open == target
            && (self.open != "launcher" || self.tab == if inside { panel } else { "all" });
        if same {
            self.close();
        } else {
            self.show(panel, screen, tablet);
        }
    }
}

/// A tablet has all of the groups in the shade.
fn known(panel: &str, tablet: bool) -> &str {
    if tablet && (panel == "control" || panel == "dashboard") {
        "shade"
    } else {
        panel
    }
}
