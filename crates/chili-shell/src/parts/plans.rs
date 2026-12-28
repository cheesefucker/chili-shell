//! What the user plans for today, and the desk where a plan is written. The desk is in the calendar
//! too.

use std::time::{Duration, Instant};

use chili_gfx::Pass;
use chili_ipc::{Request, Visibility};
use jiff::{Timestamp, civil::Date};

use super::{
    Part,
    agenda::{Listing, midnight, today, tomorrow},
    memo::Hits,
    rule, words, words_width,
};
use crate::{
    shell::Shell,
    system::{
        agenda::Event,
        phrase,
        plans::{Kind, Plan, Planned},
    },
    ui::{
        button::Button,
        editor::shortcut,
        field::{Edit, Field},
        input::{Input, Key, Keysym},
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS},
    },
};

const HEAD: f32 = 46.0;
const SIDE: f32 = 18.0;
const GAP: f32 = 8.0;
const SMALL: f32 = 13.0;
pub const SIZE: [f32; 2] = [375.0, 322.0];
const DAY: i32 = 24 * 60;
/// How long before, with an hour and without one.
const BELLS: [[i32; 5]; 2] = [[7 * DAY, DAY, 120, 30, 0], [14 * DAY, 7 * DAY, 3 * DAY, DAY, 0]];
/// What can be written, for one who sees the line the first time.
const HINTS: [&str; 4] = ["врач 14 января 15:00", "bday Masha 03.05.1995", "Work 2/2 05.01 09:00-21:00", "buy a cable"];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Line,
    Bell(i32),
    Save,
    Remove,
    Leave,
}

/// One line for a plan, and what was understood of it.
#[derive(Default)]
pub struct Desk {
    open: bool,
    /// The one that is changed, and how it was.
    old: Option<(String, Plan)>,
    /// The day of a plan that has none in its line.
    of: Option<Date>,
    field: Field,
    hits: Hits<Hit>,
    pastes: bool,
    /// The button that throws it away was clicked once.
    sure: bool,
}

impl Desk {
    pub fn is_open(&self) -> bool {
        self.open
    }

    fn keyboard(shell: &Shell, keyboard: Visibility) {
        if shell.tablet() {
            shell.ask(Request::Keyboard { keyboard });
        }
    }

    /// For a new plan, on this day if the line has none.
    pub fn begin(&mut self, shell: &Shell, of: Option<Date>) {
        *self = Self { open: true, of, ..Self::default() };
        Self::keyboard(shell, Visibility::Show);
    }

    pub fn change(&mut self, shell: &Shell, id: &str) {
        let Some(plan) = shell.agenda.borrow().plans.get(id).cloned() else { return };
        *self = Self { open: true, ..Self::default() };
        self.field.set(&phrase::write(&plan));
        self.old = Some((id.to_owned(), plan));
    }

    pub fn close(&mut self, shell: &Shell) -> bool {
        let was = std::mem::take(&mut self.open);
        if was {
            Self::keyboard(shell, Visibility::Hide);
        }
        was
    }

    fn plan(&self) -> Plan {
        let mut plan = phrase::read(&self.field.text, today(), self.of);
        if let Some((_, old)) = &self.old {
            // The days that were moved are not in the line. With another rhythm they mean nothing.
            if (plan.kind, plan.day, plan.on, plan.off, plan.repeat) == (old.kind, old.day, old.on, old.off, old.repeat) {
                (plan.skip, plan.extra) = (old.skip.clone(), old.extra.clone());
            }
            if plan.kind == Kind::Todo {
                plan.done = old.done;
            }
        }
        plan
    }

    fn save(&mut self, shell: &Shell) {
        let plan = self.plan();
        if plan.title.is_empty() {
            return;
        }
        let id = self.old.take().map(|(id, _)| id);
        shell.agenda.borrow_mut().plan(|plans| plans.put(id.as_deref(), plan));
        self.close(shell);
    }

    fn act(&mut self, shell: &Shell, hit: Hit) {
        let sure = std::mem::take(&mut self.sure);
        match hit {
            Hit::Line => Self::keyboard(shell, Visibility::Show),
            Hit::Bell(before) => {
                let mut plan = self.plan();
                if plan.remind.contains(&before) {
                    plan.remind.retain(|b| *b != before);
                } else {
                    plan.remind.push(before);
                    plan.remind.sort_unstable_by(|a, b| b.cmp(a));
                }
                self.field.set(&phrase::write(&plan));
            }
            Hit::Save => self.save(shell),
            Hit::Remove if sure => {
                if let Some((id, _)) = self.old.take() {
                    shell.agenda.borrow_mut().plan(|plans| plans.remove(&id));
                }
                self.close(shell);
            }
            Hit::Remove => self.sure = true,
            Hit::Leave => {
                self.close(shell);
            }
        }
    }

    pub fn input(&mut self, shell: &Shell, input: Input) {
        if let Some(hit) = self.hits.feed(input) {
            self.act(shell, hit);
        }
    }

    pub fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        if !self.open {
            return false;
        }
        if key.sym == Keysym::Escape {
            return self.close(shell);
        }
        if matches!(key.sym, Keysym::Tab | Keysym::ISO_Left_Tab) {
            return false;
        }
        if shortcut(key, 'v') {
            self.pastes = true;
            shell.panels.borrow_mut().awaits = true;
            super::memo::fetch(shell);
            return true;
        }
        self.sure = false;
        if self.field.key(key) == Edit::Accepted {
            self.save(shell);
        }
        true
    }

    /// Takes what was asked from the clipboard.
    pub fn update(&mut self, shell: &Shell) -> bool {
        if !self.pastes {
            return false;
        }
        let Some(text) = shell.panels.borrow_mut().pasted.take() else { return false };
        self.pastes = false;
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        self.field.text.insert_str(self.field.caret, &text);
        self.field.caret += text.len();
        true
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.field.deadline(self.open)
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        self.hits.rects.clear();
        words(paint, if self.old.is_some() { "Change" } else { "New" }, LETTERS, SIDE, 13.0, theme.text);
        self.hits.button(shell, paint, Button::icon("close"), Hit::Leave, [w - SIDE - 32.0, 8.0, 32.0, 30.0], true);
        rule(paint, theme, 0.0, HEAD, w, false);
        let wide = w - 2.0 * SIDE;
        let line = [SIDE, HEAD + 12.0, wide, 38.0];
        self.hits.rects.push((Hit::Line, line));
        paint.outline(line, theme.field(), theme.accent, 1.0, RADIUS);
        self.field.draw(paint, theme, [line[0] + 12.0, line[1], wide - 24.0, line[3]], 1.0, "What and when", true);
        let small = Font::mono(SMALL);
        let mut y = line[1] + line[3] + 12.0;
        let plan = self.plan();
        if self.field.text.trim().is_empty() {
            for hint in HINTS {
                paint.label(hint, small, SIDE, y, theme.dull());
                y += 24.0;
            }
        } else {
            let [when, bells] = phrase::tell(&plan);
            for (text, tone) in [(when, theme.accent), (bells, theme.dull())] {
                let text = paint.elided(&text, small, wide);
                paint.label(&text, small, SIDE, y, tone);
                y += 23.0;
            }
            y += 6.0;
            if plan.day.is_some() {
                let bells = BELLS[usize::from(plan.minute.is_none())];
                let one = (wide + GAP) / bells.len() as f32 - GAP;
                for (i, before) in bells.into_iter().enumerate() {
                    let words = if before == 0 { "0".to_owned() } else { phrase::before(before) };
                    let mut button = Button::words(&words);
                    button.active = plan.remind.contains(&before);
                    self.hits.button(shell, paint, button, Hit::Bell(before), [SIDE + i as f32 * (one + GAP), y, one, 32.0], true);
                }
            }
        }
        let remove = if self.sure { "Sure?" } else { "Delete" };
        let buttons: Vec<(&str, Hit, bool)> =
            if self.old.is_some() { vec![(remove, Hit::Remove, true), ("Save", Hit::Save, !plan.title.is_empty())] } else { vec![("Add", Hit::Save, !plan.title.is_empty())] };
        let one = (wide + GAP) / buttons.len() as f32 - GAP;
        for (i, (words, hit, enabled)) in buttons.into_iter().enumerate() {
            let mut button = Button::words(words);
            button.active = hit == Hit::Save && enabled;
            self.hits.button(shell, paint, button, hit, [SIDE + i as f32 * (one + GAP), h - 50.0, one, 34.0], enabled);
        }
    }
}

/// What a click on a row of a list means for its plan.
pub fn tapped(shell: &Shell, desk: &mut Desk, plan: &Planned, checked: bool) {
    if checked {
        shell.agenda.borrow_mut().plan(|plans| plans.done(&plan.id, !plan.done));
    } else {
        desk.change(shell, &plan.id);
    }
}

/// Today and tomorrow, and what is to be done some day.
#[derive(Default)]
pub struct Today {
    list: Listing,
    desk: Desk,
    add: Hits<()>,
}

impl Today {
    fn days(shell: &Shell) -> Vec<(String, Vec<Event>)> {
        let agenda = shell.agenda.borrow();
        let (now, today) = (Timestamp::now().as_second(), today());
        let next = tomorrow(today);
        let of = |from: Date| agenda.between(midnight(from), midnight(tomorrow(from))).cloned();
        let mut first: Vec<Event> = of(today).collect();
        // What was done or is over goes under what is still to come.
        first.sort_by_key(|e| (e.plan.as_ref().is_some_and(|p| p.done) || !e.whole && e.end < now && e.start < now, e.start));
        let mut some = agenda.plans.someday(today);
        some.sort_by_key(|(_, plan)| plan.done.is_some());
        let some = some.into_iter().map(|(id, plan)| Event {
            title: plan.title,
            place: plan.place,
            call: None,
            start: 0,
            end: 0,
            whole: true,
            of: 0,
            plan: Some(Planned { id, day: today, kind: Kind::Todo, done: plan.done.is_some() }),
        });
        let all = [(String::new(), first), ("Tomorrow".to_owned(), of(next).collect()), ("Some day".to_owned(), some.collect())];
        all.into_iter().filter(|(_, events)| !events.is_empty()).collect()
    }
}

impl Part for Today {
    fn update(&mut self, shell: &Shell, _dt: f32) -> bool {
        self.desk.update(shell)
    }

    fn deadline(&self) -> Option<Instant> {
        let past = Timestamp::now().as_millisecond().rem_euclid(60_000) as u64;
        let minute = Instant::now() + Duration::from_millis(60_010 - past);
        Some(self.desk.deadline().map_or(minute, |blink| blink.min(minute)))
    }

    fn scrolls(&self) -> bool {
        !self.desk.is_open() && self.list.scrolls()
    }

    fn typing(&self) -> bool {
        self.desk.is_open()
    }

    fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        self.desk.key(shell, key)
    }

    fn escape(&mut self, shell: &Shell) -> bool {
        self.desk.close(shell)
    }

    fn close(&mut self, _shell: &Shell) {
        self.desk = Desk::default();
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        if self.desk.is_open() {
            self.desk.input(shell, input);
        } else if self.add.feed(input).is_some() {
            self.desk.begin(shell, None);
        } else if let Some((plan, checked)) = self.list.input(shell, input) {
            tapped(shell, &mut self.desk, &plan, checked);
        }
        true
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, [w, h]: [f32; 2]) {
        if self.desk.is_open() {
            self.desk.draw(shell, paint, [w, h]);
            return;
        }
        let theme = &shell.theme;
        let date = today();
        words(paint, "Today", LETTERS, SIDE, 13.0, theme.text);
        let left = SIDE + words_width(paint, "Today ", LETTERS) + 4.0;
        words(paint, &format!("{} {}", date.day(), crate::system::time::MONTHS[date.month() as usize - 1]), LETTERS, left, 13.0, theme.dull());
        self.add.rects.clear();
        self.add.button(shell, paint, Button::icon("add"), (), [w - SIDE - 32.0, 8.0, 32.0, 30.0], true);
        rule(paint, theme, 0.0, HEAD, w, false);
        let area = [0.0, HEAD + 4.0, w, h - HEAD - 12.0];
        let days = Self::days(shell);
        if days.is_empty() {
            paint.centered("Nothing for today", Font::mono(LETTERS), area, theme.dull());
        }
        self.list.list(shell, paint, area, &days);
    }
}
