//! The sheet of the edit mode of the dashboard: the kinds of widgets, a page, or the settings of a
//! widget. What is changed there is kept at once.

use std::{collections::HashMap, time::Instant};

use chili_gfx::Pass;
use chili_ipc::{Request, Visibility};

use super::{Part, rule, words};
use crate::{
    dash::{Ask, Dash, ICONS, KINDS, LAYOUTS, PAGES, Setting},
    panels::Sheet,
    shell::Shell,
    system::cities::{self, City},
    ui::{
        button::Button,
        editor::shortcut,
        field::{Edit, Field},
        input::{Input, Key, LEFT, Pointer, inside, scrolled},
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS},
    },
};

const HEAD: f32 = 46.0;
const SIDE: f32 = 18.0;
const CELL: f32 = 62.0;
const LINE: f32 = 40.0;
/// The name of a group in the list of widgets.
const GROUP: f32 = 30.0;
/// Cities that fit the text, under the line.
const CITIES: usize = 5;
/// The most cities in a list.
const MANY: usize = 20;
/// The name of a page is a line like those of the settings.
const NAME: &str = "name of the page";
/// So is the name of a layout.
const TITLE: &str = "name of the layout";

#[derive(Debug, Clone, PartialEq)]
enum Hit {
    Close,
    Spawn(String),
    Line(String),
    Icon(&'static str),
    Shift(isize),
    /// It is asked twice.
    Remove,
    Restore,
    Clean,
    Set(String, String),
    City(City),
    /// Takes a city out of the list of a setting.
    Uncity(String, City),
    Layout(u64),
    /// One more layout: a copy, or the standard one.
    Add(bool),
    Drop,
}

#[derive(Default)]
pub struct Workshop {
    /// What the lines were read for.
    shown: Option<Sheet>,
    fields: HashMap<String, Field>,
    /// The line that is written.
    line: Option<String>,
    pointer: Pointer,
    hits: Vec<(Hit, [f32; 4])>,
    pressed: Option<Hit>,
    /// It was clicked once.
    sure: Option<Hit>,
    cities: Vec<City>,
    scroll: f32,
    more: f32,
}

impl Workshop {
    fn settings(shell: &Shell, sheet: &Sheet) -> Vec<Setting> {
        match sheet {
            Sheet::Widget(id) => shell.panels.borrow().dash.settings(id),
            _ => Vec::new(),
        }
    }

    /// Reads the lines anew when the sheet is of something else.
    fn follow(&mut self, shell: &Shell) {
        let sheet = shell.panels.borrow().sheet.clone();
        // On its way out it shows what it did.
        if sheet.is_none() || sheet == self.shown {
            return;
        }
        *self = Self { pointer: self.pointer, ..Self::default() };
        let mut first = None;
        let mut read = |key: String, text: String| {
            let mut field = Field::default();
            field.set(&text);
            first.get_or_insert_with(|| key.clone());
            self.fields.insert(key, field);
        };
        let panels = shell.panels.borrow();
        match sheet.as_ref() {
            Some(Sheet::Page(id)) => {
                let name = panels.dash.tabs().iter().find(|t| &t.id == id).map(|t| t.name.clone());
                // A new page has no name yet that is worth to be kept.
                read(NAME.into(), name.filter(|n| n != "New page").unwrap_or_default());
            }
            Some(Sheet::Layouts(number)) => {
                let name = panels.dash.layouts().into_iter().find(|(n, ..)| n == number).map(|(_, name, _)| name);
                read(TITLE.into(), name.unwrap_or_default());
            }
            Some(Sheet::Widget(id)) => {
                for setting in panels.dash.settings(id) {
                    if matches!(setting.ask, Ask::Text | Ask::City | Ask::Cities) {
                        // The line of a list is for one more.
                        let text = if setting.ask == Ask::Cities { String::new() } else { panels.dash.setting(id, &setting.key) };
                        read(setting.key, text);
                    }
                }
            }
            _ => {}
        }
        // A tablet has to be asked for its keyboard first.
        self.line = first.filter(|_| !shell.tablet());
        self.shown = sheet;
    }

    /// Keeps what was written in a line.
    fn keep(&mut self, shell: &Shell, line: &str) {
        let Some(text) = self.fields.get(line).map(|f| f.text.clone()) else { return };
        match self.shown.clone() {
            // A page without a name could not be clicked.
            Some(Sheet::Page(id)) if !text.trim().is_empty() => shell.panels.borrow_mut().dash.rename(&id, &text),
            Some(Sheet::Layouts(_)) if !text.trim().is_empty() => shell.panels.borrow_mut().dash.name_layout(&text),
            Some(Sheet::Widget(id)) => {
                let city = Self::settings(shell, &Sheet::Widget(id.clone())).iter().any(|s| s.key == line && matches!(s.ask, Ask::City | Ask::Cities));
                if city {
                    // It is kept once it is chosen.
                    self.cities = cities::find(&text, CITIES);
                } else {
                    shell.panels.borrow_mut().dash.set(&id, line, text.trim());
                }
            }
            _ => {}
        }
        shell.panels.borrow_mut().changed = true;
    }

    fn city(&mut self, shell: &Shell, city: &City) {
        let Some(sheet) = self.shown.clone() else { return };
        let setting = Self::settings(shell, &sheet).into_iter().find(|s| matches!(s.ask, Ask::City | Ask::Cities));
        if let (Sheet::Widget(id), Some(Setting { key, ask, .. })) = (sheet, setting) {
            let mut panels = shell.panels.borrow_mut();
            let many = ask == Ask::Cities;
            if many {
                let mut all = cities::listed(&panels.dash.setting(&id, &key));
                if !all.contains(city) && all.len() < MANY {
                    all.push(city.clone());
                    panels.dash.set(&id, &key, &cities::line(&all));
                }
            } else {
                panels.dash.set(&id, &key, &city.name);
                panels.dash.set(&id, "zone", &city.zone);
            }
            panels.changed = true;
            if let Some(field) = self.fields.get_mut(&key) {
                field.set(if many { "" } else { &city.name });
            }
        }
        self.cities.clear();
    }

    fn run(&mut self, shell: &Shell, hit: Hit) {
        let sure = self.sure.take();
        let page = match &self.shown {
            Some(Sheet::Page(id)) => id.clone(),
            _ => String::new(),
        };
        match hit {
            Hit::Close => shell.panels.borrow_mut().close_sheet(),
            Hit::Spawn(kind) => shell.panels.borrow_mut().spawn(&kind),
            Hit::Line(line) => {
                self.line = Some(line);
                if shell.tablet() {
                    shell.ask(Request::Keyboard { keyboard: Visibility::Show });
                }
            }
            Hit::Icon(icon) => shell.panels.borrow_mut().dash.picture(&page, icon),
            Hit::Shift(step) => shell.panels.borrow_mut().dash.shift_tab(&page, step),
            Hit::Remove | Hit::Restore | Hit::Drop if sure.as_ref() != Some(&hit) => self.sure = Some(hit),
            Hit::Remove => shell.panels.borrow_mut().remove_page(&page),
            Hit::Restore => shell.panels.borrow_mut().restore(),
            Hit::Clean => {
                let mut panels = shell.panels.borrow_mut();
                for id in std::mem::take(&mut panels.lost) {
                    panels.remove_widget(&id);
                }
            }
            Hit::Set(key, text) => {
                if let Some(Sheet::Widget(id)) = &self.shown {
                    shell.panels.borrow_mut().dash.set(id, &key, &text);
                }
            }
            Hit::City(city) => self.city(shell, &city),
            Hit::Uncity(key, city) => {
                if let Some(Sheet::Widget(id)) = &self.shown {
                    let dash = &mut shell.panels.borrow_mut().dash;
                    let mut all = cities::listed(&dash.setting(id, &key));
                    all.retain(|c| *c != city);
                    dash.set(id, &key, &cities::line(&all));
                }
            }
            Hit::Layout(number) => shell.panels.borrow_mut().lay(|dash| dash.switch(number)),
            Hit::Add(copied) => shell.panels.borrow_mut().lay(|dash| dash.add_layout(copied)),
            Hit::Drop => shell.panels.borrow_mut().lay(Dash::remove_layout),
        }
    }

    fn under(&self) -> Option<Hit> {
        let at = self.pointer.at?;
        self.hits.iter().find(|(_, rect)| inside(*rect, at)).map(|(hit, _)| hit.clone())
    }

    fn button(&mut self, shell: &Shell, paint: &mut Paint, mut button: Button, hit: Hit, rect: [f32; 4]) {
        if button.enabled {
            self.hits.push((hit.clone(), rect));
        }
        button.hovered = self.pointer.over(rect);
        button.pressed = button.hovered && self.pressed.as_ref() == Some(&hit);
        button.draw(paint, &shell.theme, rect);
    }

    /// A line to write in, with its frame.
    fn write(&mut self, shell: &Shell, paint: &mut Paint, line: &str, hint: &str, rect: [f32; 4]) {
        let theme = &shell.theme;
        let focused = self.line.as_deref() == Some(line);
        paint.outline(rect, [0.0; 4], if focused { theme.accent } else { theme.edge() }, 1.0, RADIUS);
        self.hits.push((Hit::Line(line.to_owned()), rect));
        if let Some(field) = self.fields.get_mut(line) {
            field.draw(paint, theme, [rect[0] + 12.0, rect[1], rect[2] - 24.0, rect[3]], 1.0, hint, focused);
        }
    }

    fn catalog(&mut self, shell: &Shell, paint: &mut Paint, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        let (groups, told) = {
            let panels = shell.panels.borrow();
            let own = KINDS.iter().filter(|k| panels.exists(k.id)).map(|k| (k.group, [k.id, k.icon, k.title, k.about].map(str::to_owned)));
            let others = panels.dash.custom.iter().map(|c| ("Other programs", [c.id.clone(), c.icon.clone(), c.name.clone(), c.about.clone()]));
            let mut groups: Vec<(&str, Vec<[String; 4]>)> = Vec::new();
            for (group, kind) in own.chain(others) {
                match groups.last_mut().filter(|(name, _)| *name == group) {
                    Some((_, kinds)) => kinds.push(kind),
                    None => groups.push((group, vec![kind])),
                }
            }
            (groups, panels.told)
        };
        let small = Font::mono(13.0);
        let foot = told.unwrap_or("Widgets of your own: ~/.local/share/chili-shell/widgets, see the README");
        let line = [SIDE, h - 34.0, w - 2.0 * SIDE, 24.0];
        paint.with_clip(line, |paint| paint.label(foot, small, line[0], line[1] + 4.0, if told.is_some() { theme.error } else { theme.dull() }));
        let area = [10.0, HEAD + 8.0, w - 20.0, h - HEAD - 50.0];
        let wide = (area[2] - 8.0) / 2.0;
        self.more = groups.iter().map(|(_, kinds)| GROUP + kinds.len().div_ceil(2) as f32 * CELL).sum::<f32>() - area[3];
        self.scroll = self.scroll.clamp(0.0, self.more.max(0.0));
        let at = self.pointer.at.filter(|p| inside(area, *p));
        paint.with_clip(area, |paint| {
            let mut top = area[1] - self.scroll.round();
            for (group, kinds) in groups {
                paint.label(group, small, area[0] + 8.0, top + 6.0, theme.accent);
                top += GROUP;
                let rows = kinds.len().div_ceil(2);
                for (i, [id, icon, title, about]) in kinds.into_iter().enumerate() {
                    let y = top + (i / 2) as f32 * CELL;
                    let cell = [area[0] + (i % 2) as f32 * (wide + 8.0), y, wide, CELL - 6.0];
                    let seen = y.max(area[1]);
                    let tall = (y + cell[3]).min(area[1] + area[3]) - seen;
                    if tall <= 0.0 {
                        continue;
                    }
                    let lit = at.is_some_and(|p| inside(cell, p));
                    paint.outline(cell, if lit { theme.hover() } else { [0.0; 4] }, theme.edge(), 1.0, RADIUS);
                    paint.centered(&icon, Font::icons(24.0), [cell[0] + 8.0, y, 36.0, cell[3]], if lit { theme.accent } else { theme.text });
                    paint.with_clip([cell[0] + 52.0, seen, wide - 60.0, tall], |paint| {
                        paint.label(&title, Font::mono(LETTERS), cell[0] + 52.0, y + 8.0, theme.text);
                        paint.label(&about, small, cell[0] + 52.0, y + 31.0, theme.dull());
                    });
                    self.hits.push((Hit::Spawn(id), [cell[0], seen, wide, tall]));
                }
                top += rows as f32 * CELL;
            }
        });
    }

    fn page(&mut self, shell: &Shell, paint: &mut Paint, id: &str, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        let font = Font::mono(LETTERS);
        let (icon, at, count, lost) = {
            let panels = shell.panels.borrow();
            let tabs = panels.dash.tabs();
            let at = tabs.iter().position(|t| t.id == id).unwrap_or(0);
            let lost: Vec<String> = panels.lost.iter().map(|l| panels.dash.title(l)).collect();
            (tabs.get(at).map(|t| t.icon.clone()).unwrap_or_default(), at, tabs.len(), lost)
        };
        let wide = w - 2.0 * SIDE;
        self.write(shell, paint, NAME, "Name of the page", [SIDE, HEAD + 14.0, wide, LINE]);
        let mut y = HEAD + 14.0 + LINE + 16.0;
        let across = 12;
        let side = wide / across as f32;
        for (i, name) in ICONS.into_iter().enumerate() {
            let rect = [SIDE + (i % across) as f32 * side + 2.0, y + (i / across) as f32 * 48.0, side - 4.0, 42.0];
            let mut button = Button::icon(name);
            button.active = icon == name;
            self.button(shell, paint, button, Hit::Icon(name), rect);
        }
        y += ICONS.len().div_ceil(across) as f32 * 48.0 + 10.0;
        let half = (wide - 8.0) / 2.0;
        let mut back = Button::words("< Earlier");
        back.enabled = at > 0;
        self.button(shell, paint, back, Hit::Shift(-1), [SIDE, y, half, LINE]);
        let mut on = Button::words("Later >");
        on.enabled = at + 1 < count;
        self.button(shell, paint, on, Hit::Shift(1), [SIDE + half + 8.0, y, half, LINE]);
        y += LINE + 16.0;
        if !lost.is_empty() {
            let text = format!("No room on this screen: {}", lost.join(", "));
            paint.with_clip([SIDE, y, wide - 130.0, LINE], |paint| paint.label(&text, Font::mono(13.0), SIDE, y + 12.0, theme.error));
            self.button(shell, paint, Button::words("Remove"), Hit::Clean, [SIDE + wide - 120.0, y, 120.0, LINE]);
        }
        let y = h - LINE - 14.0;
        let mut remove = Button::words(if self.sure == Some(Hit::Remove) { "Really remove it?" } else { "Remove the page" });
        remove.enabled = count > 1;
        remove.tone = Some(theme.error);
        remove.active = self.sure == Some(Hit::Remove);
        self.button(shell, paint, remove, Hit::Remove, [SIDE, y, half, LINE]);
        let mut restore = Button::words(if self.sure == Some(Hit::Restore) { "All changes go. Sure?" } else { "Standard dashboard" });
        restore.tone = Some(theme.error);
        restore.active = self.sure == Some(Hit::Restore);
        self.button(shell, paint, restore, Hit::Restore, [SIDE + half + 8.0, y, half, LINE]);
        let told = match self.sure {
            Some(Hit::Remove) => "The page goes with its widgets and their settings",
            Some(Hit::Restore) => "All pages of this layout are again as they were at first",
            _ if count >= PAGES => "There is no room for more pages",
            _ => "",
        };
        paint.centered(told, font, [SIDE, y - 34.0, wide, 24.0], theme.dull());
    }

    fn layouts(&mut self, shell: &Shell, paint: &mut Paint, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        let (all, now) = {
            let dash = &shell.panels.borrow().dash;
            (dash.layouts(), dash.layout())
        };
        let count = all.len();
        let (small, wide) = (Font::mono(13.0), w - 2.0 * SIDE);
        paint.label("The name of the one that is seen", small, SIDE, HEAD + 12.0, theme.dull());
        self.write(shell, paint, TITLE, "Name of the layout", [SIDE, HEAD + 34.0, wide, LINE]);
        let mut y = HEAD + 34.0 + LINE + 16.0;
        for (number, name, pages) in all {
            let rect = [SIDE, y, wide, LINE];
            let (seen, over) = (number == now, self.pointer.over(rect));
            paint.outline(rect, if over && !seen { theme.hover() } else { [0.0; 4] }, if seen { theme.accent } else { theme.edge() }, 1.0, RADIUS);
            paint.centered(if seen { "radio_button_checked" } else { "radio_button_unchecked" }, Font::icons(20.0), [SIDE + 8.0, y, 28.0, LINE], if seen { theme.accent } else { theme.dull() });
            let told = if pages == 1 { "1 page".to_owned() } else { format!("{pages} pages") };
            let long = paint.measure(&told, small)[0];
            paint.label(&told, small, SIDE + wide - 14.0 - long, y + 12.0, theme.dull());
            paint.with_clip([SIDE + 46.0, y, wide - 80.0 - long, LINE], |paint| paint.label(&name, Font::mono(LETTERS), SIDE + 46.0, y + 10.0, theme.text));
            if !seen {
                self.hits.push((Hit::Layout(number), rect));
            }
            y += LINE + 6.0;
        }
        let y = h - LINE - 14.0;
        let cell = (wide - 16.0) / 3.0;
        for (i, (text, hit)) in [("Copy this one", Hit::Add(true)), ("New standard", Hit::Add(false))].into_iter().enumerate() {
            let mut button = Button::words(text);
            button.enabled = count < LAYOUTS;
            self.button(shell, paint, button, hit, [SIDE + i as f32 * (cell + 8.0), y, cell, LINE]);
        }
        let sure = self.sure == Some(Hit::Drop);
        let mut remove = Button::words(if sure { "Really?" } else { "Remove this one" });
        remove.enabled = count > 1;
        remove.tone = Some(theme.error);
        remove.active = sure;
        self.button(shell, paint, remove, Hit::Drop, [SIDE + 2.0 * (cell + 8.0), y, cell, LINE]);
        let told = match sure {
            true => "The layout goes with all its pages",
            false if count >= LAYOUTS => "There is no room for more layouts",
            false => "What you change is kept in the layout that is seen",
        };
        paint.centered(told, small, [SIDE, y - 32.0, wide, 24.0], theme.dull());
    }

    fn widget(&mut self, shell: &Shell, paint: &mut Paint, id: &str, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        let small = Font::mono(13.0);
        let wide = w - 2.0 * SIDE;
        let area = [0.0, HEAD + 4.0, w, h - HEAD - 12.0];
        let settings = Self::settings(shell, &Sheet::Widget(id.to_owned()));
        self.scroll = self.scroll.clamp(0.0, self.more.max(0.0));
        let top = HEAD + 14.0 - self.scroll.round();
        let first = self.hits.len();
        let mut y = top;
        paint.with_clip(area, |paint| {
            for setting in settings {
                let now = shell.panels.borrow().dash.setting(id, &setting.key);
                paint.label(&setting.title, small, SIDE, y, theme.dull());
                y += 22.0;
                match &setting.ask {
                    Ask::Text | Ask::City | Ask::Cities => {
                        let all = if setting.ask == Ask::Cities { cities::listed(&now) } else { Vec::new() };
                        let hint = match setting.ask {
                            Ask::City => "Type a city",
                            Ask::Cities if all.len() >= MANY => "The list is full",
                            Ask::Cities => "Type a city to add it",
                            _ => "",
                        };
                        self.write(shell, paint, &setting.key, hint, [SIDE, y, wide, LINE]);
                        y += LINE + 6.0;
                        if setting.ask != Ask::Text {
                            let typed = self.fields.get(&setting.key).is_some_and(|f| !f.text.trim().is_empty() && f.text.trim() != now);
                            if typed && self.cities.is_empty() {
                                paint.label("No such city is known. Try a larger one near it", small, SIDE, y + 4.0, theme.error);
                                y += 28.0;
                            }
                            for city in self.cities.clone() {
                                let rect = [SIDE, y, wide, 34.0];
                                if self.pointer.over(rect) {
                                    paint.rect(rect, theme.hover(), RADIUS);
                                }
                                paint.label(&city.name, Font::mono(LETTERS), SIDE + 12.0, y + 7.0, theme.text);
                                let zone = paint.measure(&city.zone, small)[0];
                                paint.label(&city.zone, small, SIDE + wide - 12.0 - zone, y + 9.0, theme.dull());
                                self.hits.push((Hit::City(city), rect));
                                y += 36.0;
                            }
                        }
                        for city in all {
                            let rect = [SIDE, y, wide, 34.0];
                            paint.outline(rect, [0.0; 4], theme.edge(), 1.0, RADIUS);
                            paint.centered("location_on", Font::icons(18.0), [SIDE + 8.0, y, 24.0, 34.0], theme.accent);
                            paint.label(&city.name, Font::mono(LETTERS), SIDE + 40.0, y + 7.0, theme.text);
                            let zone = paint.measure(&city.zone, small)[0];
                            paint.label(&city.zone, small, SIDE + wide - 44.0 - zone, y + 9.0, theme.dull());
                            self.button(shell, paint, Button::icon("close"), Hit::Uncity(setting.key.clone(), city), [SIDE + wide - 34.0, y + 2.0, 30.0, 30.0]);
                            y += 38.0;
                        }
                    }
                    Ask::Toggle => {
                        for (i, (text, of)) in [("On", "true"), ("Off", "false")].into_iter().enumerate() {
                            let mut button = Button::words(text);
                            button.active = (now == "true") == (of == "true");
                            self.button(shell, paint, button, Hit::Set(setting.key.clone(), of.into()), [SIDE + i as f32 * 108.0, y, 100.0, 34.0]);
                        }
                        y += 40.0;
                    }
                    Ask::Choice(options) => {
                        let mut x = SIDE;
                        for option in options {
                            let mut button = Button::words(option);
                            button.active = now == *option;
                            let long = button.width(paint).min(wide);
                            if x + long > SIDE + wide {
                                x = SIDE;
                                y += 40.0;
                            }
                            self.button(shell, paint, button, Hit::Set(setting.key.clone(), option.clone()), [x, y, long, 34.0]);
                            x += long + 8.0;
                        }
                        y += 40.0;
                    }
                }
                y += 14.0;
            }
        });
        self.more = y - top - area[3];
        // What the edge hides is not to be hit.
        for (_, rect) in &mut self.hits[first..] {
            let bottom = (rect[1] + rect[3]).min(area[1] + area[3]);
            rect[1] = rect[1].max(area[1]);
            rect[3] = (bottom - rect[1]).max(0.0);
        }
    }
}

impl Part for Workshop {
    fn update(&mut self, shell: &Shell, _dt: f32) -> bool {
        self.follow(shell);
        let pasted = shell.panels.borrow_mut().pasted.take();
        if let (Some(text), Some(line)) = (pasted, self.line.clone()) {
            if let Some(field) = self.fields.get_mut(&line) {
                let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                field.text.insert_str(field.caret, &text);
                field.caret += text.len();
            }
            self.keep(shell, &line);
        }
        false
    }

    fn deadline(&self) -> Option<Instant> {
        self.line.as_ref().and_then(|l| self.fields.get(l)).and_then(|f| f.deadline(true))
    }

    fn scrolls(&self) -> bool {
        self.more > 1.0
    }

    fn typing(&self) -> bool {
        self.line.is_some()
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        match input {
            Input::Leave => self.pressed = None,
            Input::Press(LEFT) => self.pressed = self.under(),
            Input::Release(LEFT) => {
                let pressed = self.pressed.take();
                if let Some(hit) = self.under().filter(|hit| Some(hit) == pressed.as_ref()) {
                    self.run(shell, hit);
                }
            }
            Input::Scroll { dy, fingers } => self.scroll = (self.scroll + scrolled(dy, fingers, 40.0)).clamp(0.0, self.more.max(0.0)),
            _ => {}
        }
        true
    }

    fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        use crate::ui::input::Keysym;
        if key.sym == Keysym::Escape {
            return false;
        }
        let Some(line) = self.line.clone() else { return true };
        if key.sym == Keysym::Tab {
            // The next line, in the order they stand.
            let lines: Vec<String> = self.shown.iter().flat_map(|s| Self::settings(shell, s)).map(|s| s.key).filter(|k| self.fields.contains_key(k)).collect();
            if let Some(at) = lines.iter().position(|l| *l == line) {
                self.line = Some(lines[(at + 1) % lines.len()].clone());
            }
            return true;
        }
        if shortcut(key, 'v') {
            shell.panels.borrow_mut().awaits = true;
            super::memo::fetch(shell);
            return true;
        }
        let Some(field) = self.fields.get_mut(&line) else { return true };
        match field.key(key) {
            Edit::Changed => self.keep(shell, &line),
            Edit::Accepted => match self.cities.first().cloned() {
                Some(city) => self.city(shell, &city),
                None => shell.panels.borrow_mut().close_sheet(),
            },
            Edit::Nothing | Edit::Moved => {}
        }
        true
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        self.hits.clear();
        let title = match &self.shown {
            Some(Sheet::Catalog) => "Add a widget".to_owned(),
            Some(Sheet::Page(_)) => "Page".to_owned(),
            Some(Sheet::Layouts(_)) => "Layouts".to_owned(),
            Some(Sheet::Widget(id)) => shell.panels.borrow().dash.title(id),
            Some(Sheet::Plan(..)) | None => return,
        };
        words(paint, &title, LETTERS, SIDE, 13.0, theme.text);
        self.button(shell, paint, Button::icon("close"), Hit::Close, [size[0] - 44.0, 6.0, 34.0, 34.0]);
        rule(paint, theme, 0.0, HEAD, size[0], false);
        match self.shown.clone() {
            Some(Sheet::Catalog) => self.catalog(shell, paint, size),
            Some(Sheet::Page(id)) => self.page(shell, paint, &id, size),
            Some(Sheet::Layouts(_)) => self.layouts(shell, paint, size),
            Some(Sheet::Widget(id)) => self.widget(shell, paint, &id, size),
            Some(Sheet::Plan(..)) | None => {}
        }
    }
}
