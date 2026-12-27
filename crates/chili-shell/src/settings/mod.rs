//! All settings: the pages on one plate, the open one on another. What was typed in the search
//! shows the rows of every page that have all the words.

pub mod health;
pub mod pages;
pub mod prefs;

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use chili_gfx::{Pass, renderer::Renderer};
use chili_ipc::{Choice, Request};
use toml::Value;

use self::{
    pages::{GROUPS, Kind, Page, Range, Row, names, number},
    prefs::Prefs,
};
use crate::{
    parts::{Part, rule},
    shell::{LookChange, Shell},
    ui::{
        editor::shortcut,
        button::Button,
        field::{Edit, Field},
        input::{Input, Key, Keysym, LEFT, Pointer, inside},
        marks::{Plate, charge},
        motion::{Spring, crisp},
        paint::Paint,
        slider::{Slid, Slider},
        text::Font,
        theme::{LETTERS, RADIUS, TUBES, Theme, alpha, hex},
        toggle::{self, Toggle},
        tube::Tube,
    },
};

const TITLE: f32 = 44.0;
const TABS_Y: f32 = 70.0;
const SECTION_GAP: f32 = 18.0;
const ENTRY: f32 = 38.0;
const GROUP_TITLE: f32 = 34.0;

/// Something that can be pressed.
#[derive(Debug, Clone, PartialEq)]
enum Hit {
    Page(&'static str),
    Search,
    Tab(usize),
    /// The whole row of a switch.
    Row(usize),
    Choice(usize, usize),
    Check(usize, usize),
    Remove(usize, usize),
    /// A field of text, or the one that adds to a list.
    Entry(usize),
    Button(usize),
    Reset(usize),
    Copy(usize),
    Mend(usize),
    InstallAll,
    Tube(usize),
    Opener(usize),
    Program(usize, String),
}

/// What is being typed into, besides the search.
struct Editing {
    row: usize,
    field: Field,
    /// Empty again after it is taken: the line that adds to a list.
    once: bool,
}

/// Where a part of a popup lies in the content, by its name.
struct Placed {
    name: &'static str,
    rect: [f32; 4],
}

pub struct Settings {
    pages: Vec<Page>,
    prefs: Prefs,
    side: Tube,
    plate: Tube,
    progress: Spring,
    open: bool,
    current: &'static str,
    search: Field,
    searching: bool,
    editing: Option<Editing>,
    scroll: Spring,
    content_height: f32,
    view_height: f32,
    mark: Spring,
    rect: [f32; 4],
    slim: bool,
    pointer: Pointer,
    pressed: Option<Hit>,
    /// Places in the coordinates of the panel, of the page plate, and of its content.
    side_hits: Vec<(Hit, [f32; 4])>,
    page_hits: Vec<(Hit, [f32; 4])>,
    content_hits: Vec<(Hit, [f32; 4])>,
    /// Where the content begins on the plate.
    view: [f32; 4],
    section_tops: Vec<f32>,
    toggles: HashMap<usize, Toggle>,
    sliders: HashMap<usize, (Slider, Option<f64>)>,
    /// The sliders that the last picture showed; only they feel the hand.
    shown_sliders: Vec<usize>,
    choices: HashMap<usize, Spring>,
    parts: HashMap<&'static str, Box<dyn Part>>,
    placed: Vec<Placed>,
    opener: Option<String>,
    copied: Option<(usize, Instant)>,
    asked_defaults: bool,
    /// The page plate is torn at the next step.
    torn: f32,
}

fn id(row: &Row) -> usize {
    row as *const Row as usize
}

impl Settings {
    pub fn new() -> Self {
        Self {
            pages: pages::pages(),
            prefs: Prefs::new(),
            side: Tube::new(),
            plate: Tube::new(),
            progress: Spring::new(0.0, 420.0, 40.0).precision(0.002),
            open: false,
            current: "appearance",
            search: Field::default(),
            searching: false,
            editing: None,
            scroll: Spring::new(0.0, 300.0, 34.0).precision(0.3),
            content_height: 0.0,
            view_height: 0.0,
            mark: Spring::new(0.0, 420.0, 32.0).precision(0.05),
            rect: [0.0; 4],
            slim: false,
            pointer: Pointer::default(),
            pressed: None,
            side_hits: Vec::new(),
            page_hits: Vec::new(),
            content_hits: Vec::new(),
            view: [0.0; 4],
            section_tops: Vec::new(),
            toggles: HashMap::new(),
            sliders: HashMap::new(),
            shown_sliders: Vec::new(),
            choices: HashMap::new(),
            parts: HashMap::new(),
            placed: Vec::new(),
            opener: None,
            copied: None,
            asked_defaults: false,
            torn: 0.0,
        }
    }

    pub fn open(&self) -> bool {
        self.open
    }

    pub fn seen(&self) -> bool {
        self.open || self.progress.value > 0.002
    }

    pub fn deadline(&self) -> Option<Instant> {
        if !self.open {
            return None;
        }
        let focused = self.editing.as_ref().map(|e| e.field.deadline(true));
        let search = self.search.deadline(self.searching);
        let copied = self.copied.map(|(_, at)| at + Duration::from_millis(1200));
        [self.prefs.deadline(), focused.flatten(), search, copied]
            .into_iter()
            .flatten()
            .chain(self.parts.values().filter_map(|p| p.deadline()))
            .min()
    }

    fn query(&self) -> &str {
        self.search.text.trim()
    }

    fn order(&self, shell: &Shell) -> Vec<&'static str> {
        pages::order(&self.pages, shell).map(|p| p.name).collect()
    }

    fn pick(&mut self, name: &'static str) {
        self.commit_editing_from(None);
        self.search.clear();
        self.searching = false;
        if self.current != name {
            self.current = name;
            self.scroll.jump(0.0);
            self.opener = None;
            self.torn = 0.8;
        }
    }

    fn step(&mut self, shell: &Shell, way: i32) {
        let order = self.order(shell);
        if order.is_empty() {
            return;
        }
        let at = order.iter().position(|n| *n == self.current).unwrap_or(0) as i32;
        let next = (at + way).rem_euclid(order.len() as i32) as usize;
        self.pick(order[next]);
    }

    fn read(&self, shell: &Shell, row: &Row) -> Value {
        if !row.key.is_empty() {
            return self.prefs.read(&shell.config, row.key);
        }
        if let Some(name) = row.look {
            return Value::Integer(shell.theme.chosen(name).into());
        }
        row.read.map_or(Value::Boolean(false), |f| f(shell))
    }

    fn write(&mut self, shell: &Shell, row: usize, next: Value) {
        let Some(row) = self.row(row) else { return };
        let (key, look, write) = (row.key, row.look, row.write);
        if !key.is_empty() {
            self.prefs.write(&shell.config, key, next);
        } else if let Some(name) = look {
            shell.change_look(LookChange::Strength(name, number(&next).round().max(0.0) as u32));
        } else if let Some(write) = write {
            write(shell, next);
        }
    }

    fn row(&self, id: usize) -> Option<&Row> {
        self.pages.iter().flat_map(|p| &p.sections).flat_map(|s| &s.rows).find(|r| self::id(r) == id)
    }

    /// The text being edited goes into the setting, unless the same row keeps it.
    fn commit_editing_from(&mut self, keep: Option<usize>) -> Option<(usize, String)> {
        if self.editing.as_ref().is_some_and(|e| Some(e.row) == keep) {
            return None;
        }
        let editing = self.editing.take()?;
        (!editing.once).then(|| (editing.row, editing.field.text.trim().to_owned()))
    }

    fn take_text(&mut self, shell: &Shell, row: usize, text: String) {
        let Some(found) = self.row(row) else { return };
        match found.kind {
            Kind::Text(_) => {
                if self.read(shell, found).as_str() != Some(text.as_str()) {
                    self.write(shell, row, Value::String(text));
                }
            }
            Kind::List(_) => {
                let mut now = names(&self.read(shell, found));
                if !text.is_empty() && !now.contains(&text) {
                    now.push(text);
                    self.write(shell, row, Value::Array(now.into_iter().map(Value::String).collect()));
                }
            }
            _ => {}
        }
    }

    fn unfocus(&mut self, shell: &Shell) {
        if let Some((row, text)) = self.commit_editing_from(None) {
            self.take_text(shell, row, text);
        }
        self.searching = false;
    }

    pub fn update(&mut self, shell: &Shell, screen: &str, area: [f32; 2], [left, top]: [f32; 2], bottom: f32, dt: f32) -> bool {
        let open = {
            let panels = shell.panels.borrow();
            panels.open == "settings" && panels.screen == screen
        };
        if open
            && let Some(editing) = &mut self.editing
            && let Some(text) = shell.panels.borrow_mut().pasted.take()
        {
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            editing.field.text.insert_str(editing.field.caret, &text);
            editing.field.caret += text.len();
        }
        if open && !self.open {
            let page = shell.panels.borrow().page.clone();
            if let Some(page) = self.pages.iter().find(|p| p.name == page && p.is_shown(shell)) {
                self.current = page.name;
            }
            self.search.clear();
            self.searching = false;
            self.scroll.jump(0.0);
            self.asked_defaults = false;
            shell.health.borrow_mut().look(shell);
            self.side.waves.tear(0.9, shell.theme.glitches());
            self.plate.waves.tear(0.9, shell.theme.glitches());
        }
        if !open && self.open {
            self.unfocus(shell);
            for part in self.parts.values_mut() {
                part.close(shell);
            }
        }
        self.open = open;
        if self.torn > 0.0 {
            self.plate.waves.tear(self.torn, shell.theme.glitches());
            self.torn = 0.0;
        }
        let mut busy = self.prefs.tick();
        if open {
            if matches!(self.current, "health" | "start") && !self.searching {
                shell.health.borrow_mut().look(shell);
            }
            if self.current == "defaults" && !self.asked_defaults {
                self.asked_defaults = true;
                shell.ask(Request::Defaults);
            }
        }
        if self.copied.is_some_and(|(_, at)| at.elapsed() > Duration::from_millis(1200)) {
            self.copied = None;
            busy = true;
        }
        let (stiffness, damping) = if open { (420.0, 40.0) } else { (500.0, 45.0) };
        self.progress.stiffness = stiffness;
        self.progress.damping = damping;
        self.progress.set(if open { 1.0 } else { 0.0 });
        busy |= self.progress.step(dt);
        let p = self.progress.value.max(0.0);
        let room = [area[0] - 2.0 * shell.config.frame.thickness as f32 - 40.0, area[1] - top - bottom - 40.0];
        self.slim = room[0] < 900.0;
        let w = (room[0].min(1160.0) / 2.0).round() * 2.0;
        let h = (room[1].min(800.0) / 2.0).round() * 2.0;
        let y = top + (area[1] - top - bottom - h) / 2.0 + (1.0 - p) * 30.0;
        self.rect = [left + ((area[0] - w) / 2.0).round(), crisp(y, self.progress.moving()), w, h];
        let warm = |shift: f32| (p * 1.3 - shift).clamp(0.0, 1.0);
        self.side.warm = warm(0.0);
        self.plate.warm = warm(0.3);
        for tube in [&mut self.side, &mut self.plate] {
            tube.place = [0.0, self.rect[1]];
            tube.moving = self.progress.moving();
        }
        busy |= self.side.step(dt, &shell.theme);
        busy |= self.plate.step(dt, &shell.theme);
        busy |= self.mark.step(dt);
        let most = (self.content_height - self.view_height).max(0.0);
        if self.scroll.target > most {
            self.scroll.set(most);
        }
        busy |= self.scroll.step(dt);
        for toggle in self.toggles.values_mut() {
            busy |= toggle.step_kept(dt);
        }
        for (slider, _) in self.sliders.values_mut() {
            busy |= slider.step(dt);
        }
        for spring in self.choices.values_mut() {
            busy |= spring.step(dt);
        }
        if self.seen() {
            let wanted: Vec<&'static str> = self.placed.iter().map(|p| p.name).collect();
            for name in wanted {
                if let Some(part) = self.parts.get_mut(name) {
                    busy |= part.update(shell, dt);
                }
            }
        }
        busy
    }

    fn side_rect(&self) -> [f32; 4] {
        let w = if self.slim { 68.0 } else { 270.0 };
        [self.rect[0], self.rect[1], w, self.rect[3]]
    }

    fn plate_rect(&self) -> [f32; 4] {
        let side = self.side_rect();
        let gap = if self.slim { 22.0 } else { 52.0 };
        let x = side[0] + side[2] + gap;
        [x, self.rect[1], self.rect[0] + self.rect[2] - x, self.rect[3]]
    }

    fn hit_at(&self, p: [f32; 2]) -> Option<Hit> {
        let side = self.side_rect();
        let local = [p[0] - side[0], p[1] - side[1]];
        if let Some((hit, _)) = self.side_hits.iter().find(|(_, r)| inside(*r, local)) {
            return Some(hit.clone());
        }
        let plate = self.plate_rect();
        let local = [p[0] - plate[0], p[1] - plate[1]];
        if let Some((hit, _)) = self.page_hits.iter().find(|(_, r)| inside(*r, local)) {
            return Some(hit.clone());
        }
        if inside(self.view, local) {
            let content = self.to_content(p);
            if let Some((hit, _)) = self.content_hits.iter().rev().find(|(_, r)| inside(*r, content)) {
                return Some(hit.clone());
            }
        }
        None
    }

    fn to_content(&self, p: [f32; 2]) -> [f32; 2] {
        let plate = self.plate_rect();
        [p[0] - plate[0] - self.view[0], p[1] - plate[1] - self.view[1] + self.scroll.value]
    }

    fn part_under(&self, content: [f32; 2]) -> Option<(&'static str, [f32; 4])> {
        self.placed.iter().find(|p| inside(p.rect, content)).map(|p| (p.name, p.rect))
    }

    /// Whether there is something to scroll at this point.
    pub fn scrolls(&self, p: [f32; 2]) -> bool {
        let plate = self.plate_rect();
        let paper = self.part_under(self.to_content(p)).is_some_and(|(name, _)| name == "pad");
        !paper && self.content_height > self.view_height && inside(self.view, [p[0] - plate[0], p[1] - plate[1]])
    }

    pub fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        // The parts of popups take what falls on them.
        let content = self.pointer.at.map(|p| self.to_content(p));
        // A line on the paper stays on it until the pen is lifted.
        if let Some(content) = content
            && let Some(rect) = self.placed.iter().find(|p| p.name == "pad").map(|p| p.rect)
            && let Some(pad) = self.parts.get_mut("pad").filter(|p| p.busy())
        {
            let inner = match input {
                Input::Move(_) => Input::Move([content[0] - rect[0], content[1] - rect[1]]),
                other => other,
            };
            pad.input(shell, inner);
            return true;
        }
        let plate = self.plate_rect();
        let in_view = self.pointer.at.is_some_and(|p| inside(self.view, [p[0] - plate[0], p[1] - plate[1]]));
        if let Some(content) = content.filter(|_| in_view)
            && let Some((name, rect)) = self.part_under(content)
            && let Some(part) = self.parts.get_mut(name)
        {
            let inner = match input {
                Input::Move(_) => Input::Move([content[0] - rect[0], content[1] - rect[1]]),
                other => other,
            };
            if part.input(shell, inner) && !matches!(input, Input::Move(_)) {
                return true;
            }
        }
        // The sliders follow the hand while they are held.
        let ids = self.shown_sliders.clone();
        for id in ids {
            let content_input = match input {
                Input::Move(p) => Input::Move(self.to_content(p)),
                other => other,
            };
            let Some((slider, _)) = self.sliders.get_mut(&id) else { continue };
            if !in_view && !slider.held() && !matches!(input, Input::Release(_)) {
                continue;
            }
            if let Some(slid) = slider.input(content_input) {
                self.slide(shell, id, slid);
                return true;
            }
        }
        match input {
            Input::Press(LEFT) => {
                self.pressed = self.pointer.at.and_then(|p| self.hit_at(p));
                let keep = match &self.pressed {
                    Some(Hit::Entry(row)) => Some(*row),
                    _ => None,
                };
                if let Some((row, text)) = self.commit_editing_from(keep) {
                    self.take_text(shell, row, text);
                }
                if !matches!(self.pressed, Some(Hit::Search)) {
                    self.searching = false;
                }
                if let Some(Hit::Entry(row)) = self.pressed.clone() {
                    self.edit(shell, row);
                }
                if matches!(self.pressed, Some(Hit::Search)) {
                    self.searching = true;
                }
            }
            Input::Release(LEFT) => {
                let over = self.pointer.at.and_then(|p| self.hit_at(p));
                let pressed = self.pressed.take();
                if let Some(hit) = pressed.filter(|h| Some(h) == over.as_ref()) {
                    self.act(shell, hit);
                } else if over.is_none()
                    && let Some(p) = self.pointer.at
                    && !inside(self.side_rect(), p)
                    && !inside(self.plate_rect(), p)
                {
                    shell.panels.borrow_mut().close();
                }
            }
            Input::Scroll { dy, fingers } => {
                if in_view {
                    let most = (self.content_height - self.view_height).max(0.0);
                    let step = crate::ui::input::scrolled(dy, fingers, 60.0);
                    let next = (self.scroll.target + step).clamp(0.0, most);
                    self.scroll.set(next);
                    if fingers {
                        self.scroll.jump(next);
                    }
                }
            }
            _ => {}
        }
        true
    }

    fn slide(&mut self, shell: &Shell, id: usize, slid: Slid) {
        let Some(row) = self.row(id) else { return };
        let Kind::Slider(range) = &row.kind else { return };
        if !row.is_live(shell) {
            return;
        }
        let range = *range;
        let range = &range;
        let now = number(&self.read(shell, row));
        let next = match slid {
            Slid::Moved(part) => Some(at(range, part)),
            Slid::Turned(way) => turn(range, now, way),
            Slid::Dropped => {
                if let Some((_, held)) = self.sliders.get_mut(&id) {
                    *held = None;
                }
                None
            }
        };
        let integer = range.step >= 1.0 && range.from.fract() == 0.0;
        if let Some(next) = next {
            if let (Slid::Moved(_), Some((_, held))) = (&slid, self.sliders.get_mut(&id)) {
                *held = Some(next);
            }
            if next != now {
                let value = if integer { Value::Integer(next.round() as i64) } else { Value::Float(next) };
                self.write(shell, id, value);
            }
        }
    }

    fn edit(&mut self, shell: &Shell, row: usize) {
        let Some(found) = self.row(row) else { return };
        let (text, once) = match found.kind {
            Kind::Text(_) => (self.read(shell, found).as_str().unwrap_or_default().to_owned(), false),
            Kind::List(_) => (String::new(), true),
            _ => return,
        };
        let mut field = Field::default();
        field.set(&text);
        self.editing = Some(Editing { row, field, once });
    }

    fn act(&mut self, shell: &Shell, hit: Hit) {
        match hit {
            Hit::Page(name) => self.pick(name),
            Hit::Tab(i) => {
                if let Some(top) = self.section_tops.get(i) {
                    let most = (self.content_height - self.view_height).max(0.0);
                    self.scroll.set((top - 4.0).clamp(0.0, most));
                }
            }
            Hit::Row(id) => {
                if let Some(row) = self.row(id)
                    && row.is_live(shell)
                {
                    let now = self.read(shell, row).as_bool().unwrap_or(false);
                    self.write(shell, id, Value::Boolean(!now));
                }
            }
            Hit::Choice(id, i) => {
                if let Some(row) = self.row(id)
                    && let Kind::Choice(options) = row.kind
                {
                    self.write(shell, id, Value::String(options[i].0.into()));
                }
            }
            Hit::Check(id, i) => {
                if let Some(row) = self.row(id)
                    && let Kind::Checks(options, least) = row.kind
                {
                    let now = names(&self.read(shell, row));
                    let name = options[i].0;
                    let mut next: Vec<String> = if now.iter().any(|n| n == name) {
                        now.iter().filter(|n| *n != name).cloned().collect()
                    } else {
                        let mut more = now.clone();
                        more.push(name.into());
                        more
                    };
                    if next.len() >= least {
                        // In the order of the options, then those it does not know.
                        let known: Vec<String> = options.iter().map(|(n, _)| (*n).to_owned()).filter(|n| next.contains(n)).collect();
                        next.retain(|n| !options.iter().any(|(k, _)| k == n));
                        let all: Vec<Value> = known.into_iter().chain(next).map(Value::String).collect();
                        self.write(shell, id, Value::Array(all));
                    }
                }
            }
            Hit::Remove(id, i) => {
                if let Some(row) = self.row(id) {
                    let mut now = names(&self.read(shell, row));
                    if i < now.len() {
                        now.remove(i);
                        self.write(shell, id, Value::Array(now.into_iter().map(Value::String).collect()));
                    }
                }
            }
            Hit::Button(id) => {
                if let Some(row) = self.row(id)
                    && let Kind::Button(_, run) = row.kind
                {
                    run(shell);
                }
            }
            Hit::Reset(id) => {
                if let Some(row) = self.row(id) {
                    let key = row.key;
                    self.prefs.reset(key);
                }
            }
            Hit::Copy(id) => {
                if let Some(row) = self.row(id)
                    && let Kind::Need(name) = row.kind
                {
                    let text = shell.health.borrow().remedy(shell, name).text;
                    copy(&text);
                    self.copied = Some((id, Instant::now()));
                }
            }
            Hit::Mend(id) => {
                if let Some(row) = self.row(id)
                    && let Kind::Need(name) = row.kind
                {
                    shell.health.borrow_mut().mend(shell, name);
                }
            }
            Hit::InstallAll => shell.health.borrow_mut().mend_all(shell),
            Hit::Tube(i) => shell.change_look(LookChange::Pick(i)),
            Hit::Opener(id) => {
                if let Some(row) = self.row(id)
                    && let Kind::Opener(name) = row.kind
                {
                    self.opener = if self.opener.as_deref() == Some(name) { None } else { Some(name.into()) };
                }
            }
            Hit::Program(id, program) => {
                if let Some(row) = self.row(id)
                    && let Kind::Opener(name) = row.kind
                {
                    shell.ask(Request::Default { kind: name.into(), program: Some(program) });
                    self.opener = None;
                }
            }
            Hit::Search | Hit::Entry(_) => {}
        }
    }

    pub fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        if let Some(editing) = &mut self.editing {
            if key.sym == Keysym::Escape {
                let row = editing.row;
                let back = self.row(row).map(|r| self.read(shell, r)).and_then(|v| v.as_str().map(str::to_owned));
                let editing = self.editing.as_mut().expect("editing");
                // The first one only gives up the change.
                if !editing.once && back.as_deref() != Some(editing.field.text.as_str()) {
                    editing.field.set(back.as_deref().unwrap_or_default());
                } else {
                    self.editing = None;
                }
                return true;
            }
            if shortcut(key, 'v') {
                shell.panels.borrow_mut().awaits = true;
                crate::parts::memo::fetch(shell);
                return true;
            }
            if editing.field.key(key) == Edit::Accepted {
                let (row, text, once) = (editing.row, editing.field.text.trim().to_owned(), editing.once);
                if once {
                    editing.field.clear();
                } else {
                    self.editing = None;
                }
                self.take_text(shell, row, text);
            }
            return true;
        }
        if self.searching {
            match key.sym {
                Keysym::Escape => {
                    if self.search.text.is_empty() {
                        shell.panels.borrow_mut().close();
                    }
                    self.search.clear();
                    self.searching = false;
                }
                Keysym::Down | Keysym::Up | Keysym::Tab | Keysym::ISO_Left_Tab => {
                    self.searching = false;
                    return self.key(shell, key);
                }
                _ => {
                    if self.search.key(key) == Edit::Changed {
                        self.scroll.jump(0.0);
                    }
                }
            }
            return true;
        }
        match key.sym {
            Keysym::Escape => shell.panels.borrow_mut().close(),
            Keysym::Down | Keysym::Tab => self.step(shell, 1),
            Keysym::Up | Keysym::ISO_Left_Tab => self.step(shell, -1),
            Keysym::Page_Down => self.scroll.set((self.scroll.target + self.view_height * 0.8).min((self.content_height - self.view_height).max(0.0))),
            Keysym::Page_Up => self.scroll.set((self.scroll.target - self.view_height * 0.8).max(0.0)),
            _ => {
                let printable = key.text.as_ref().is_some_and(|t| !t.is_empty() && t.chars().all(|c| !c.is_control()));
                if printable && !self.slim && !key.ctrl {
                    self.searching = true;
                    self.search.key(key);
                    self.scroll.jump(0.0);
                } else {
                    return false;
                }
            }
        }
        true
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, area: [f32; 2], [left, top]: [f32; 2]) {
        let theme = &shell.theme;
        let warm = self.progress.value.clamp(0.0, 1.0);
        // The windows step back behind the settings.
        let edge = shell.thickness();
        paint.rect([left + edge, top, area[0] - 2.0 * edge, area[1] - top - edge], alpha(theme.surface, 0.6 * warm), shell.config.frame.rounding as f32);
        self.draw_side(shell, paint, passes);
        self.draw_plate(shell, paint, passes);
        // A wire goes from the name of the page to its plate.
        if warm > 0.4 {
            let side = self.side_rect();
            let y = if self.query().is_empty() { self.mark.value + ENTRY / 2.0 } else { 30.0 };
            let y = y.clamp(20.0, side[3] - 20.0);
            let from = [side[0] + side[2], side[1] + y, 0.0, 0.0];
            let route = crate::views::wire::path(from, self.plate_rect(), crate::views::wire::Style { leash: true, ..Default::default() });
            let tone = if self.pointer.at.is_some_and(|p| inside(self.plate_rect(), p)) { theme.accent } else { theme.text_dim };
            crate::views::wire::draw(shell, paint, &route, tone, warm, None);
        }
    }

    fn draw_side(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>) {
        let theme = &shell.theme;
        let rect = self.side_rect();
        let slim = self.slim;
        let searching = !self.query().is_empty();
        let current = self.current;
        let order = self.order(shell);
        let mut hits = Vec::new();
        let local_pointer = self.pointer.at.map(|p| [p[0] - rect[0], p[1] - rect[1]]);
        let pages = &self.pages;
        let search = &mut self.search;
        let search_focused = self.searching;
        let mark = &mut self.mark;
        let badge = shell.health.borrow().lacking_names(shell).len();
        self.side.draw(paint, passes, theme, &shell.look, rect, |paint, _| {
            let w = rect[2];
            Plate::default().draw(paint, theme, shell.look.drift, [0.0, 0.0, w, rect[3]]);
            let mut y = 10.0;
            if !slim {
                let tone = if search_focused { theme.accent } else { theme.dull() };
                paint.centered("search", Font::icons(22.0), [14.0, 12.0, 24.0, 36.0], tone);
                search.draw(paint, theme, [44.0, 12.0, w - 56.0, 36.0], 1.0, "Find a setting", search_focused);
                hits.push((Hit::Search, [10.0, 8.0, w - 20.0, 44.0]));
                rule(paint, theme, 0.0, 58.0, w, false);
                y = 60.0;
            }
            // On a low screen the names stand closer.
            let count = order.iter().filter(|n| GROUPS.iter().any(|g| g.pages.contains(n))).count().max(1);
            let titles = if slim { 0 } else { GROUPS.iter().filter(|g| g.pages.iter().any(|n| order.contains(n))).count() };
            let entry_h = ((rect[3] - y - 10.0 - titles as f32 * GROUP_TITLE) / count as f32).min(ENTRY);
            // Where the current one is, so that its light lies under its name.
            {
                let mut at = y;
                for (gi, group) in GROUPS.iter().enumerate() {
                    let shown: Vec<&&str> = group.pages.iter().filter(|n| order.contains(n)).collect();
                    if shown.is_empty() {
                        continue;
                    }
                    if !slim {
                        at += GROUP_TITLE;
                    }
                    let _ = gi;
                    for name in shown {
                        if *name == current {
                            mark.set(at);
                            if mark.value == 0.0 {
                                mark.jump(at);
                            }
                        }
                        at += entry_h;
                    }
                }
            }
            if !searching && order.contains(&current) {
                charge(paint, theme, shell.look.drift, [8.0, mark.value, w - 16.0, entry_h], RADIUS);
            }
            for (gi, group) in GROUPS.iter().enumerate() {
                let shown: Vec<&Page> = group.pages.iter().filter(|n| order.contains(n)).filter_map(|n| pages.iter().find(|p| p.name == *n)).collect();
                if shown.is_empty() {
                    continue;
                }
                if slim {
                    if gi > 0 {
                        paint.rect([16.0, y, w - 32.0, 1.0], theme.edge(), 0.0);
                    }
                } else {
                    paint.label(&group.title.to_uppercase(), Font::mono(13.0), 20.0, y + 12.0, theme.text_dim);
                    y += GROUP_TITLE;
                }
                for page in shown {
                    let entry = [0.0, y, w, entry_h];
                    let active = page.name == current && !searching;
                    let hovered = local_pointer.is_some_and(|p| inside(entry, p));
                    // The light is there while it runs.
                    let lit = !searching && (mark.value - y).abs() < entry_h / 2.0;
                    if hovered && !active {
                        paint.rect([8.0, y, w - 16.0, entry_h], theme.hover(), RADIUS);
                    }
                    let ink = if lit { theme.surface } else if active { theme.accent } else if hovered { theme.text } else { theme.dull() };
                    paint.centered(page.icon, Font::icons(22.0), [20.0, y, 28.0, entry_h], ink);
                    if !slim {
                        let text = if lit { theme.surface } else if active || hovered { theme.text } else { theme.dull() };
                        paint.with_clip([58.0, y, w - 58.0 - 44.0, entry_h], |paint| {
                            let size = paint.measure(&page.title.to_uppercase(), Font::mono(LETTERS));
                            paint.label(&page.title.to_uppercase(), Font::mono(LETTERS), 58.0, y + (entry_h - size[1]) / 2.0, text);
                        });
                    }
                    let count = if page.badge.is_some() { badge } else { 0 };
                    if count > 0 {
                        let text = count.to_string();
                        let size = paint.measure(&text, Font::mono(if slim { 13.0 } else { LETTERS }));
                        let x = if slim { w - 22.0 } else { w - size[0] - 22.0 };
                        paint.label(&text, Font::mono(if slim { 13.0 } else { LETTERS }), x, y + (if slim { 4.0 } else { (entry_h - size[1]) / 2.0 }), theme.error);
                    }
                    hits.push((Hit::Page(page.name), entry));
                    y += entry_h;
                }
            }
        });
        self.side_hits = hits;
    }

    fn draw_plate(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>) {
        let theme = &shell.theme;
        let rect = self.plate_rect();
        let w = rect[2];
        let query = self.query().to_owned();
        let searching = !query.is_empty();
        // What the page shows: sections with their rows, or what was found.
        let found = if searching { pages::find(&self.pages, shell, &query) } else { Vec::new() };
        let page = self.pages.iter().find(|p| p.name == self.current).unwrap_or(&self.pages[0]);
        let whole = !searching && page.source.is_some();
        let sections: Vec<(String, Vec<&Row>)> = if searching {
            found.iter().map(|(_, title, rows)| (title.clone(), rows.clone())).collect()
        } else {
            page.visible(shell).map(|(s, rows)| (s.title.to_owned(), rows)).collect()
        };
        // Pages that are found by their names only.
        let found_pages: Vec<(&'static str, &'static str)> = found.iter().filter(|(_, _, rows)| rows.is_empty()).map(|(p, _, _)| (p.name, p.title)).collect();
        let count: usize = sections.iter().map(|(_, rows)| rows.len()).sum::<usize>() + found_pages.len();
        let tabs = !searching && !whole && sections.len() > 1;
        let line_y = if tabs { 108.0 } else { 72.0 };
        let trouble = self.prefs.trouble.clone();
        let trouble_h = if trouble.is_empty() { 0.0 } else { paint.layout(&trouble, Font::mono(14.0), Some(w - 44.0)).height + 16.0 };
        let view = [18.0, line_y + 8.0 + trouble_h, w - 36.0, rect[3] - line_y - 18.0 - trouble_h];
        self.view = view;
        self.view_height = view[3];
        let icon = if searching { "search" } else { page.icon };
        let title = if searching { format!("{count} found") } else { page.title.to_owned() };
        let page_name = page.name;
        let source = page.source;

        // The layout of the content, then the drawing.
        let mut page_hits = Vec::new();
        let mut content_hits = Vec::new();
        let mut placed = Vec::new();
        let mut tops = Vec::new();
        let pointer = self.pointer.at.map(|p| self.to_content(p));
        let pointer_page = self.pointer.at.map(|p| [p[0] - rect[0], p[1] - rect[1]]);
        let in_view = pointer_page.is_some_and(|p| inside(view, p));
        let pointer = pointer.filter(|_| in_view);
        let scroll = self.scroll.value;
        let current_tab = {
            let mut last = 0;
            for (i, top) in self.section_tops.iter().enumerate() {
                if *top <= scroll + 40.0 {
                    last = i;
                }
            }
            last
        };
        let mut content_height = 0.0;
        let pressed = self.pressed.clone();
        let opener = self.opener.clone();
        let copied = self.copied.map(|(id, _)| id);
        let editing_row = self.editing.as_ref().map(|e| e.row);
        // Rows that need their widgets before the drawing borrows the rest.
        for (_, rows) in &sections {
            for row in rows {
                match row.kind {
                    Kind::Switch => {
                        self.toggles.entry(id(row)).or_insert_with(Toggle::new);
                    }
                    Kind::Slider(_) => {
                        self.sliders.entry(id(row)).or_insert_with(|| (Slider::new(), None));
                    }
                    Kind::Choice(_) => {
                        self.choices.entry(id(row)).or_insert_with(|| Spring::new(-1.0, 560.0, 36.0).precision(0.002));
                    }
                    Kind::Part(name, _) => {
                        if !self.parts.contains_key(name)
                            && let Some((part, _)) = crate::parts::make(shell, name, 929.0, 620.0)
                        {
                            self.parts.insert(name, part);
                        }
                    }
                    _ => {}
                }
            }
        }
        if let Some(name) = source.filter(|_| whole)
            && !self.parts.contains_key(name)
            && let Some((part, _)) = crate::parts::make(shell, name, 929.0, 620.0)
        {
            self.parts.insert(name, part);
        }
        self.shown_sliders = if whole {
            Vec::new()
        } else {
            sections.iter().flat_map(|(_, rows)| rows.iter()).filter(|r| matches!(r.kind, Kind::Slider(_))).map(|r| id(r)).collect()
        };
        let values: HashMap<usize, Value> = sections.iter().flat_map(|(_, rows)| rows.iter()).map(|row| (id(row), self.read(shell, row))).collect();
        let prefs = &self.prefs;
        let toggles = &mut self.toggles;
        let sliders = &mut self.sliders;
        let choices = &mut self.choices;
        let parts = &mut self.parts;
        let editing = &mut self.editing;
        let health = shell.health.borrow();
        let section_tops_old = self.section_tops.clone();
        self.plate.draw(paint, passes, theme, &shell.look, rect, |paint, passes| {
            Plate { bright: true, ..Plate::default() }.draw(paint, theme, shell.look.drift, [0.0, 0.0, w, rect[3]]);
            paint.centered(icon, Font::icons(40.0), [22.0, 16.0, 44.0, TITLE], theme.accent);
            let font = Font::mono(LETTERS * 2.0);
            paint.with_clip([78.0, 16.0, w - 78.0 - 60.0, TITLE], |paint| {
                let size = paint.measure(&title.to_uppercase(), font);
                paint.label(&title.to_uppercase(), font, 78.0, 16.0 + (TITLE - size[1]) / 2.0, theme.text);
            });
            if tabs {
                let mut x = 18.0;
                for (i, (name, _)) in sections.iter().enumerate() {
                    let text = name.to_uppercase();
                    let tw = paint.measure(&text, Font::mono(LETTERS))[0] + 24.0;
                    let r = [x, TABS_Y, tw, 32.0];
                    if i == current_tab {
                        charge(paint, theme, shell.look.drift, r, RADIUS);
                    } else if pointer_page.is_some_and(|p| inside(r, p)) {
                        paint.rect(r, theme.hover(), RADIUS);
                    }
                    paint.centered(&text, Font::mono(LETTERS), r, if i == current_tab { theme.surface } else { theme.dull() });
                    page_hits.push((Hit::Tab(i), r));
                    x += tw + 4.0;
                    if x > w - 40.0 {
                        break;
                    }
                }
            }
            rule(paint, theme, 14.0, line_y, w - 28.0, false);
            if !trouble.is_empty() {
                let layout = paint.layout(&trouble, Font::mono(14.0), Some(w - 44.0));
                paint.draw_layout(&layout, 22.0, line_y + 8.0, theme.error);
            }
            if whole {
                if let Some(part) = source.and_then(|name| parts.get_mut(name)) {
                    let r = [0.0, 0.0, view[2], view[3]];
                    paint.with_clip(view, |paint| paint.with_origin([view[0], view[1]], |paint| part.draw(shell, paint, passes, [r[2], r[3]])));
                    placed.push(Placed { name: source.unwrap_or_default(), rect: r });
                }
                content_height = view[3];
                return;
            }
            paint.with_clip(view, |paint| {
                paint.with_origin([view[0], view[1] - scroll], |paint| {
                    let width = view[2] - 8.0;
                    let narrow = width < 560.0;
                    let mut y = 0.0;
                    for (title, _) in &found_pages {
                        let r = [0.0, y, width, 56.0];
                        Plate::quiet().draw(paint, theme, shell.look.drift, r);
                        paint.label(&title.to_uppercase(), Font::mono(LETTERS), 18.0, y + 18.0, theme.text);
                        paint.centered("chevron_right", Font::icons(22.0), [width - 44.0, y, 30.0, 56.0], theme.dull());
                        content_hits.push((Hit::Page(found_pages.iter().find(|(_, t)| t == title).map(|(n, _)| *n).unwrap_or("appearance")), r));
                        y += 56.0 + SECTION_GAP;
                    }
                    for (title, rows) in &sections {
                        tops.push(y);
                        let text = title.to_uppercase();
                        let size = paint.label(&text, Font::mono(LETTERS), 0.0, y + 6.0, theme.dull());
                        paint.rect([size[0] + 14.0, y + 15.0, width - size[0] - 14.0, 1.0], alpha(theme.edge(), 0.6), 0.0);
                        y += 34.0;
                        let plate_top = y;
                        // Heights first, so that the plate is drawn under the rows.
                        let heights: Vec<f32> = rows.iter().map(|row| row_height(paint, shell, &health, row, width, narrow, &values, opener.as_deref())).collect();
                        let total: f32 = heights.iter().sum();
                        paint.outline([0.0, plate_top, width, total], alpha(theme.low, 0.6), theme.edge(), 1.0, 10.0);
                        for (i, row) in rows.iter().enumerate() {
                            let h = heights[i];
                            let r = [0.0, y, width, h];
                            if i > 0 {
                                paint.rect([14.0, y, width - 28.0, 1.0], alpha(theme.edge(), 0.5), 0.0);
                            }
                            let ctx = RowContext {
                                shell,
                                theme,
                                health: &health,
                                prefs,
                                value: values.get(&id(row)).cloned().unwrap_or(Value::Boolean(false)),
                                pointer,
                                pressed: pressed.as_ref(),
                                narrow,
                                opener: opener.as_deref(),
                                copied: copied == Some(id(row)),
                                editing: if editing_row == Some(id(row)) { editing.as_mut().map(|e| &mut e.field) } else { None },
                            };
                            draw_row(paint, passes, ctx, row, r, toggles, sliders, choices, parts, &mut content_hits, &mut placed);
                            y += h;
                        }
                        y += SECTION_GAP;
                    }
                    if sections.is_empty() && found_pages.is_empty() && searching {
                        paint.centered("NOTHING FOUND", Font::mono(LETTERS), [0.0, 60.0, width, 30.0], theme.dull());
                    }
                    content_height = y + 20.0;
                });
            });
            // How far it is.
            if content_height > view[3] + 1.0 {
                let part = view[3] / content_height;
                let at = scroll / content_height;
                paint.rect([w - 11.0, view[1] + at * view[3], 3.0, part * view[3]], theme.text_dim, 1.5);
            }
        });
        drop(health);
        let _ = (section_tops_old, page_name);
        self.page_hits = page_hits;
        self.content_hits = content_hits;
        self.placed = placed;
        self.section_tops = tops;
        self.content_height = content_height;
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        self.side.free(renderer);
        self.plate.free(renderer);
        for part in self.parts.values_mut() {
            part.free(renderer);
        }
    }
}

/// What a row needs to be drawn.
struct RowContext<'a> {
    shell: &'a Shell,
    theme: &'a Theme,
    health: &'a health::Health,
    prefs: &'a Prefs,
    value: Value,
    pointer: Option<[f32; 2]>,
    pressed: Option<&'a Hit>,
    narrow: bool,
    opener: Option<&'a str>,
    copied: bool,
    editing: Option<&'a mut Field>,
}

fn side_width(row: &Row, width: f32, narrow: bool) -> f32 {
    if row.below(narrow) {
        width - 32.0
    } else if row.wide {
        (width * 0.64).min(470.0)
    } else {
        (width * 0.48).min(330.0)
    }
}

/// The name and the detail of a row, in the room left by its control.
fn head_layout(paint: &mut Paint, shell: &Shell, health: &health::Health, row: &Row, width: f32) -> (f32, Option<std::rc::Rc<crate::ui::text::Layout>>) {
    let detail = match row.kind {
        Kind::Need(name) => health.tell(shell, name),
        _ => row.detail_text(shell),
    };
    let layout = (!detail.is_empty()).then(|| paint.layout(&detail, Font::mono(14.0), Some(width.max(40.0))));
    let lines = layout.as_ref().map_or(0.0, |l| l.height);
    (24.0 + lines + 20.0, layout)
}

fn control_width(row: &Row, width: f32, narrow: bool) -> f32 {
    match row.kind {
        Kind::Switch => toggle::SIZE[0] + 8.0,
        Kind::Button(..) => 140.0,
        Kind::Need(_) => 200.0,
        Kind::Opener(_) => (width * 0.42).min(260.0),
        _ => side_width(row, width, narrow),
    }
}

fn control_height(paint: &mut Paint, shell: &Shell, row: &Row, width: f32, value: &Value, opener: Option<&str>) -> f32 {
    match &row.kind {
        Kind::Switch => toggle::SIZE[1],
        Kind::Slider(_) => 36.0,
        Kind::Choice(_) | Kind::Text(_) | Kind::Button(..) | Kind::Need(_) => 34.0,
        Kind::List(_) => names(value).len() as f32 * 40.0 + 34.0,
        Kind::Checks(options, _) => flow(paint, options.iter().map(|(_, t)| t.to_uppercase()), width, 34.0 + 26.0).1,
        Kind::Tubes => tubes_height(width),
        Kind::Part(_, tall) => tall(shell),
        Kind::Opener(name) => {
            if opener == Some(*name) {
                let programs = shell.openers.iter().find(|o| o.id == *name).map(|o| o.programs.iter().map(|p| p.name.clone()).collect::<Vec<_>>()).unwrap_or_default();
                36.0 + 14.0 + flow(paint, programs.into_iter(), width - 34.0, 34.0 + 24.0).1
            } else {
                36.0
            }
        }
        Kind::Summary => 78.0,
    }
}

fn row_height(paint: &mut Paint, shell: &Shell, health: &health::Health, row: &Row, width: f32, narrow: bool, values: &HashMap<usize, Value>, opener: Option<&str>) -> f32 {
    let value = values.get(&id(row)).cloned().unwrap_or(Value::Boolean(false));
    match row.kind {
        Kind::Part(_, tall) => return tall(shell),
        Kind::Summary => return 78.0,
        Kind::Opener(name) => {
            let opened = opener == Some(name);
            let head_w = width - 36.0 - control_width(row, width, narrow) - 16.0;
            let detail = opener_detail(shell, name);
            let lines = if detail.is_empty() { 0.0 } else { paint.layout(&detail, Font::mono(14.0), Some(head_w.max(40.0))).height };
            let head = (24.0 + lines + 20.0).max(60.0);
            return head + if opened { control_height(paint, shell, row, width, &value, opener) - 36.0 + 14.0 } else { 0.0 };
        }
        _ => {}
    }
    let below = row.below(narrow);
    let control_w = control_width(row, width, narrow);
    let head_w = if below { width - 18.0 - 40.0 } else { width - control_w - 24.0 - 18.0 - 40.0 };
    let (head, _) = head_layout(paint, shell, health, row, head_w);
    let control = control_height(paint, shell, row, if below { width - 32.0 } else { control_w }, &value, opener);
    if below { head + control + 14.0 } else { head.max(60.0) }
}

/// Lays chips out in lines: where each one goes and the height of all.
fn flow(paint: &mut Paint, labels: impl Iterator<Item = String>, width: f32, pad: f32) -> (Vec<[f32; 4]>, f32) {
    let mut rects = Vec::new();
    let (mut x, mut y) = (0.0, 0.0);
    for label in labels {
        let w = (paint.measure(&label, Font::mono(LETTERS))[0] + pad).min(width);
        if x > 0.0 && x + w > width {
            x = 0.0;
            y += 40.0;
        }
        rects.push([x, y, w, 34.0]);
        x += w + 6.0;
    }
    let height = if rects.is_empty() { 0.0 } else { y + 34.0 };
    (rects, height)
}

const TUBE_GROUPS: [(&str, &str); 4] = [("wall", "From the wallpaper"), ("quiet", "Quiet"), ("known", "Well known"), ("vivid", "Vivid")];

fn tube_columns(width: f32) -> usize {
    if width < 480.0 { 2 } else { 3 }
}

fn tubes_height(width: f32) -> f32 {
    let columns = tube_columns(width);
    TUBE_GROUPS
        .iter()
        .map(|(group, _)| {
            let n = TUBES.iter().filter(|t| t.group == *group).count();
            let lines = n.div_ceil(columns) as f32;
            22.0 + lines * 92.0 + (lines - 1.0).max(0.0) * 8.0 + 8.0
        })
        .sum()
}

fn opener_detail(shell: &Shell, name: &str) -> String {
    let Some(opener) = shell.openers.iter().find(|o| o.id == name) else { return String::new() };
    let program = opener.program.as_ref().map(|p| p.name.clone()).unwrap_or_default();
    let state = match opener.choice {
        Choice::Set => String::new(),
        Choice::Part => format!("Opens {} of {} types. Choose it again to give it all", opener.opens, opener.total),
        Choice::Missing => format!("{program} is not installed any more"),
        Choice::Nobody => {
            if program.is_empty() { "Nothing opens it".into() } else { "Nobody chose it, the system takes what it finds".into() }
        }
    };
    [state, opener.note.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n")
}

fn over(pointer: Option<[f32; 2]>, rect: [f32; 4]) -> bool {
    pointer.is_some_and(|p| inside(rect, p))
}

#[allow(clippy::too_many_arguments)]
fn draw_row(
    paint: &mut Paint,
    passes: &mut Vec<Pass>,
    ctx: RowContext,
    row: &Row,
    r: [f32; 4],
    toggles: &mut HashMap<usize, Toggle>,
    sliders: &mut HashMap<usize, (Slider, Option<f64>)>,
    choices: &mut HashMap<usize, Spring>,
    parts: &mut HashMap<&'static str, Box<dyn Part>>,
    hits: &mut Vec<(Hit, [f32; 4])>,
    placed: &mut Vec<Placed>,
) {
    let RowContext { shell, theme, health, prefs, value, pointer, pressed, narrow, opener, copied, editing } = ctx;
    let [x, y, w, h] = r;
    let key = id(row);
    let live = row.is_live(shell);
    let fade = if live { 1.0 } else { 0.45 };
    let dim = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * fade];
    let hovered = over(pointer, r);
    match row.kind {
        Kind::Part(name, _) => {
            if let Some(part) = parts.get_mut(name) {
                paint.with_origin([x, y], |paint| part.draw(shell, paint, passes, [w, h]));
                placed.push(Placed { name, rect: r });
            }
            return;
        }
        Kind::Summary => {
            draw_summary(paint, shell, theme, health, r, pointer, pressed, hits);
            return;
        }
        Kind::Opener(name) => {
            draw_opener(paint, shell, theme, name, key, r, pointer, opener == Some(name), hits);
            return;
        }
        _ => {}
    }
    if hovered && live {
        paint.rect([x + 4.0, y + 4.0, w - 8.0, h - 8.0], alpha(theme.hover(), 0.45), RADIUS);
    }
    let below = row.below(narrow);
    let control_w = control_width(row, w, narrow);
    let head_w = if below { w - 18.0 - 40.0 } else { w - control_w - 24.0 - 18.0 - 40.0 };
    let (head_h, detail) = head_layout(paint, shell, health, row, head_w);
    let lines = detail.as_ref().map_or(0.0, |l| l.height);
    let names_h = 24.0 + lines;
    let head_box = if below { head_h } else { h };
    let top = y + (head_box - names_h) / 2.0;
    paint.with_clip([x + 18.0, y, head_w.max(0.0), h], |paint| {
        paint.label(&row.title.to_uppercase(), Font::mono(LETTERS), x + 18.0, top + 2.0, dim(theme.text));
        if let Some(layout) = &detail {
            let tone = match row.kind {
                Kind::Need(name) if !matches!(health.state(shell, name).as_str(), "ok" | "login" | "") => theme.error,
                _ => theme.dull(),
            };
            paint.draw_layout(layout, x + 18.0, top + 24.0, dim(tone));
        }
    });
    // What is not as it comes has a mark, and a key that brings it back.
    if !row.key.is_empty() && prefs.changed(row.key) {
        paint.rect([x + 5.0, y + 20.0, 3.0, (head_box - 40.0).max(6.0)], theme.accent, 1.5);
        if hovered {
            let reset = [x + 18.0 + head_w + 4.0, y + (head_box - 32.0) / 2.0, 32.0, 32.0];
            let on = over(pointer, reset);
            paint.centered("restart_alt", Font::icons(20.0), reset, if on { theme.text } else { theme.accent });
            hits.push((Hit::Reset(key), reset));
        }
    }
    let control_h = match row.kind {
        Kind::Switch => toggle::SIZE[1],
        Kind::Slider(_) => 36.0,
        Kind::List(_) => names(&value).len() as f32 * 40.0 + 34.0,
        Kind::Checks(options, _) => flow(paint, options.iter().map(|(_, t)| t.to_uppercase()), control_w, 60.0).1,
        Kind::Tubes => tubes_height(control_w),
        _ => 34.0,
    };
    let c = if below {
        [x + 16.0, y + head_h, control_w, control_h]
    } else {
        [x + w - control_w - 16.0, y + (h - control_h) / 2.0, control_w, control_h]
    };
    match row.kind {
        Kind::Switch => {
            let checked = value.as_bool().unwrap_or(false);
            if let Some(toggle) = toggles.get_mut(&key) {
                toggle.keep(checked);
                toggle.draw(paint, theme, [c[0] + 4.0, c[1]], checked, pressed == Some(&Hit::Row(key)), fade);
            }
            if live {
                hits.push((Hit::Row(key), r));
            }
        }
        Kind::Slider(ref range) => {
            let now = number(&value);
            if let Some((slider, held)) = sliders.get_mut(&key) {
                let shown = if slider.held() { held.unwrap_or(now) } else { now };
                let level = level(range, shown);
                slider.draw(paint, theme, [c[0], c[1] + 6.0, c[2] - 84.0, 24.0], level as f32, dim(theme.text), shell.look.time);
                let text = range.show.map_or_else(
                    || {
                        let n = if range.step < 1.0 { format!("{shown:.2}") } else { format!("{}", shown.round()) };
                        if range.unit.is_empty() { n } else { format!("{n} {}", range.unit) }
                    },
                    |show| show(shown),
                );
                let size = paint.measure(&text, Font::mono(LETTERS));
                paint.label(&text, Font::mono(LETTERS), c[0] + c[2] - size[0], c[1] + (36.0 - size[1]) / 2.0, dim(theme.text));
            }
        }
        Kind::Choice(options) => {
            let now = value.as_str().unwrap_or_default();
            let chosen = options.iter().position(|(n, _)| *n == now);
            paint.outline(c, theme.field(), theme.edge(), 1.0, RADIUS);
            let cell = (c[2] - 4.0) / options.len() as f32;
            if let (Some(chosen), Some(place)) = (chosen, choices.get_mut(&key)) {
                place.set(chosen as f32);
                if place.value < 0.0 {
                    place.jump(chosen as f32);
                }
                charge(paint, theme, shell.look.drift, [c[0] + 2.0 + (place.value * cell).round(), c[1] + 2.0, cell.round(), c[3] - 4.0], RADIUS);
            }
            let size = if cell < 78.0 { 12.0 } else if cell < 96.0 { 14.0 } else { LETTERS };
            for (i, (_, title)) in options.iter().enumerate() {
                let cr = [c[0] + 2.0 + i as f32 * cell, c[1], cell, c[3]];
                let on = Some(i) == chosen;
                let tone = if on { theme.surface } else if over(pointer, cr) { theme.text } else { theme.dull() };
                paint.with_clip(cr, |paint| paint.centered(&title.to_uppercase(), Font::mono(size), cr, tone));
                hits.push((Hit::Choice(key, i), cr));
            }
        }
        Kind::Text(hint) => {
            let focused = editing.is_some();
            let line = if focused { theme.accent } else if over(pointer, c) { theme.text } else { theme.edge() };
            paint.outline(c, theme.field(), line, 1.0, RADIUS);
            let inner = [c[0] + 10.0, c[1], c[2] - 20.0, c[3]];
            match editing {
                Some(field) => field.draw(paint, theme, inner, 1.0, hint, true),
                None => {
                    let mut shown = Field::default();
                    shown.set(value.as_str().unwrap_or_default());
                    shown.caret = 0;
                    shown.draw(paint, theme, inner, 1.0, hint, false);
                }
            }
            hits.push((Hit::Entry(key), c));
        }
        Kind::List(hint) => {
            let items = names(&value);
            for (i, item) in items.iter().enumerate() {
                let lr = [c[0], c[1] + i as f32 * 40.0, c[2], 34.0];
                paint.outline(lr, [0.0; 4], theme.edge(), 1.0, RADIUS);
                paint.with_clip([lr[0] + 12.0, lr[1], lr[2] - 50.0, 34.0], |paint| {
                    let size = paint.measure(item, Font::mono(LETTERS));
                    paint.label(item, Font::mono(LETTERS), lr[0] + 12.0, lr[1] + (34.0 - size[1]) / 2.0, theme.text);
                });
                let close = [lr[0] + lr[2] - 34.0, lr[1], 34.0, 34.0];
                paint.centered("close", Font::icons(18.0), close, if over(pointer, close) { theme.text } else { theme.dull() });
                hits.push((Hit::Remove(key, i), close));
            }
            let er = [c[0], c[1] + items.len() as f32 * 40.0, c[2], 34.0];
            let focused = editing.is_some();
            let line = if focused { theme.accent } else if over(pointer, er) { theme.text } else { theme.edge() };
            paint.outline(er, theme.field(), line, 1.0, RADIUS);
            let inner = [er[0] + 10.0, er[1], er[2] - 20.0, 34.0];
            match editing {
                Some(field) => field.draw(paint, theme, inner, 1.0, hint, true),
                None => Field::default().draw(paint, theme, inner, 1.0, hint, false),
            }
            hits.push((Hit::Entry(key), er));
        }
        Kind::Checks(options, _) => {
            let now = names(&value);
            let (rects, _) = flow(paint, options.iter().map(|(_, t)| t.to_uppercase()), c[2], 60.0);
            for (i, ((name, title), rect)) in options.iter().zip(rects).enumerate() {
                let cr = [c[0] + rect[0], c[1] + rect[1], rect[2], rect[3]];
                let active = now.iter().any(|n| n == name);
                let on = over(pointer, cr);
                paint.outline(cr, if on { theme.hover() } else { [0.0; 4] }, if active || on { theme.text } else { theme.edge() }, 1.0, RADIUS);
                if active {
                    charge(paint, theme, shell.look.drift, cr, RADIUS);
                }
                let tone = if active { theme.surface } else { theme.dull() };
                paint.centered(if active { "check_box" } else { "check_box_outline_blank" }, Font::icons(18.0), [cr[0] + 8.0, cr[1], 22.0, 34.0], tone);
                let size = paint.measure(&title.to_uppercase(), Font::mono(LETTERS));
                paint.label(&title.to_uppercase(), Font::mono(LETTERS), cr[0] + 38.0, cr[1] + (34.0 - size[1]) / 2.0, tone);
                hits.push((Hit::Check(key, i), cr));
            }
        }
        Kind::Button(icon, _) => {
            let b = Button { pressed: pressed == Some(&Hit::Button(key)), hovered: over(pointer, c), ..Button::icon(icon) };
            let bw = 46.0;
            let br = [c[0] + c[2] - bw, c[1], bw, 34.0];
            b.draw(paint, theme, br);
            hits.push((Hit::Button(key), r));
        }
        Kind::Need(name) => {
            let busy = health.busy.contains(&name);
            let now = health.state(shell, name);
            let remedy = health.remedy(shell, name);
            let mut right = c[0] + c[2];
            let sign_needed = busy || now == "ok" || now == "login" || remedy.action.is_empty();
            if sign_needed {
                let (icon, tone) = if busy || now == "login" {
                    ("hourglass_top", if busy { theme.accent } else { theme.dull() })
                } else if now == "ok" {
                    ("check", theme.accent)
                } else {
                    ("warning", theme.error)
                };
                right -= 34.0;
                paint.centered(icon, Font::icons(22.0), [right, c[1], 34.0, 34.0], tone);
            }
            if !remedy.action.is_empty() && !busy {
                let b = Button { enabled: !health.working(), hovered: over(pointer, c), pressed: pressed == Some(&Hit::Mend(key)), ..Button::words(&remedy.action) };
                let bw = b.width(paint);
                right -= bw + 8.0;
                let br = [right, c[1], bw, 34.0];
                b.draw(paint, theme, br);
                if !health.working() {
                    hits.push((Hit::Mend(key), br));
                }
            }
            if !remedy.text.is_empty() && !busy {
                right -= 34.0 + 8.0;
                let cr = [right, c[1], 34.0, 34.0];
                let (icon, tone) = if copied { ("check", theme.accent) } else { ("content_copy", if over(pointer, cr) { theme.text } else { theme.dull() }) };
                paint.centered(icon, Font::icons(18.0), cr, tone);
                hits.push((Hit::Copy(key), cr));
            }
        }
        Kind::Tubes => draw_tubes(paint, shell, theme, c, pointer, hits),
        Kind::Part(..) | Kind::Summary | Kind::Opener(_) => {}
    }
}

fn level(range: &Range, shown: f64) -> f64 {
    if range.stops.is_empty() {
        return (shown - range.from) / (range.to - range.from);
    }
    let stops = range.stops;
    let Some(after) = stops.iter().position(|s| *s >= shown) else { return 1.0 };
    if after == 0 {
        return 0.0;
    }
    let before = stops[after - 1];
    (after as f64 - 1.0 + (shown - before) / (stops[after] - before)) / (stops.len() as f64 - 1.0)
}

fn at(range: &Range, part: f32) -> f64 {
    let inside = (part as f64).clamp(0.0, 1.0);
    if !range.stops.is_empty() {
        return range.stops[(inside * (range.stops.len() as f64 - 1.0)).round() as usize];
    }
    tidy(range, range.from + inside * (range.to - range.from))
}

/// 1.05, and not 1.0500000000000003.
fn tidy(range: &Range, n: f64) -> f64 {
    let whole = (n / range.step).round() * range.step;
    (whole.clamp(range.from, range.to) * 1000.0).round() / 1000.0
}

fn turn(range: &Range, now: f64, way: i32) -> Option<f64> {
    if range.stops.is_empty() {
        return Some(tidy(range, now + way as f64 * range.step));
    }
    if way > 0 {
        range.stops.iter().copied().find(|s| *s > now)
    } else {
        range.stops.iter().copied().rev().find(|s| *s < now)
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_summary(paint: &mut Paint, shell: &Shell, theme: &Theme, health: &health::Health, r: [f32; 4], pointer: Option<[f32; 2]>, pressed: Option<&Hit>, hits: &mut Vec<(Hit, [f32; 4])>) {
    let [x, y, w, _] = r;
    let lacking = health.lacking_names(shell);
    let (icon, tone) = if !health.ready() || health.working() {
        ("hourglass_top", theme.accent)
    } else if lacking.is_empty() {
        ("check", theme.accent)
    } else {
        ("warning", theme.error)
    };
    paint.centered(icon, Font::icons(40.0), [x + 14.0, y + 14.0, 48.0, 48.0], tone);
    let all = health.can_install_all(shell);
    let mut room = w - 74.0 - 18.0;
    if all {
        let b = Button { enabled: !health.working(), hovered: over(pointer, r), pressed: pressed == Some(&Hit::InstallAll), ..Button::words("Install all") };
        let bw = b.width(paint);
        let br = [x + w - bw - 16.0, y + 22.0, bw, 34.0];
        b.draw(paint, theme, br);
        if !health.working() {
            hits.push((Hit::InstallAll, br));
        }
        room -= bw + 14.0;
    }
    let title = if !health.ready() {
        "Looking".into()
    } else if health.working() {
        "Working".into()
    } else if lacking.is_empty() {
        "Everything is here".into()
    } else {
        format!("{} to look at", lacking.len())
    };
    let detail = if health.working() {
        health.progress.clone()
    } else if !health.trouble_here().is_empty() {
        health.trouble_here().to_owned()
    } else if lacking.is_empty() {
        "Nothing has to be installed".into()
    } else {
        lacking.iter().map(|n| health::about(n).title).collect::<Vec<_>>().join(", ")
    };
    paint.with_clip([x + 74.0, y, room, 78.0], |paint| {
        paint.label(&title.to_uppercase(), Font::mono(LETTERS), x + 74.0, y + 14.0, theme.text);
        let layout = paint.layout(&detail, Font::mono(14.0), Some(room));
        let tone = if !health.trouble_here().is_empty() && !health.working() { theme.error } else { theme.dull() };
        paint.draw_layout(&layout, x + 74.0, y + 38.0, tone);
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_opener(paint: &mut Paint, shell: &Shell, theme: &Theme, name: &str, key: usize, r: [f32; 4], pointer: Option<[f32; 2]>, open: bool, hits: &mut Vec<(Hit, [f32; 4])>) {
    let [x, y, w, _] = r;
    let opener = shell.openers.iter().find(|o| o.id == name);
    let kw = (w * 0.42).min(260.0);
    let head_w = w - 36.0 - kw - 16.0;
    let detail = opener_detail(shell, name);
    let layout = (!detail.is_empty()).then(|| paint.layout(&detail, Font::mono(14.0), Some(head_w.max(40.0))));
    let lines = layout.as_ref().map_or(0.0, |l| l.height);
    let head = (24.0 + lines + 20.0).max(60.0);
    let top = y + (head - 24.0 - lines) / 2.0;
    let title = opener.map_or(name.to_owned(), |o| o.title.clone());
    paint.label(&title.to_uppercase(), Font::mono(LETTERS), x + 18.0, top + 2.0, theme.text);
    if let Some(layout) = &layout {
        let tone = if opener.is_some_and(|o| o.choice == Choice::Missing) { theme.error } else { theme.dull() };
        paint.draw_layout(layout, x + 18.0, top + 24.0, tone);
    }
    let k = [x + w - kw - 16.0, y + (head - 36.0) / 2.0, kw, 36.0];
    let on = over(pointer, k);
    paint.outline(k, if on { theme.hover() } else { [0.0; 4] }, if open || on { theme.text } else { theme.edge() }, 1.0, RADIUS);
    let program = opener.and_then(|o| o.program.as_ref().filter(|_| o.choice != Choice::Missing));
    let mut text_x = k[0] + 14.0;
    if let Some(program) = program
        && let Some(texture) = shell.icons.borrow_mut().get(&program.icon, (20.0 * paint.scale).round() as u32)
    {
        paint.image(texture, [k[0] + 10.0, k[1] + 8.0, 20.0, 20.0], 0.0, 1.0);
        text_x = k[0] + 40.0;
    }
    let label = opener.and_then(|o| o.program.as_ref()).map_or("Nothing".to_owned(), |p| p.name.clone());
    let set = opener.is_some_and(|o| matches!(o.choice, Choice::Set | Choice::Part));
    paint.with_clip([text_x, k[1], k[0] + k[2] - 34.0 - text_x, 36.0], |paint| {
        let size = paint.measure(&label, Font::mono(LETTERS));
        paint.label(&label, Font::mono(LETTERS), text_x, k[1] + (36.0 - size[1]) / 2.0, if set { theme.text } else { theme.dull() });
    });
    paint.centered(if open { "expand_less" } else { "expand_more" }, Font::icons(20.0), [k[0] + k[2] - 30.0, k[1], 22.0, 36.0], theme.dull());
    hits.push((Hit::Opener(key), k));
    if open && let Some(opener) = opener {
        let now = opener.program.as_ref().map(|p| p.id.clone()).unwrap_or_default();
        let (rects, _) = flow(paint, opener.programs.iter().map(|p| p.name.clone()), w - 34.0, 58.0);
        for (program, rect) in opener.programs.iter().zip(rects) {
            let cr = [x + 18.0 + rect[0], y + head + rect[1], rect[2], 34.0];
            let active = program.id == now && opener.choice != Choice::Nobody;
            let on = over(pointer, cr);
            paint.outline(cr, if on { theme.hover() } else { [0.0; 4] }, if active || on { theme.text } else { theme.edge() }, 1.0, RADIUS);
            if active {
                charge(paint, theme, shell.look.drift, cr, RADIUS);
            }
            if let Some(texture) = shell.icons.borrow_mut().get(&program.icon, (18.0 * paint.scale).round() as u32) {
                paint.image(texture, [cr[0] + 10.0, cr[1] + 8.0, 18.0, 18.0], 0.0, 1.0);
            }
            let size = paint.measure(&program.name, Font::mono(LETTERS));
            paint.label(&program.name, Font::mono(LETTERS), cr[0] + 36.0, cr[1] + (34.0 - size[1]) / 2.0, if active { theme.surface } else { theme.text });
            hits.push((Hit::Program(key, program.id.clone()), cr));
        }
    }
}

fn draw_tubes(paint: &mut Paint, shell: &Shell, theme: &Theme, c: [f32; 4], pointer: Option<[f32; 2]>, hits: &mut Vec<(Hit, [f32; 4])>) {
    let columns = tube_columns(c[2]);
    let cell = ((c[2] - (columns as f32 - 1.0) * 8.0) / columns as f32).floor();
    let mut y = c[1];
    let current = shell.theme.saved.tube;
    for (group, title) in TUBE_GROUPS {
        paint.label(title, Font::mono(14.0), c[0], y, theme.text_dim);
        y += 22.0;
        let tubes: Vec<(usize, &crate::ui::theme::Tube)> = TUBES.iter().enumerate().filter(|(_, t)| t.group == group).collect();
        let lines = tubes.len().div_ceil(columns);
        for (n, (index, tube)) in tubes.iter().enumerate() {
            let (col, line) = (n % columns, n / columns);
            let r = [c[0] + col as f32 * (cell + 8.0), y + line as f32 * 100.0, cell, 92.0];
            let colors: [[f32; 4]; 6] = match tube.colors {
                Some(list) => list.map(hex),
                None => theme.colors(),
            };
            let active = *index == current;
            let on = over(pointer, r);
            paint.outline(r, colors[0], if active { theme.accent } else if on { theme.text } else { theme.edge() }, if active { 2.0 } else { 1.0 }, RADIUS);
            // A beam in its own colours.
            let bars = ((cell - 24.0) / 7.0).floor().max(0.0) as usize;
            for i in 0..bars {
                let wave = ((i as f32 * 0.42 + *index as f32 * 1.3).sin() * (i as f32 * 0.17).cos()).abs();
                let bh = 4.0 + (wave * 17.0).round() * 2.0;
                let tone = colors[if wave > 0.82 { 4 } else if wave > 0.5 { 3 } else if wave > 0.22 { 2 } else { 1 }];
                paint.rect([r[0] + 12.0 + i as f32 * 7.0, r[1] + 50.0 - bh, 4.0, bh], tone, 0.0);
            }
            paint.label(&tube.name.to_uppercase(), Font::mono(LETTERS), r[0] + 12.0, r[1] + 62.0, colors[3]);
            hits.push((Hit::Tube(*index), r));
        }
        y += lines as f32 * 92.0 + (lines as f32 - 1.0).max(0.0) * 8.0 + 8.0;
    }
}

/// Puts text into the clipboard.
/// How long a secret stays in the clipboard.
const SECRET_STAYS: std::time::Duration = std::time::Duration::from_secs(30);

/// Copies a secret: it does not come into the history, and the clipboard forgets it after a while.
pub fn copy_secret(text: &str) {
    use std::{io::Write, process::{Command, Stdio}};
    let text = zeroize::Zeroizing::new(text.to_owned());
    std::thread::spawn(move || {
        // The clipboard is empty when its program ends. setpriv ends it together with the shell.
        let child = Command::new("setpriv")
            .args(["--pdeathsig", "TERM", "wl-copy", "--foreground", "--sensitive", "--type", "text/plain;charset=utf-8"])
            .stdin(Stdio::piped())
            .spawn();
        let mut child = match child {
            Ok(child) => child,
            Err(error) => return log::warn!("wl-copy: {error}"),
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        drop(text);
        let until = std::time::Instant::now() + SECRET_STAYS;
        while std::time::Instant::now() < until {
            // Something else was copied.
            if !matches!(child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        // Asked politely, it leaves no file behind.
        unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
        let _ = child.wait();
    });
}

pub fn copy(text: &str) {
    use std::io::Write;
    if let Ok(mut child) = std::process::Command::new("wl-copy").stdin(std::process::Stdio::piped()).spawn() {
        if let Some(stdin) = child.stdin.as_mut() {
            let _ = stdin.write_all(text.as_bytes());
        }
        std::thread::spawn(move || child.wait());
    }
}
