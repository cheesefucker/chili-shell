//! All that is known of a plan: when and where it is, the place on a map, a page, and notes as long as
//! they have to be. What is written is kept at once and goes to the other devices.

use std::time::{Duration, Instant};

use chili_gfx::Pass;
use chili_ipc::{Request, Visibility};
use jiff::civil::Date;

use super::{Part, agenda, calendar::Calendar, memo::Hits, rule, words};
use crate::{
    panels::Sheet,
    shell::Shell,
    system::{
        map::{self, Seen, Want},
        phrase,
        plans::{Kind, Plan, is_page},
    },
    ui::{
        button::Button,
        editor::{Act, Editor, shortcut},
        field::{Edit, Field},
        input::{Input, Key, Keysym, LEFT, inside, offset, scrolled},
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS, alpha},
    },
};

const HEAD: f32 = 46.0;
const SIDE: f32 = 18.0;
const GAP: f32 = 12.0;
const LINE: f32 = 42.0;
const SMALL: f32 = 13.0;
const TITLE: f32 = HEAD + 12.0;
const WHEN: f32 = TITLE + LINE + 8.0;
/// What stands in two columns begins here.
const BODY: f32 = WHEN + 52.0 + 12.0;
/// What was written is kept this long after.
const SAVES: Duration = Duration::from_millis(900);
const NEAR: u8 = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Close,
    /// It is asked twice.
    Remove,
    Done,
    When,
    Line(Line),
    Open,
    Nearer,
    Farther,
    Map,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Line {
    Title,
    Place,
    Link,
    Notes,
}

#[derive(Default)]
pub struct Card {
    /// Which plan it is, and the day it was opened on.
    of: Option<(String, Date)>,
    /// The plan as it was when the lines were read from it.
    plan: Plan,
    title: Field,
    place: Field,
    link: Field,
    notes: Editor,
    line: Option<Line>,
    hits: Hits<Hit>,
    /// Where the notes are.
    area: [f32; 4],
    zoom: u8,
    changed: Option<Instant>,
    sure: bool,
    pastes: bool,
    /// When it is, how often and when it reminds is changed there.
    calendar: Option<Box<Calendar>>,
    /// Where the calendar stands.
    corner: [f32; 2],
}

impl Card {
    fn follow(&mut self, shell: &Shell) {
        let Some(Sheet::Plan(id, day)) = shell.panels.borrow().sheet.clone() else { return };
        let plan = shell.agenda.borrow().plans.get(&id).cloned();
        let Some(plan) = plan else {
            // It was thrown away, here or there.
            self.changed = None;
            shell.panels.borrow_mut().close_sheet();
            return;
        };
        let other = self.of.as_ref().is_none_or(|(i, d)| *i != id || *d != day);
        if other {
            self.keep(shell);
            *self = Self { of: Some((id, day)), zoom: NEAR, hits: std::mem::take(&mut self.hits), ..Self::default() };
            self.notes.load(&plan.notes);
        } else if self.changed.is_some() || plan == self.plan {
            return;
        } else if plan.notes != self.plan.notes {
            self.notes.renew(&plan.notes);
        }
        for (field, text) in [(&mut self.title, &plan.title), (&mut self.place, &plan.place), (&mut self.link, &plan.link)] {
            if field.text != *text {
                field.set(text);
            }
        }
        self.plan = plan;
    }

    /// The address as a program can open it, or nothing if it is not one.
    fn address(&self) -> Option<String> {
        let text = self.link.text.trim();
        let whole = if text.contains("://") || !text.contains('.') { text.to_owned() } else { format!("https://{text}") };
        is_page(&whole).then_some(whole)
    }

    /// Writes down what has changed. Only that: something else may have come from another device.
    fn keep(&mut self, shell: &Shell) {
        if self.changed.take().is_none() {
            return;
        }
        let Some((id, _)) = &self.of else { return };
        let (title, place, notes) = (self.title.text.trim(), self.place.text.trim(), self.notes.text().trim_end());
        let link = if self.link.text.trim().is_empty() { Some(String::new()) } else { self.address() };
        self.link.failed = link.is_none();
        let old = self.plan.clone();
        shell.agenda.borrow_mut().plan(|plans| {
            plans.change(id, |plan| {
                if !title.is_empty() && title != old.title {
                    title.clone_into(&mut plan.title);
                }
                if place != old.place {
                    place.clone_into(&mut plan.place);
                    plan.point = None;
                }
                if notes != old.notes {
                    notes.clone_into(&mut plan.notes);
                }
                if let Some(link) = link.filter(|link| *link != old.link) {
                    plan.link = link;
                }
            });
        });
        if let Some(plan) = shell.agenda.borrow().plans.get(id) {
            self.plan = plan.clone();
        }
    }

    fn choose(&mut self, shell: &Shell, line: Option<Line>) {
        if self.line != line {
            self.keep(shell);
        }
        self.line = line;
        if shell.tablet() {
            shell.ask(Request::Keyboard { keyboard: if line.is_some() { Visibility::Show } else { Visibility::Hide } });
        }
    }

    fn open(&self, shell: &Shell, address: String) {
        crate::system::apps::start(&["xdg-open".into(), address], None);
        shell.panels.borrow_mut().close();
    }

    fn run(&mut self, shell: &Shell, hit: Hit) {
        let sure = std::mem::take(&mut self.sure);
        let Some((id, day)) = self.of.clone() else { return };
        match hit {
            Hit::Close => shell.panels.borrow_mut().close_sheet(),
            Hit::Remove if !sure => self.sure = true,
            Hit::Remove => {
                self.changed = None;
                shell.agenda.borrow_mut().plan(|plans| plans.remove(&id));
                shell.panels.borrow_mut().close_sheet();
            }
            Hit::Done => shell.agenda.borrow_mut().plan(|plans| plans.done(&id, self.plan.done.is_none())),
            Hit::When => {
                self.choose(shell, None);
                self.keep(shell);
                let mut calendar = Calendar::new();
                calendar.change(shell, &id, day);
                self.calendar = Some(Box::new(calendar));
            }
            Hit::Line(line) => self.choose(shell, Some(line)),
            Hit::Open => {
                if let Some(address) = self.address() {
                    self.keep(shell);
                    self.open(shell, address);
                }
            }
            Hit::Nearer => self.zoom = (self.zoom + 1).min(map::ZOOMS[1]),
            Hit::Farther => self.zoom = self.zoom.saturating_sub(1).max(map::ZOOMS[0]),
            Hit::Map => {
                if let Some(point) = self.plan.point {
                    self.keep(shell);
                    self.open(shell, map::page(point));
                }
            }
        }
    }

    fn act(&mut self, shell: &Shell, act: Act) {
        match act {
            Act::Changed => self.changed = Some(Instant::now()),
            Act::Copy | Act::Cut => {
                if let Some(picked) = self.notes.picked() {
                    crate::settings::copy(picked);
                    if act == Act::Cut {
                        self.notes.put("");
                        self.changed = Some(Instant::now());
                    }
                }
            }
            Act::Paste => self.paste(shell),
            Act::Nothing | Act::Moved => {}
        }
    }

    fn paste(&mut self, shell: &Shell) {
        self.pastes = true;
        shell.panels.borrow_mut().awaits = true;
        super::memo::fetch(shell);
    }

    fn field(&mut self, line: Line) -> Option<&mut Field> {
        match line {
            Line::Title => Some(&mut self.title),
            Line::Place => Some(&mut self.place),
            Line::Link => Some(&mut self.link),
            Line::Notes => None,
        }
    }

    /// A line to write in, with its picture before it.
    fn write(&mut self, shell: &Shell, paint: &mut Paint, line: Line, icon: &str, hint: &str, rect: [f32; 4]) {
        let theme = &shell.theme;
        let focused = self.line == Some(line);
        let over = self.hits.under() == Some(Hit::Line(line));
        let Some(field) = self.field(line) else { return };
        let edge = if field.failed { theme.error } else if focused { theme.accent } else if over { theme.text_dim } else { theme.edge() };
        paint.outline(rect, if focused { theme.field() } else { [0.0; 4] }, edge, 1.0, RADIUS);
        paint.centered(icon, Font::icons(20.0), [rect[0] + 6.0, rect[1], 30.0, rect[3]], if focused { theme.accent } else { theme.dull() });
        let inner = [rect[0] + 44.0, rect[1], rect[2] - 56.0, rect[3]];
        if focused || field.text.is_empty() {
            field.draw(paint, theme, inner, 1.0, hint, focused);
        } else {
            // Who only reads it wants its beginning.
            let text = paint.elided(&field.text, Font::mono(LETTERS), inner[2]);
            let tall = paint.measure("A", Font::mono(LETTERS))[1];
            paint.label(&text, Font::mono(LETTERS), inner[0], inner[1] + (inner[3] - tall) / 2.0, theme.text);
        }
        self.hits.rects.push((Hit::Line(line), rect));
    }

    fn map(&mut self, shell: &Shell, paint: &mut Paint, rect: [f32; 4]) {
        let theme = &shell.theme;
        paint.outline(rect, theme.field(), theme.edge(), 1.0, RADIUS);
        let [x, y, w, h] = rect;
        let written = self.place.text.trim() != self.plan.place;
        let told = |paint: &mut Paint, icon: &str, text: &str| {
            paint.centered(icon, Font::icons(30.0), [x, y + h / 2.0 - 40.0, w, 40.0], theme.low);
            paint.centered(text, Font::mono(SMALL), [x, y + h / 2.0 + 4.0, w, 22.0], theme.dull());
        };
        if !shell.config.calendar.maps {
            return told(paint, "map", "Maps are off in the settings");
        }
        if self.plan.place.is_empty() && !written {
            return told(paint, "map", "A place is shown on a map");
        }
        let Some(point) = self.plan.point.filter(|_| !written) else {
            let lost = !written && shell.maps.borrow().unknown(&self.plan.place);
            return told(paint, if lost { "location_on" } else { "map" }, if lost { "This place is not on the map" } else if written { "Enter to look for it" } else { "Looking for the place" });
        };
        let inner = [x + 1.0, y + 1.0, w - 2.0, h - 2.0];
        let size = [inner[2], inner[3]].map(|side| (side * paint.scale).round().max(1.0) as u32);
        match map::see(shell, Want { point, zoom: self.zoom, size, tones: [theme.surface, theme.text] }) {
            Seen::Here(texture) => paint.image(texture, inner, RADIUS - 1.0, 1.0),
            Seen::Coming => return told(paint, "map", "The map is on its way"),
            Seen::Lost => return told(paint, "map", "The map can not be read now"),
        }
        // The tip of the pin is on the place.
        let middle = [x + w / 2.0, y + h / 2.0];
        for (size, tone) in [(44.0, theme.surface), (36.0, theme.accent)] {
            paint.centered("location_on", Font::icons(size), [middle[0] - 24.0, middle[1] - 15.0 - 24.0, 48.0, 48.0], tone);
        }
        let from = "© OpenStreetMap";
        let long = paint.measure(from, Font::mono(11.0))[0];
        paint.rect([x + w - long - 13.0, y + h - 21.0, long + 12.0, 20.0], alpha(theme.surface, 0.85), RADIUS - 1.0);
        paint.label(from, Font::mono(11.0), x + w - long - 7.0, y + h - 18.0, theme.dull());
        for (i, (sign, hit)) in [("+", Hit::Nearer), ("-", Hit::Farther)].into_iter().enumerate() {
            let key = [x + 8.0, y + 8.0 + i as f32 * 36.0, 32.0, 32.0];
            paint.rect(key, alpha(theme.surface, 0.85), RADIUS);
            self.hits.button(shell, paint, Button::words(sign), hit, key, true);
        }
        self.hits.rects.push((Hit::Map, rect));
    }
}

impl Part for Card {
    fn calm(&self) -> bool {
        true
    }

    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        self.follow(shell);
        if let Some(calendar) = &mut self.calendar {
            let moves = calendar.update(shell, dt);
            if !calendar.writes() {
                self.calendar = None;
            }
            return moves;
        }
        if self.pastes
            && let Some(text) = shell.panels.borrow_mut().pasted.take()
        {
            self.pastes = false;
            match self.line {
                Some(Line::Notes) => self.notes.put(&text),
                Some(line) => {
                    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                    if let Some(field) = self.field(line) {
                        field.text.insert_str(field.caret, &text);
                        field.caret += text.len();
                    }
                }
                None => {}
            }
            self.changed = Some(Instant::now());
        }
        if self.changed.is_some_and(|at| at.elapsed() >= SAVES) {
            self.keep(shell);
        }
        // Half a place that is still written is looked for in vain.
        if let Some((id, _)) = self.of.as_ref().filter(|_| self.line != Some(Line::Place) && self.changed.is_none())
            && shell.config.calendar.maps
            && self.plan.point.is_none()
            && !self.plan.place.is_empty()
        {
            map::look(shell, id, &self.plan.place);
        }
        false
    }

    fn deadline(&self) -> Option<Instant> {
        if let Some(calendar) = &self.calendar {
            return calendar.deadline();
        }
        let blink = match self.line {
            Some(Line::Notes) => self.notes.deadline(true),
            Some(Line::Title) => self.title.deadline(true),
            Some(Line::Place) => self.place.deadline(true),
            Some(Line::Link) => self.link.deadline(true),
            None => None,
        };
        blink.into_iter().chain(self.changed.map(|at| at + SAVES)).min()
    }

    fn busy(&self) -> bool {
        self.calendar.as_ref().map_or(self.notes.selecting(), |c| c.busy())
    }

    fn scrolls(&self) -> bool {
        self.calendar.as_ref().map_or(self.notes.scrolls(), |c| c.scrolls())
    }

    fn typing(&self) -> bool {
        self.calendar.as_ref().map_or(self.line.is_some(), |c| c.typing())
    }

    fn sight(&self) -> Option<[f32; 2]> {
        match self.line? {
            Line::Notes => Some(self.notes.sight().map(|y| y + self.area[1])),
            line => self.hits.rects.iter().find(|(hit, _)| *hit == Hit::Line(line)).map(|(_, r)| [r[1], r[1] + r[3]]),
        }
    }

    fn fingers(&mut self, shell: &Shell, stroke: crate::ui::input::Stroke) -> bool {
        self.calendar.as_mut().is_some_and(|c| c.fingers(shell, stroke))
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        if let Some(calendar) = &mut self.calendar {
            calendar.input(shell, offset(input, self.corner[0], self.corner[1]));
            return true;
        }
        if let Some(hit) = self.hits.feed(input) {
            self.run(shell, hit);
            return true;
        }
        let at = self.hits.pointer.at;
        let local = |p: [f32; 2]| [p[0] - self.area[0], p[1] - self.area[1]];
        match input {
            Input::Press(LEFT) => match at.filter(|p| inside(self.area, *p)) {
                Some(p) => self.notes.press(local(p)),
                // Beside all lines the writing ends.
                None if self.hits.under().is_none() && self.line.is_some() => self.choose(shell, None),
                None => {}
            },
            Input::Move(p) => self.notes.drag(local(p)),
            Input::Release(LEFT) | Input::Leave => self.notes.release(),
            Input::Scroll { dy, fingers } => self.notes.scroll(scrolled(dy, fingers, 40.0)),
            _ => {}
        }
        true
    }

    fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        if let Some(calendar) = &mut self.calendar {
            calendar.key(shell, key);
            return true;
        }
        if key.sym == Keysym::Escape {
            return false;
        }
        if matches!(key.sym, Keysym::Tab | Keysym::ISO_Left_Tab) {
            let all = [Line::Title, Line::Notes, Line::Place, Line::Link];
            let step = if key.sym == Keysym::Tab { 1 } else { all.len() - 1 };
            let next = self.line.and_then(|l| all.iter().position(|a| *a == l)).map_or(0, |at| (at + step) % all.len());
            self.choose(shell, Some(all[next]));
            return true;
        }
        let Some(line) = self.line else { return true };
        if line == Line::Notes {
            let act = self.notes.key(key);
            self.act(shell, act);
            return true;
        }
        if shortcut(key, 'v') {
            self.paste(shell);
            return true;
        }
        match self.field(line).map(|field| field.key(key)) {
            Some(Edit::Changed) => self.changed = Some(Instant::now()),
            Some(Edit::Accepted) => self.choose(shell, None),
            _ => {}
        }
        true
    }

    fn escape(&mut self, shell: &Shell) -> bool {
        self.calendar.as_mut().is_some_and(|c| {
            c.escape(shell);
            true
        })
    }

    fn close(&mut self, shell: &Shell) {
        self.keep(shell);
        self.line = None;
        self.calendar = None;
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, [w, h]: [f32; 2]) {
        if self.of.is_none() {
            return;
        }
        let theme = &shell.theme;
        self.hits.rects.clear();
        if let Some(calendar) = &mut self.calendar {
            let size = super::calendar::SIZE;
            self.corner = [((w - size[0]) / 2.0).round(), 1.0];
            return paint.with_origin(self.corner, |paint| calendar.draw(shell, paint, passes, size));
        }
        let (kind, wide) = (self.plan.kind, w - 2.0 * SIDE);
        let (icon, name) = match kind {
            Kind::Event => ("alarm", "Event"),
            Kind::Todo => ("check_box", "To do"),
            Kind::Birthday => ("cake", "Birthday"),
            Kind::Shifts => ("work", "Work"),
        };
        let tone = agenda::of(theme, kind);
        paint.centered(icon, Font::icons(22.0), [SIDE - 4.0, 0.0, 30.0, HEAD], tone);
        words(paint, if self.sure { "Once more to delete it" } else { name }, LETTERS, SIDE + 36.0, 13.0, if self.sure { theme.error } else { theme.text });
        self.hits.button(shell, paint, Button::icon("close"), Hit::Close, [w - 44.0, 6.0, 34.0, 34.0], true);
        let mut remove = Button::icon("delete");
        remove.active = self.sure;
        remove.tone = Some(theme.error);
        self.hits.button(shell, paint, remove, Hit::Remove, [w - 84.0, 6.0, 34.0, 34.0], true);
        if kind == Kind::Todo {
            let mut done = Button::icon("check");
            done.active = self.plan.done.is_some();
            done.tone = Some(tone);
            self.hits.button(shell, paint, done, Hit::Done, [w - 124.0, 6.0, 34.0, 34.0], true);
        }
        rule(paint, theme, 0.0, HEAD, w, false);
        self.write(shell, paint, Line::Title, "edit", "What is it?", [SIDE, TITLE, wide, LINE]);
        let row = [SIDE, WHEN, wide, 52.0];
        self.hits.rects.push((Hit::When, row));
        if self.hits.under() == Some(Hit::When) {
            agenda::lit(paint, theme, row);
        }
        paint.centered("schedule", Font::icons(20.0), [SIDE + 6.0, WHEN, 30.0, 52.0], theme.dull());
        let [when, bells] = phrase::tell(&self.plan);
        let when = paint.elided(&when, Font::mono(LETTERS), wide - 90.0);
        paint.label(&when, Font::mono(LETTERS), SIDE + 44.0, WHEN + 6.0, theme.text);
        let bells = paint.elided(&bells, Font::mono(SMALL), wide - 90.0);
        paint.label(&bells, Font::mono(SMALL), SIDE + 44.0, WHEN + 29.0, theme.dull());
        paint.centered("chevron_right", Font::icons(20.0), [w - SIDE - 30.0, WHEN, 26.0, 52.0], theme.edge());

        let half = ((wide - GAP) / 2.0).floor();
        let bottom = h - 16.0;
        let right = SIDE + half + GAP;
        self.write(shell, paint, Line::Place, "location_on", "Where is it?", [right, BODY, half, LINE]);
        let known = self.address().is_some();
        let key = if known { LINE + 8.0 } else { 0.0 };
        self.write(shell, paint, Line::Link, "link", "A page or a call", [right, bottom - LINE, half - key, LINE]);
        if known {
            self.hits.button(shell, paint, Button::icon("open_in_new"), Hit::Open, [right + half - LINE, bottom - LINE, LINE, LINE], true);
        }
        let top = BODY + LINE + 8.0;
        self.map(shell, paint, [right, top, half, bottom - LINE - 8.0 - top]);

        let sheet = [SIDE, BODY, half, bottom - BODY];
        let writes = self.line == Some(Line::Notes);
        paint.outline(sheet, if writes { theme.field() } else { [0.0; 4] }, if writes { theme.accent } else { theme.edge() }, 1.0, RADIUS);
        self.area = [sheet[0] + 12.0, sheet[1] + 10.0, sheet[2] - 24.0, sheet[3] - 20.0];
        self.hits.rects.push((Hit::Line(Line::Notes), sheet));
        if self.notes.text().is_empty() && !writes {
            paint.label("Notes", Font::mono(LETTERS), self.area[0], self.area[1], theme.dull());
        }
        self.notes.draw(paint, theme, self.area, Font::mono(LETTERS), writes);
    }
}
