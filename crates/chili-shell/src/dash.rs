//! What the dashboard is made of: its pages, the widgets on them and what is set in each. All of
//! it can be changed in the edit mode, and is kept in `dashboard.json`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    system::widgets::{self, Custom},
    ui::theme::{read_state, write_state},
};

const FILE: &str = "dashboard.json";
/// More pages than this have no room for their names.
pub const PAGES: usize = 10;

/// What a setting of a widget is.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Text,
    /// A city of the world, with its time zone beside it under `zone`.
    City,
    /// `true` or `false`.
    Toggle,
    Choice(Vec<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Setting {
    pub key: String,
    pub title: String,
    pub ask: Ask,
    pub default: String,
}

/// A kind of widgets of the shell itself.
pub struct Kind {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub about: &'static str,
    column: Column,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Left,
    Right,
    Wide,
}

const fn kind(id: &'static str, title: &'static str, icon: &'static str, about: &'static str, column: Column) -> Kind {
    Kind { id, title, icon, about, column }
}

pub const KINDS: &[Kind] = &[
    kind("clock", "Clock", "schedule", "The time and the light of the day", Column::Left),
    kind("world", "World clock", "public", "The time in a city you choose", Column::Right),
    kind("town", "Small clock", "schedule", "A city in a small block", Column::Right),
    kind("weather", "Weather", "partly_cloudy_day", "Now and the next hours", Column::Right),
    kind("forecast", "Forecast", "thunderstorm", "The weather of a week", Column::Right),
    kind("calendar", "Calendar", "calendar_month", "A month, turned by the wheel", Column::Right),
    kind("passed", "Time passed", "hourglass_bottom", "Day, week, month and year", Column::Left),
    kind("battery", "Battery", "battery_full", "Charge, flow and health", Column::Wide),
    kind("host", "Computer", "computer", "Its name, kernel and uptime", Column::Right),
    kind("slips", "List of notes", "list_alt", "All that you wrote down", Column::Right),
    kind("paper", "Note", "edit_note", "The page to write a note", Column::Left),
    kind("player", "Player", "music_note", "What plays now", Column::Left),
    kind("sound", "Volume", "volume_up", "The output and its picture", Column::Right),
    kind("mixer", "Mixer", "tune", "The volume of each program", Column::Right),
    kind("devices", "Sound devices", "speaker", "Outputs and inputs", Column::Wide),
    kind("processor", "Processor", "memory", "Load of its cores", Column::Left),
    kind("memory", "Memory", "memory_alt", "What is taken, and the swap", Column::Right),
    kind("network", "Network", "network_check", "What comes and goes", Column::Left),
    kind("graphics", "Graphics card", "developer_board", "Its load and memory", Column::Right),
    kind("storage", "Disks", "hard_drive", "How full they are", Column::Right),
    kind("processes", "Programs", "monitoring", "Those that take the most", Column::Wide),
    kind("model", "Language model", "neurology", "The one that is loaded", Column::Left),
    kind("engine", "Engine", "bolt", "The server of the models", Column::Right),
    kind("shelf", "Shelf of models", "shelves", "All that are here", Column::Left),
    kind("events", "Events of models", "receipt_long", "What the server tells", Column::Right),
];

/// Pictures for a page.
pub const ICONS: [&str; 24] = [
    "calendar_month", "stylus_note", "music_note", "memory", "neurology", "home", "work", "school", "star", "favorite", "bolt", "public", "code",
    "terminal", "sports_esports", "movie", "shopping_cart", "fitness_center", "flight", "cloud", "chat", "savings", "palette", "dashboard",
];

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tab {
    pub id: String,
    pub name: String,
    pub icon: String,
    /// The widgets by their columns. A tablet shows them so, and a laptop until they are moved.
    pub left: Vec<String>,
    pub right: Vec<String>,
    pub wide: Vec<String>,
}

impl Tab {
    fn standard(id: &str, icon: &str, left: &[&str], right: &[&str], wide: &[&str]) -> Self {
        let own = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect();
        Self { id: id.into(), name: id.into(), icon: icon.into(), left: own(left), right: own(right), wide: own(wide) }
    }

    pub fn widgets(&self) -> impl Iterator<Item = &String> {
        self.left.iter().chain(&self.right).chain(&self.wide)
    }

    pub fn has(&self, id: &str) -> bool {
        self.widgets().any(|w| w == id)
    }

    fn column(&mut self, column: Column) -> &mut Vec<String> {
        match column {
            Column::Left => &mut self.left,
            Column::Right => &mut self.right,
            Column::Wide => &mut self.wide,
        }
    }

    pub fn column_of(&self, id: &str) -> Option<Column> {
        [(Column::Left, &self.left), (Column::Right, &self.right), (Column::Wide, &self.wide)]
            .into_iter()
            .find(|(_, names)| names.iter().any(|n| n == id))
            .map(|(column, _)| column)
    }
}

fn standard() -> Vec<Tab> {
    vec![
        Tab::standard("today", "calendar_month", &["clock", "passed"], &["calendar", "host"], &["battery"]),
        Tab::standard("notes", "stylus_note", &["slips"], &["paper"], &[]),
        Tab::standard("media", "music_note", &["player"], &["sound", "mixer"], &["devices"]),
        Tab::standard("system", "memory", &["processor", "network"], &["memory", "graphics", "storage"], &["processes"]),
        Tab::standard("models", "neurology", &["model", "shelf"], &["engine", "events"], &[]),
    ]
}

/// The kind of a widget by its name: `clock#7` is one more clock.
pub fn kind_of(id: &str) -> &str {
    id.split('#').next().unwrap_or(id)
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    /// Where the hand put the widgets, by the screen and the name.
    spots: BTreeMap<String, [f32; 2]>,
    /// Nothing until the pages are changed for the first time.
    #[serde(skip_serializing_if = "Option::is_none")]
    tabs: Option<Vec<Tab>>,
    settings: BTreeMap<String, BTreeMap<String, String>>,
    /// The number of the newest widget or page.
    last: u64,
}

pub struct Dash {
    tabs: Vec<Tab>,
    saved: Saved,
    pub custom: Vec<Custom>,
    /// Tests write nothing.
    keeps: bool,
}

impl Dash {
    pub fn load() -> Self {
        Self::new(read_state(FILE).unwrap_or_default(), widgets::find(), true)
    }

    fn new(mut saved: Saved, custom: Vec<Custom>, keeps: bool) -> Self {
        let tabs = saved.tabs.take().filter(|t| !t.is_empty()).unwrap_or_else(standard);
        Self { tabs, saved, custom, keeps }
    }

    fn save(&self) {
        if self.keeps {
            write_state(FILE, &self.saved);
        }
    }

    /// The pages are not the standard ones any more.
    fn changed(&mut self) {
        self.saved.tabs = Some(self.tabs.clone());
        self.save();
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    fn tab(&mut self, id: &str) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    fn number(&mut self) -> u64 {
        self.saved.last += 1;
        self.saved.last
    }

    /// Looks again for the widgets of other programs.
    pub fn look(&mut self) {
        self.custom = widgets::find();
    }

    pub fn custom_of(&self, id: &str) -> Option<&Custom> {
        self.custom.iter().find(|c| c.id == kind_of(id))
    }

    pub fn title(&self, id: &str) -> String {
        let of = kind_of(id);
        let own = KINDS.iter().find(|k| k.id == of).map(|k| k.title.to_owned());
        own.or_else(|| self.custom_of(id).map(|c| c.name.clone())).unwrap_or_else(|| of.trim_start_matches(widgets::MARK).to_owned())
    }

    /// What can be set in a widget.
    pub fn settings(&self, id: &str) -> Vec<Setting> {
        let one = |key: &str, title: &str, ask: Ask, default: &str| Setting { key: key.into(), title: title.into(), ask, default: default.into() };
        match kind_of(id) {
            "world" | "town" => vec![one("city", "City", Ask::City, ""), one("name", "Name instead of the city", Ask::Text, "")],
            "weather" | "forecast" => vec![
                one("city", "City", Ask::City, crate::system::cities::home().map_or("", |c| c.name.as_str())),
                one("unit", "Degrees", Ask::Choice(vec!["°C".into(), "°F".into()]), "°C"),
            ],
            "clock" => vec![one("seconds", "Seconds", Ask::Toggle, "true")],
            _ => self.custom_of(id).map(|c| c.settings.clone()).unwrap_or_default(),
        }
    }

    pub fn setting(&self, id: &str, key: &str) -> String {
        if let Some(text) = self.saved.settings.get(id).and_then(|all| all.get(key)) {
            return text.clone();
        }
        self.settings(id).into_iter().find(|s| s.key == key).map(|s| s.default).unwrap_or_default()
    }

    pub fn set(&mut self, id: &str, key: &str, text: &str) {
        self.saved.settings.entry(id.to_owned()).or_default().insert(key.to_owned(), text.to_owned());
        self.save();
    }

    pub fn spot(&self, screen: &str, id: &str) -> Option<[f32; 2]> {
        self.saved.spots.get(&format!("{screen}/{id}")).copied()
    }

    pub fn place(&mut self, screen: &str, id: &str, at: [f32; 2]) {
        self.saved.spots.insert(format!("{screen}/{id}"), at);
        self.save();
    }

    pub fn tidy(&mut self) {
        self.saved.spots.clear();
        self.save();
    }

    /// The pages are as they were at first, and nothing is set.
    pub fn restore(&mut self) {
        self.tabs = standard();
        self.saved = Saved { last: self.saved.last, ..Saved::default() };
        self.save();
    }

    /// One more page; returns its name.
    pub fn add_tab(&mut self) -> Option<String> {
        if self.tabs.len() >= PAGES {
            return None;
        }
        let id = format!("page#{}", self.number());
        self.tabs.push(Tab { id: id.clone(), name: "New page".into(), icon: "dashboard".into(), ..Tab::default() });
        self.changed();
        Some(id)
    }

    pub fn rename(&mut self, id: &str, name: &str) {
        if let Some(tab) = self.tab(id) {
            name.trim().clone_into(&mut tab.name);
            self.changed();
        }
    }

    pub fn picture(&mut self, id: &str, icon: &str) {
        if let Some(tab) = self.tab(id) {
            icon.clone_into(&mut tab.icon);
            self.changed();
        }
    }

    pub fn shift_tab(&mut self, id: &str, step: isize) {
        if let Some(at) = self.tabs.iter().position(|t| t.id == id)
            && let Some(to) = at.checked_add_signed(step).filter(|to| *to < self.tabs.len())
        {
            self.tabs.swap(at, to);
            self.changed();
        }
    }

    pub fn remove_tab(&mut self, id: &str) {
        if self.tabs.len() < 2 {
            return;
        }
        let Some(at) = self.tabs.iter().position(|t| t.id == id) else { return };
        for widget in self.tabs.remove(at).widgets() {
            self.forget(widget);
        }
        self.changed();
    }

    fn forget(&mut self, id: &str) {
        self.saved.settings.remove(id);
        self.saved.spots.retain(|key, _| key.split_once('/').is_none_or(|(_, name)| name != id));
    }

    /// Puts one more widget of a kind on a page; returns its name.
    pub fn spawn(&mut self, tab: &str, of: &str) -> Option<String> {
        let own = KINDS.iter().find(|k| k.id == of).map(|k| k.column);
        let column = own.or_else(|| self.custom.iter().find(|c| c.id == of).map(|c| c.column()))?;
        // The first one has the plain name, by which the bar and the commands know it.
        let id = if self.tabs.iter().any(|t| t.has(of)) { format!("{of}#{}", self.number()) } else { of.to_owned() };
        self.tab(tab)?.column(column).push(id.clone());
        self.changed();
        Some(id)
    }

    pub fn remove(&mut self, id: &str) {
        for tab in &mut self.tabs {
            for names in [&mut tab.left, &mut tab.right, &mut tab.wide] {
                names.retain(|n| n != id);
            }
        }
        self.forget(id);
        self.changed();
    }

    /// Moves a widget up or down its column.
    pub fn shift(&mut self, id: &str, step: isize) {
        for tab in &mut self.tabs {
            for names in [&mut tab.left, &mut tab.right, &mut tab.wide] {
                if let Some(at) = names.iter().position(|n| n == id)
                    && let Some(to) = at.checked_add_signed(step).filter(|to| *to < names.len())
                {
                    names.swap(at, to);
                }
            }
        }
        self.changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dash(saved: &str) -> Dash {
        Dash::new(serde_json::from_str(saved).unwrap(), Vec::new(), false)
    }

    #[test]
    fn the_places_of_an_older_version_stay() {
        let dash = dash(r#"{"spots":{"eDP-1/clock":[480.0,160.0]}}"#);
        assert_eq!(dash.spot("eDP-1", "clock"), Some([480.0, 160.0]));
        assert_eq!(dash.tabs().len(), 5);
        assert!(dash.saved.tabs.is_none());
    }

    #[test]
    fn widgets_of_one_kind_have_their_own_settings() {
        let mut dash = dash("{}");
        let first = dash.spawn("today", "world").unwrap();
        let second = dash.spawn("media", "world").unwrap();
        assert_eq!(first, "world");
        assert_eq!(kind_of(&second), "world");
        dash.set(&first, "city", "Tokyo");
        dash.set(&second, "city", "Berlin");
        dash.place("a", &second, [1.0, 2.0]);
        assert_eq!((dash.setting(&first, "city"), dash.setting(&second, "city")), ("Tokyo".into(), "Berlin".into()));
        dash.remove(&second);
        assert_eq!((dash.setting(&second, "city"), dash.spot("a", &second)), (String::new(), None));
        assert_eq!(dash.setting(&first, "city"), "Tokyo");
        assert_ne!(dash.spawn("today", "world"), Some(second));
        assert_eq!(dash.spawn("today", "nothing"), None);
        assert_eq!(dash.setting("clock", "seconds"), "true");
    }

    #[test]
    fn pages_come_and_go() {
        let mut dash = dash("{}");
        let id = dash.add_tab().unwrap();
        dash.rename(&id, " Trips ");
        dash.shift_tab(&id, -1);
        assert_eq!(dash.tabs()[4].name, "Trips");
        dash.shift_tab(&id, 5);
        assert_eq!(dash.tabs()[4].id, id);
        let written = serde_json::to_string(&dash.saved).unwrap();
        let mut again = Dash::new(serde_json::from_str(&written).unwrap(), Vec::new(), false);
        assert_eq!(again.tabs(), dash.tabs());
        for tab in dash.tabs().to_vec() {
            again.remove_tab(&tab.id);
        }
        assert_eq!(again.tabs().len(), 1);
        again.restore();
        assert_eq!(again.tabs(), standard());
    }

    #[test]
    fn the_font_has_the_pictures() {
        let font: Vec<&str> = include_str!("../../../fonts/icons.txt").lines().map(|l| l.split(':').next().unwrap()).collect();
        let standard = standard();
        for icon in KINDS.iter().map(|k| k.icon).chain(ICONS).chain(standard.iter().map(|t| t.icon.as_str())).chain(["edit", "extension"]).chain((0..100).flat_map(|code| [true, false].map(|light| crate::system::weather::sky(code, light).0))) {
            assert!(font.contains(&icon), "{icon}");
        }
    }
}
