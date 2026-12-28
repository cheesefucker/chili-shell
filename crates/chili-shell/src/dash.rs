//! What the dashboard is made of: its pages, the widgets on them and what is set in each. All of
//! it can be changed in the edit mode, and is kept in `dashboard.json`.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    system::widgets::{self, Custom},
    ui::theme::{read_state, state_dir, write_state},
};

const FILE: &str = "dashboard.json";
/// So many older dashboards are kept beside it, `dashboard.json.1` is the newest.
const COPIES: usize = 5;
/// More pages than this have no room for their names.
pub const PAGES: usize = 10;
/// More layouts than this have no room in their list.
pub const LAYOUTS: usize = 7;

/// What a setting of a widget is.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Text,
    /// A city of the world, with its time zone beside it under `zone`.
    City,
    /// Some cities, as `cities::listed` reads them.
    Cities,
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
    /// Its heading in the list of widgets. Those of one group stand together.
    pub group: &'static str,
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

const fn kind(group: &'static str, id: &'static str, title: &'static str, icon: &'static str, about: &'static str, column: Column) -> Kind {
    Kind { group, id, title, icon, about, column }
}

pub const KINDS: &[Kind] = &[
    kind("Time", "clock", "Clock", "schedule", "The time and the light of the day", Column::Left),
    kind("Time", "world", "World clock", "public", "The time in a city you choose", Column::Right),
    kind("Time", "town", "Small clock", "schedule", "A city in a small block", Column::Right),
    kind("Time", "calendar", "Calendar", "calendar_month", "A month, and what is on its days", Column::Right),
    kind("Time", "plans", "Today", "check_box", "Your plans and things to do", Column::Right),
    kind("Time", "agenda", "Events", "schedule", "What comes next in your calendars", Column::Right),
    kind("Time", "timer", "Timer", "timer", "Rings with the dashboard closed too", Column::Right),
    kind("Time", "passed", "Time passed", "hourglass_bottom", "Day, week, month and year", Column::Left),
    kind("The world", "weather", "Weather", "partly_cloudy_day", "Now and the next hours", Column::Right),
    kind("The world", "forecast", "Forecast", "thunderstorm", "The weather of a week", Column::Right),
    kind("The world", "globe", "Globe", "language", "Day and night, and your cities", Column::Right),
    kind("The world", "rates", "Rates", "currency_bitcoin", "Currencies and coins", Column::Right),
    kind("Notes", "slips", "List of notes", "list_alt", "All that you wrote down", Column::Right),
    kind("Notes", "paper", "Note", "edit_note", "The page to write a note", Column::Left),
    kind("Sound", "player", "Player", "music_note", "What plays now", Column::Left),
    kind("Sound", "sound", "Volume", "volume_up", "The output and its picture", Column::Right),
    kind("Sound", "mixer", "Mixer", "tune", "The volume of each program", Column::Right),
    kind("Sound", "devices", "Sound devices", "speaker", "Outputs and inputs", Column::Wide),
    kind("Computer", "host", "Computer", "computer", "Its name, kernel and uptime", Column::Right),
    kind("Computer", "neighbour", "Another computer", "computer", "How it is, its player and its lock", Column::Right),
    kind("Computer", "battery", "Battery", "battery_full", "Charge, flow and health", Column::Wide),
    kind("Computer", "processor", "Processor", "memory", "Load of its cores", Column::Left),
    kind("Computer", "memory", "Memory", "memory_alt", "What is taken, and the swap", Column::Right),
    kind("Computer", "graphics", "Graphics card", "developer_board", "Its load and memory", Column::Right),
    kind("Computer", "network", "Network", "network_check", "What comes and goes", Column::Left),
    kind("Computer", "storage", "Disks", "hard_drive", "How full they are", Column::Right),
    kind("Computer", "processes", "Programs", "monitoring", "Those that take the most", Column::Wide),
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
    ]
}

/// The kind of a widget by its name: `clock#7` is one more clock.
pub fn kind_of(id: &str) -> &str {
    id.split('#').next().unwrap_or(id)
}

/// A whole dashboard with a name. There can be some, and one of them is seen.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Layout {
    /// The first one has none, as those of older versions.
    number: u64,
    title: String,
    /// Where the hand put the widgets, by the screen and the name.
    spots: BTreeMap<String, [f32; 2]>,
    /// Nothing until the pages are changed for the first time.
    #[serde(skip_serializing_if = "Option::is_none")]
    tabs: Option<Vec<Tab>>,
    settings: BTreeMap<String, BTreeMap<String, String>>,
}

impl Layout {
    fn pages(&self) -> Vec<Tab> {
        self.tabs.clone().filter(|t| !t.is_empty()).unwrap_or_else(standard)
    }

    fn name(&self) -> &str {
        if self.title.is_empty() { "Main" } else { &self.title }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    /// The one that is seen.
    #[serde(flatten)]
    now: Layout,
    others: Vec<Layout>,
    /// The number of the newest widget, page or layout.
    last: u64,
}

fn copy(dir: &Path, number: usize) -> PathBuf {
    dir.join(format!("{FILE}.{number}"))
}

fn parsed(path: &Path) -> Option<Saved> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

/// Puts the dashboard as it is now before the older copies of it, if it is good and new.
fn keep(dir: &Path) {
    let path = dir.join(FILE);
    let Ok(text) = fs::read(&path) else { return };
    if parsed(&path).is_none() || fs::read(copy(dir, 1)).is_ok_and(|last| last == text) {
        return;
    }
    for number in (1..COPIES).rev() {
        let _ = fs::rename(copy(dir, number), copy(dir, number + 1));
    }
    if let Err(error) = fs::write(copy(dir, 1), text) {
        log::warn!("cannot keep a copy of the dashboard: {error}");
    }
}

/// The dashboard, or its newest good copy if it cannot be read.
fn read(dir: &Path) -> Saved {
    let path = dir.join(FILE);
    if let Some(saved) = parsed(&path) {
        keep(dir);
        return saved;
    }
    if !path.exists() {
        // It may still be with Quickshell.
        return read_state(FILE).unwrap_or_default();
    }
    log::warn!("{} cannot be read, it is now {FILE}.broken", path.display());
    let _ = fs::rename(&path, dir.join(format!("{FILE}.broken")));
    let Some(number) = (1..=COPIES).find(|number| parsed(&copy(dir, *number)).is_some()) else { return Saved::default() };
    let _ = fs::copy(copy(dir, number), &path);
    parsed(&path).unwrap_or_default()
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
        Self::new(read(&state_dir()), widgets::find(), true)
    }

    fn new(saved: Saved, custom: Vec<Custom>, keeps: bool) -> Self {
        // They stay in what is saved: a widget that is moved writes all of it again.
        let tabs = saved.now.pages();
        Self { tabs, saved, custom, keeps }
    }

    fn save(&self) {
        if self.keeps {
            write_state(FILE, &self.saved);
        }
    }

    /// The pages are not the standard ones any more.
    fn changed(&mut self) {
        self.saved.now.tabs = Some(self.tabs.clone());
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
            "globe" => vec![
                one("cities", "Cities to mark", Ask::Cities, ""),
                one("follow", "Also your city, and those of the clocks and the weather", Ask::Toggle, "true"),
            ],
            "rates" => vec![one("pairs", "Up to 6 pairs, such as USD/RUB, BTC/USD", Ask::Text, crate::parts::rates::USUAL)],
            "timer" => vec![one("name", "What it is for", Ask::Text, ""), one("sound", "Ring", Ask::Toggle, "true")],
            "clock" => vec![one("seconds", "Seconds", Ask::Toggle, "true")],
            _ => self.custom_of(id).map(|c| c.settings.clone()).unwrap_or_default(),
        }
    }

    pub fn setting(&self, id: &str, key: &str) -> String {
        if let Some(text) = self.saved.now.settings.get(id).and_then(|all| all.get(key)) {
            return text.clone();
        }
        self.settings(id).into_iter().find(|s| s.key == key).map(|s| s.default).unwrap_or_default()
    }

    pub fn set(&mut self, id: &str, key: &str, text: &str) {
        self.saved.now.settings.entry(id.to_owned()).or_default().insert(key.to_owned(), text.to_owned());
        self.save();
    }

    pub fn spot(&self, screen: &str, id: &str) -> Option<[f32; 2]> {
        self.saved.now.spots.get(&format!("{screen}/{id}")).copied()
    }

    pub fn place(&mut self, screen: &str, id: &str, at: [f32; 2]) {
        self.saved.now.spots.insert(format!("{screen}/{id}"), at);
        self.save();
    }

    pub fn tidy(&mut self) {
        self.saved.now.spots.clear();
        self.save();
    }

    /// The pages are as they were at first, and nothing is set.
    pub fn restore(&mut self) {
        if self.keeps {
            keep(&state_dir());
        }
        self.tabs = standard();
        let now = &mut self.saved.now;
        *now = Layout { number: now.number, title: std::mem::take(&mut now.title), ..Layout::default() };
        self.save();
    }

    /// The number, the name and the count of pages of every layout, in the order they were made.
    pub fn layouts(&self) -> Vec<(u64, String, usize)> {
        let mut all: Vec<_> = std::iter::once(&self.saved.now).chain(&self.saved.others).map(|l| (l.number, l.name().to_owned(), l.pages().len())).collect();
        all.sort_by_key(|(number, ..)| *number);
        all
    }

    /// The number of the one that is seen.
    pub fn layout(&self) -> u64 {
        self.saved.now.number
    }

    pub fn switch(&mut self, number: u64) {
        if let Some(at) = self.saved.others.iter().position(|l| l.number == number) {
            std::mem::swap(&mut self.saved.now, &mut self.saved.others[at]);
            self.tabs = self.saved.now.pages();
            self.save();
        }
    }

    /// One more layout, as the one that is seen or as the standard one. From now on it is seen.
    pub fn add_layout(&mut self, copied: bool) {
        if self.saved.others.len() + 1 >= LAYOUTS {
            return;
        }
        let names: Vec<String> = self.layouts().into_iter().map(|(_, name, _)| name).collect();
        let title = (names.len() + 1..).map(|i| format!("Layout {i}")).find(|name| !names.contains(name)).unwrap_or_default();
        let number = self.number();
        let base = if copied { self.saved.now.clone() } else { Layout::default() };
        let old = std::mem::replace(&mut self.saved.now, Layout { number, title, ..base });
        self.saved.others.push(old);
        self.tabs = self.saved.now.pages();
        self.save();
    }

    pub fn name_layout(&mut self, name: &str) {
        name.trim().clone_into(&mut self.saved.now.title);
        self.save();
    }

    /// Removes the one that is seen; the one before it comes instead.
    pub fn remove_layout(&mut self) {
        let all = self.layouts();
        let Some(at) = all.iter().position(|(number, ..)| *number == self.layout()).filter(|_| all.len() > 1) else { return };
        if self.keeps {
            keep(&state_dir());
        }
        let gone = all[at].0;
        self.switch(all[if at == 0 { 1 } else { at - 1 }].0);
        self.saved.others.retain(|l| l.number != gone);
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
        self.saved.now.settings.remove(id);
        self.saved.now.spots.retain(|key, _| key.split_once('/').is_none_or(|(_, name)| name != id));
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
        assert_eq!(dash.tabs().len(), 4);
        assert!(dash.saved.now.tabs.is_none());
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
    fn the_pages_stay_when_a_widget_is_moved_after_a_start() {
        let mut dash = dash(r#"{"tabs":[{"id":"mine","left":["clock"]}]}"#);
        dash.place("eDP-1", "clock", [1.0, 2.0]);
        dash.set("clock", "seconds", "false");
        let written = serde_json::to_string(&dash.saved).unwrap();
        let again = Dash::new(serde_json::from_str(&written).unwrap(), Vec::new(), false);
        assert_eq!(again.tabs(), dash.tabs());
        assert_eq!(again.tabs()[0].id, "mine");
    }

    #[test]
    fn layouts_do_not_touch_each_other() {
        // As an older version wrote it.
        let mut dash = dash(r#"{"tabs":[{"id":"mine","left":["clock"]}],"spots":{"a/clock":[1.0,2.0]},"settings":{"clock":{"seconds":"false"}},"last":4}"#);
        assert_eq!(dash.layouts(), [(0, "Main".to_owned(), 1)]);
        dash.remove_layout();
        assert_eq!(dash.tabs()[0].id, "mine");
        dash.add_layout(true);
        dash.name_layout("Work");
        dash.place("a", "clock", [5.0, 6.0]);
        dash.set("clock", "seconds", "true");
        dash.add_tab();
        dash.add_layout(false);
        assert_eq!(dash.tabs(), standard());
        assert_eq!(dash.layouts(), [(0, "Main".to_owned(), 1), (5, "Work".to_owned(), 2), (7, "Layout 3".to_owned(), 4)]);
        let written = serde_json::to_string(&dash.saved).unwrap();
        let mut dash = Dash::new(serde_json::from_str(&written).unwrap(), Vec::new(), false);
        assert_eq!(dash.layout(), 7);
        dash.switch(0);
        assert_eq!((dash.spot("a", "clock"), dash.setting("clock", "seconds").as_str(), dash.tabs().len()), (Some([1.0, 2.0]), "false", 1));
        dash.switch(5);
        assert_eq!((dash.spot("a", "clock"), dash.setting("clock", "seconds").as_str(), dash.tabs().len()), (Some([5.0, 6.0]), "true", 2));
        dash.restore();
        assert_eq!((dash.tabs(), dash.layouts()[1].1.as_str()), (&standard()[..], "Work"));
        dash.remove_layout();
        assert_eq!((dash.layout(), dash.layouts().len()), (0, 2));
        dash.remove_layout();
        assert_eq!((dash.layout(), dash.layouts().len()), (7, 1));
        for _ in 0..LAYOUTS + 2 {
            dash.add_layout(true);
        }
        assert_eq!(dash.layouts().len(), LAYOUTS);
    }

    #[test]
    fn a_broken_dashboard_comes_back_from_its_copy() {
        let dir = std::env::temp_dir().join(format!("chili-dash-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let page = |id: usize| format!(r#"{{"tabs":[{{"id":"{id}"}}]}}"#);
        for id in 0..8 {
            fs::write(dir.join(FILE), page(id)).unwrap();
            // The same one is not kept twice.
            assert_eq!(read(&dir).now.tabs.unwrap()[0].id, id.to_string());
            read(&dir);
        }
        assert_eq!(fs::read_to_string(copy(&dir, 1)).unwrap(), page(7));
        assert_eq!(fs::read_to_string(copy(&dir, COPIES)).unwrap(), page(3));
        assert!(!copy(&dir, COPIES + 1).exists());
        fs::write(dir.join(FILE), "").unwrap();
        assert_eq!(read(&dir).now.tabs.unwrap()[0].id, "7");
        assert!(dir.join("dashboard.json.broken").exists());
        // Also at the next start.
        assert_eq!(read(&dir).now.tabs.unwrap()[0].id, "7");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn pages_come_and_go() {
        let mut dash = dash("{}");
        let id = dash.add_tab().unwrap();
        dash.rename(&id, " Trips ");
        dash.shift_tab(&id, -1);
        assert_eq!(dash.tabs()[3].name, "Trips");
        dash.shift_tab(&id, 5);
        assert_eq!(dash.tabs()[3].id, id);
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
