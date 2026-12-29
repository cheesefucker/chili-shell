use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use crate::{
    dash::{Dash, KINDS, Tab, kind_of},
    ui::{input::Stroke, motion::Spring},
};

/// These share a place.
pub const LISTS: &[&str] = &["wifi", "bluetooth", "models", "wallpapers", "rotation"];

#[allow(dead_code)] // for dragging the blocks of the dashboard, still to come
/// Panels that take the screen, as opposed to popups.
pub const PANELS: &[&str] = &["ring", "launcher", "overview", "power", "pen", "settings", "shade", "board"];

/// The cards a tablet has behind its status, from the left to the right or from the top down.
pub const CARDS: [&str; 3] = ["notes", "board", "shade"];

/// The card behind this point of the status: each has a third of it.
pub fn card_at(at: f32, long: f32) -> &'static str {
    CARDS[((at / long.max(1.0) * 3.0).max(0.0) as usize).min(2)]
}

/// What is edited on the dashboard, in a block over the others.
#[derive(Debug, Clone, PartialEq)]
pub enum Sheet {
    /// All the kinds of widgets, to put one on the page.
    Catalog,
    /// The name and the picture of a page.
    Page(String),
    /// What is set in a widget.
    Widget(String),
    /// All the layouts, and the name of the one with this number, which is seen.
    Layouts(u64),
    /// All that is known of a plan, and the day it was opened on. It is no part of the edit mode.
    Plan(String, jiff::civil::Date),
}

/// A swipe of fingers over the touchpad: it pulls a panel out, or takes away the one open.
struct Swipe {
    /// By the time it began, which tells it from the next.
    id: f64,
    at: f64,
    panel: String,
    /// The panel open when it began, which the swipe takes away (or only tugs, its own).
    shown: String,
    screen: String,
    amount: f64,
    over: bool,
    /// When its newest message came. The last one may be lost.
    heard: Instant,
}

/// A panel in the hand: a finger or the touchpad pulls it out, or takes the open one away.
struct Pull {
    panel: String,
    screen: String,
    /// 1 is at its place.
    amount: f32,
    taking: bool,
}

/// How far the fingers pull until the panel is at its place.
const ENOUGH: f64 = 0.6;
/// Taken away as far as this, the panel goes when the fingers are gone.
const GONE: f32 = 0.25;
/// The drawer stretches this much further than its place.
const STRETCH: f32 = 0.14;
/// How far the fingers tug an open panel at most, in pixels.
pub const TUG: f32 = 64.0;
/// Fingers that are silent for so long are gone.
const SILENCE: Duration = Duration::from_secs(5);

/// Past its place a panel only gives way a little more, and harder and harder.
fn stretch(whole: f32) -> f32 {
    1.0 - ((1.0 - whole) * 1.6).exp()
}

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
    /// The page of the dashboard that is chosen.
    pub theme: String,
    pub dash: Dash,
    /// The widgets can be moved, added and taken away.
    pub editing: bool,
    pub sheet: Option<Sheet>,
    /// A widget that was just added: a laptop has to find a place for it.
    pub fresh: Option<String>,
    /// Those of the page that have no place on this screen.
    pub lost: Vec<String>,
    /// What went wrong in the edit mode.
    pub told: Option<&'static str>,
    /// The sheet waits for the clipboard, and what came from there.
    pub awaits: bool,
    pub pasted: Option<String>,
    /// What exists on this machine.
    pub llama: bool,
    pub has_battery: bool,
    pub has_sink: bool,
    pub has_gpu: bool,
    /// The page of a mode shown inside the shade of a tablet, in place of the news.
    pub shade_page: Option<String>,
    /// The swipe of fingers over the touchpad that goes on now.
    swipe: Option<Swipe>,
    /// The messages of the touchpad come unevenly, and the panel goes evenly between them.
    glide: Spring,
    pulled: Option<Pull>,
    /// The fingers go the way of the panel that is open: they only tug it, from 0 toward 1.
    tug: f32,
    /// Two fingers pull the drawer: where it was when they began, and whether it was open.
    reeled: Option<(f32, bool)>,
    /// The page of the dashboard that is seen, also between two themes.
    pub leaf: f32,
    /// The programs of a tablet lie under what is open, and are there again after it.
    pub beneath: bool,
    /// How far each of the `CARDS` comes out.
    pub reach: [f32; 3],
    /// Where the menu of programs opens; without it in the middle.
    pub around: Option<[f32; 2]>,
    /// The first letter of a search that began on the menu of programs.
    pub typed: Option<String>,
    /// A program was held by a finger here: its menu comes.
    pub menu: Option<(String, [f32; 2])>,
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
            theme: "today".into(),
            dash: Dash::load(),
            editing: false,
            sheet: None,
            fresh: None,
            lost: Vec::new(),
            told: None,
            awaits: false,
            pasted: None,
            llama: false,
            has_battery: false,
            has_sink: true,
            has_gpu: false,
            shade_page: None,
            swipe: None,
            glide: Spring::new(0.0, 1800.0, 85.0).precision(0.0005),
            pulled: None,
            tug: 0.0,
            reeled: None,
            leaf: 0.0,
            beneath: false,
            reach: [300.0; 3],
            around: None,
            typed: None,
            menu: None,
            changed: true,
        }
    }

    pub fn themes(&self) -> impl Iterator<Item = &Tab> + '_ {
        self.dash.tabs().iter()
    }

    pub fn current_theme(&self) -> &Tab {
        self.themes().find(|t| t.id == self.theme).unwrap_or(&self.dash.tabs()[0])
    }

    /// How far a finger goes until this card of a tablet is out.
    pub fn reach_of(&self, card: &str) -> f32 {
        CARDS.iter().position(|c| *c == card).map_or(300.0, |i| self.reach[i])
    }

    /// The page a block of the dashboard is on.
    pub fn page_of(&self, part: &str) -> Option<usize> {
        self.themes().position(|t| t.has(part))
    }

    /// The themes of the dashboard are open on this screen, as pages.
    pub fn board(&self, screen: &str) -> bool {
        self.parts_screen == screen && self.parts.iter().any(|p| p == "topics")
    }

    pub fn theme_index(&self) -> usize {
        self.themes().position(|t| t.id == self.theme).unwrap_or(0)
    }

    pub fn group(&self, name: &str) -> Option<Vec<String>> {
        match name {
            "control" => Some(vec!["news".into(), "modes".into()]),
            "dashboard" => Some(std::iter::once("topics".to_owned()).chain(self.current_theme().widgets().cloned()).collect()),
            _ => None,
        }
    }

    /// It is a popup, also a widget that is on no page.
    fn known(&self, part: &str) -> bool {
        matches!(part, "news" | "modes" | "topics") || LISTS.contains(&part) || self.group_of(part) == "dashboard"
    }

    pub fn exists(&self, part: &str) -> bool {
        match kind_of(part) {
            "sound" => self.has_sink,
            "battery" => self.has_battery,
            "graphics" => self.has_gpu,
            "models" => self.llama,
            _ => true,
        }
    }

    pub fn group_of(&self, part: &str) -> &'static str {
        if part == "topics" || KINDS.iter().any(|k| k.id == kind_of(part)) || self.dash.tabs().iter().any(|t| t.has(part)) {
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

    /// Something hangs beside the bar.
    pub fn beside_open(&self) -> bool {
        self.parts.iter().any(|p| self.beside.contains_key(p))
    }

    pub fn choose(&mut self, name: &str) {
        if name == self.theme {
            return;
        }
        let old = self.group("dashboard").unwrap_or_default();
        self.close_sheet();
        name.clone_into(&mut self.theme);
        // The card of a tablet turns its pages itself.
        if self.open == "board" {
            self.changed = true;
            return;
        }
        self.parts.retain(|p| p == "topics" || !old.contains(p));
        self.refill();
    }

    /// The popups of the page that is chosen, if the dashboard is open.
    fn refill(&mut self) {
        if self.open != "board" && self.parts.iter().any(|p| p == "topics") {
            let screen = self.parts_screen.clone();
            self.add(&self.group("dashboard").unwrap_or_default(), &screen);
        }
        self.changed = true;
    }

    pub fn turn(&mut self, step: i32) {
        let at = self.theme_index() as i32 + step;
        let name = usize::try_from(at).ok().and_then(|at| self.themes().nth(at)).map(|t| t.id.clone());
        if let Some(name) = name {
            self.choose(&name);
        }
    }

    /// Begins to edit the dashboard, or ends it.
    pub fn edit(&mut self, on: bool) {
        self.close_sheet();
        self.editing = on;
        self.hovering = false;
        self.changed = true;
    }

    pub fn show_sheet(&mut self, sheet: Sheet) {
        self.close_sheet();
        if sheet == Sheet::Catalog {
            self.dash.look();
        }
        self.sheet = Some(sheet);
        if self.open != "board" {
            self.parts.push("sheet".into());
        }
        self.changed = true;
    }

    pub fn close_sheet(&mut self) {
        self.sheet = None;
        self.told = None;
        self.awaits = false;
        self.pasted = None;
        self.parts.retain(|p| p != "sheet");
        self.changed = true;
    }

    /// Esc leaves the sheet, then the edit mode, and then the dashboard.
    pub fn escape(&mut self) {
        if self.sheet.is_some() {
            self.close_sheet();
        } else if self.editing {
            self.edit(false);
        } else {
            self.close();
        }
    }

    pub fn add_page(&mut self) {
        if let Some(id) = self.dash.add_tab() {
            self.choose(&id);
            self.show_sheet(Sheet::Page(id));
        }
    }

    pub fn remove_page(&mut self, id: &str) {
        if self.themes().count() < 2 {
            return;
        }
        if self.theme == id {
            let step = if self.theme_index() == 0 { 1 } else { -1 };
            self.turn(step);
        }
        self.close_sheet();
        self.dash.remove_tab(id);
        self.changed = true;
    }

    /// Puts a widget on the page that is seen, and asks what it has to be told.
    pub fn spawn(&mut self, kind: &str) {
        let page = self.current_theme().id.clone();
        let Some(id) = self.dash.spawn(&page, kind) else { return };
        self.close_sheet();
        self.refill();
        self.fresh = (self.open != "board").then(|| id.clone());
        if !self.dash.settings(&id).is_empty() {
            self.show_sheet(Sheet::Widget(id));
        }
    }

    pub fn remove_widget(&mut self, id: &str) {
        self.dash.remove(id);
        if self.sheet == Some(Sheet::Widget(id.to_owned())) {
            self.close_sheet();
        }
        self.lost.retain(|l| l != id);
        self.shut(id);
    }

    /// The new widget has a place, or there is none for it on this screen.
    pub fn settle(&mut self, screen: &str, at: Option<[f32; 2]>) {
        let Some(id) = self.fresh.take() else { return };
        match at {
            Some(at) => self.place(screen, &id, at),
            None => {
                self.remove_widget(&id);
                self.show_sheet(Sheet::Catalog);
                self.told = Some("There is no room for it on this page. Move or remove something first");
            }
        }
    }

    /// The pages are again as they were at first.
    pub fn restore(&mut self) {
        self.close_sheet();
        self.relay(Dash::restore);
    }

    /// Changes the layout; its sheet stays and tells of the one that is there now.
    pub fn lay(&mut self, change: impl FnOnce(&mut Dash)) {
        self.close_sheet();
        self.relay(change);
        self.show_sheet(Sheet::Layouts(self.dash.layout()));
    }

    /// Other pages come instead of these.
    fn relay(&mut self, change: impl FnOnce(&mut Dash)) {
        let old: Vec<String> = self.dash.tabs().iter().flat_map(|t| t.widgets().cloned()).collect();
        change(&mut self.dash);
        if !self.dash.tabs().iter().any(|t| t.id == self.theme) {
            self.theme = self.dash.tabs()[0].id.clone();
        }
        self.lost.clear();
        self.parts.retain(|p| !old.contains(p));
        self.refill();
    }

    /// Opens popups beside the ones that are there.
    pub fn add<S: AsRef<str>>(&mut self, wanted: &[S], screen: &str) {
        self.open.clear();
        if self.parts_screen != screen {
            self.parts.clear();
            self.parts_screen = screen.to_owned();
        }
        let list = wanted.iter().any(|p| LISTS.contains(&p.as_ref()));
        self.parts
            .retain(|p| !list || !LISTS.contains(&p.as_str()));
        for part in wanted.iter().map(AsRef::as_ref) {
            if self.exists(part) && !self.part_open(part) {
                self.parts.push(part.to_owned());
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

    /// Where a block of the dashboard was dragged to on a screen.
    pub fn spot(&self, screen: &str, name: &str) -> Option<[f32; 2]> {
        self.dash.spot(screen, name)
    }

    pub fn place(&mut self, screen: &str, name: &str, at: [f32; 2]) {
        self.dash.place(screen, name, at);
        self.changed = true;
    }

    /// Everything returns to its place.
    pub fn tidy(&mut self) {
        if let Some((last, at)) = self.beside.iter().next_back().map(|(k, v)| (k.clone(), *v)) {
            self.beside.clear();
            self.beside.insert(last, at);
        }
        self.dash.tidy();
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
        self.pulled = None;
        self.around = None;
        self.hovering = false;
        self.shade_page = None;
        if tablet && LISTS.contains(&panel) {
            self.show("shade", screen, tablet);
            self.shade_page = Some(panel.to_owned());
            return;
        }
        if self.group(panel).is_some() {
            self.show_group(panel, screen);
            return;
        }
        if self.known(panel) {
            self.add(&[panel], screen);
            return;
        }
        // The clipboard and emoji are tabs of the launcher.
        let inside = panel == "clipboard" || panel == "emoji";
        self.beneath = tablet
            && matches!(panel, "shade" | "notes" | "board" | "settings" | "power" | "pen")
            && (self.open == "launcher" || self.beneath && !self.open.is_empty());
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
    pub fn pull(&mut self, wanted: &str, amount: f64, id: f64, at: f64, focused: &str, tablet: bool) {
        let panel = known(wanted, tablet);
        let old = self.swipe.as_ref().map_or(f64::MIN, |s| s.id);
        // The clock of the touchpad may begin anew, and then a swipe far older is new.
        let fresh = id > old || id < old - 600_000.0;
        if !fresh {
            match self.swipe.as_mut() {
                Some(s) if s.id == id && !s.over && at >= s.at => {
                    s.at = at;
                    s.heard = Instant::now();
                    s.amount = amount;
                }
                _ => {}
            }
            return;
        }
        let shown = if self.parts.iter().any(|p| p == "topics") {
            "dashboard".to_owned()
        } else if matches!(self.open.as_str(), "launcher" | "ring") || self.open == "overview" && !matches!(panel, "launcher" | "ring") {
            self.open.clone()
        } else {
            String::new()
        };
        let closes = shown.is_empty() && (!self.open.is_empty() || !self.parts.is_empty());
        let screen = match shown.as_str() {
            "" => focused,
            "dashboard" => &self.parts_screen,
            _ => &self.screen,
        }
        .to_owned();
        self.release();
        self.glide.jump(0.0);
        self.tug = 0.0;
        self.swipe = Some(Swipe { id, at, panel: panel.to_owned(), shown, screen, amount, over: closes, heard: Instant::now() });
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
        self.pulled = None;
        self.tug = 0.0;
        self.changed = true;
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

    /// Moves the panel after the fingers; returns whether it still moves.
    pub fn follow(&mut self, screen: &str, dt: f32) -> bool {
        let Some(swipe) = self.swipe.as_ref().filter(|s| !s.over && s.screen == screen) else {
            return false;
        };
        self.glide.set(swipe.amount as f32);
        let moving = self.glide.step(dt);
        let whole = (self.glide.value / ENOUGH as f32).max(0.0);
        if swipe.shown == swipe.panel {
            self.tug = 1.0 - (-whole * 0.8).exp();
            return moving;
        }
        let taking = !swipe.shown.is_empty();
        let amount = match (taking, whole <= 1.0) {
            (false, true) => whole,
            (false, false) => 1.0 + 0.14 * stretch(whole),
            (true, true) => 1.0 - (1.0 - GONE) * whole,
            (true, false) => GONE - 0.1 * stretch(whole),
        };
        let panel = if taking { &swipe.shown } else { &swipe.panel };
        self.pulled = Some(Pull { panel: panel.clone(), screen: screen.to_owned(), amount, taking });
        moving
    }

    /// How far the fingers tug the open panel out of its place, in pixels.
    pub fn tugged(&self, panel: &str, screen: &str) -> Option<f32> {
        self.swipe
            .as_ref()
            .filter(|s| !s.over && s.shown == s.panel && s.shown == panel && s.screen == screen)
            .map(|_| self.tug * TUG)
    }

    /// When the fingers count as gone, though nobody told it.
    pub fn silent_at(&self) -> Option<Instant> {
        self.swipe.as_ref().filter(|s| !s.over).map(|s| s.heard + SILENCE)
    }

    /// Lets the panel go where it was, if the fingers are silent for too long.
    pub fn listen(&mut self, now: Instant) {
        if self.silent_at().is_some_and(|at| at <= now) {
            if let Some(swipe) = self.swipe.as_mut() {
                swipe.over = true;
            }
            self.release();
        }
    }

    /// A finger on the screen pulls the panel, and it goes exactly with it.
    pub fn drag(&mut self, panel: &str, screen: &str, amount: f32) {
        if self.open == panel {
            return;
        }
        self.pulled = Some(Pull {
            panel: panel.to_owned(),
            screen: screen.to_owned(),
            amount: if CARDS.contains(&panel) && amount > 1.0 {
                1.0 + 0.05 * (1.0 - ((1.0 - amount) * 1.5).exp())
            } else if panel == "control" && amount > 1.0 {
                1.0 + STRETCH * (1.0 - ((1.0 - amount) * 4.0).exp())
            } else {
                amount.clamp(0.0, 1.0)
            },
            taking: false,
        });
        self.changed = true;
    }

    /// A finger on the screen pushes the open panel away; 1 is at its place.
    pub fn push(&mut self, panel: &str, screen: &str, amount: f32) {
        self.pulled = Some(Pull {
            panel: panel.to_owned(),
            screen: screen.to_owned(),
            amount: amount.clamp(0.0, 1.0),
            taking: true,
        });
        self.changed = true;
    }

    /// Two fingers pull the drawer out of the right edge, or push it back. Their way is short.
    pub fn reel(&mut self, screen: &str, width: f32, stroke: Stroke) {
        const GAIN: f32 = 2.4;
        let (from, back) = match self.reeled {
            Some(reeled) => reeled,
            None => {
                let back = self.drawer_open() && self.parts_screen == screen;
                (self.pulled("control", screen).unwrap_or(if back { 1.0 } else { 0.0 }), back)
            }
        };
        if stroke.done {
            self.reeled = None;
            self.let_go(back, -stroke.speed * GAIN);
            return;
        }
        self.reeled = Some((from, back));
        self.drag("control", screen, from - stroke.far * GAIN / (width + 34.0));
    }

    /// The hand lets the drawer of the right edge go. The speed is to the left, in pixels a
    /// second, and `back` tells that it was open before.
    pub fn let_go(&mut self, back: bool, speed: f32) {
        let Some(pull) = self.pulled.take_if(|p| p.panel == "control") else {
            return;
        };
        self.changed = true;
        let enough = if back {
            pull.amount > 0.75 && speed > -500.0 || speed > 500.0
        } else {
            pull.amount > 0.3 && speed > -300.0 || pull.amount > 0.05 && speed > 500.0
        };
        if back && !enough {
            self.close();
        } else if enough && !back {
            self.hovering = false;
            self.show_group("control", &pull.screen);
        }
    }

    /// Nothing is in the hand any more.
    pub fn release(&mut self) {
        self.pulled = None;
        self.tug = 0.0;
        self.changed = true;
    }

    /// How far the panel is out while it is in the hand; 1 is at its place.
    pub fn pulled(&self, panel: &str, screen: &str) -> Option<f32> {
        self.pulled.as_ref().filter(|p| p.panel == panel && p.screen == screen).map(|p| p.amount)
    }

    /// The hand takes the open panel away: from 0 to 1, where it goes when it is let go.
    pub fn taken(&self, panel: &str, screen: &str) -> Option<f32> {
        self.pulled
            .as_ref()
            .filter(|p| p.taking && p.panel == panel && p.screen == screen)
            .map(|p| ((1.0 - p.amount) / (1.0 - GONE)).max(0.0))
    }

    /// Closes the programs under a card as well: one of them comes.
    pub fn clear(&mut self) {
        self.beneath = false;
        self.close();
    }

    pub fn close(&mut self) {
        self.pulled = None;
        self.open.clear();
        if std::mem::take(&mut self.beneath) {
            self.open.push_str("launcher");
        }
        self.shade_page = None;
        self.close_sheet();
        self.editing = false;
        self.parts.clear();
        self.forget();
        self.hovering = false;
        self.changed = true;
    }

    pub fn toggle(&mut self, wanted: &str, screen: &str, tablet: bool) {
        let panel = known(wanted, tablet);
        if let Some(group) = self.group(panel) {
            if self.parts.iter().any(|p| group.contains(p)) {
                self.close();
            } else {
                self.show(wanted, screen, tablet);
            }
            return;
        }
        if tablet && LISTS.contains(&panel) {
            if self.shade_page.as_deref() == Some(panel) {
                self.close();
            } else {
                self.show(panel, screen, tablet);
            }
            return;
        }
        if self.known(panel) {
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
            self.show(wanted, screen, tablet);
        }
    }
}

/// A tablet has cards of its own at the top, and its programs around the hand. The `launcher` that
/// is open there is only the search.
fn known(panel: &str, tablet: bool) -> &str {
    match panel {
        "control" | "modes" if tablet => "shade",
        "dashboard" if tablet => "board",
        "news" if tablet => "notes",
        "launcher" if tablet => "ring",
        "search" => "launcher",
        _ => panel,
    }
}
