//! A widget of another program: what it prints, drawn as the shell draws its own.

use std::{
    collections::{BTreeMap, HashMap},
    time::{Duration, Instant},
};

use chili_gfx::Pass;
use chili_ipc::{Request, Visibility};

use super::{Part, meter, rule, scope, words, words_width};
use crate::{
    shell::{Message, Shell},
    system::widgets::{Align, Custom, Item, Picture, Runner, Shown, Size},
    ui::{
        button::Button,
        editor::shortcut,
        field::{Edit, Field},
        input::{Input, Key, Keysym, LEFT, Pointer, inside, scrolled},
        paint::Paint,
        reader::Reader,
        text::Font,
        theme::{Color, LETTERS, RADIUS, Theme, alpha, hex},
    },
};

const SIDE: f32 = 18.0;
const GAP: f32 = 8.0;
/// How tall a line to write in is.
const LINE: f32 = 36.0;

pub struct Guest {
    id: String,
    /// Nothing, if it is not installed any more.
    custom: Option<Custom>,
    runner: Option<Runner>,
    pointer: Pointer,
    hits: Vec<(String, [f32; 4])>,
    pressed: Option<String>,
    scroll: f32,
    more: f32,
    /// What is written, by the names of the lines, and these names as they were drawn last.
    fields: HashMap<String, Field>,
    lines: Vec<String>,
    /// The line that was clicked; without it the first one is written in, but not on a tablet.
    line: Option<String>,
    /// The line that takes the keys, while they are drawn.
    focus: Option<String>,
    /// The text of the clipboard is on its way.
    pastes: bool,
    /// The end is in sight, and stays there if the program wants it.
    tail: bool,
    /// It has to be drawn again.
    again: bool,
    /// How tall what stays at the bottom is.
    foot: f32,
    /// Selects in the text that scrolls, and where that text is seen.
    reader: Reader,
    area: [f32; 4],
}

/// `text`, `dim`, `accent`, `error` or `#rrggbb`.
fn tone(theme: &Theme, name: &str, plain: Color) -> Color {
    match name {
        "text" => theme.text,
        "dim" => theme.text_dim,
        "accent" => theme.accent,
        "error" => theme.error,
        name if name.len() == 7 && name.starts_with('#') && name[1..].bytes().all(|b| b.is_ascii_hexdigit()) => hex(name),
        _ => plain,
    }
}

fn points(size: Size) -> f32 {
    match size {
        Size::Small => 13.0,
        Size::Normal => LETTERS,
        Size::Big => 26.0,
        Size::Huge => 48.0,
    }
}

fn across(align: Align, room: f32, wide: f32) -> f32 {
    match align {
        Align::Left => 0.0,
        Align::Center => (room - wide) / 2.0,
        Align::Right => room - wide,
    }
}

impl Guest {
    pub fn new(id: &str, custom: Option<Custom>) -> Self {
        Self {
            id: id.to_owned(),
            custom,
            runner: None,
            pointer: Pointer::default(),
            hits: Vec::new(),
            pressed: None,
            scroll: 0.0,
            more: 0.0,
            fields: HashMap::new(),
            lines: Vec::new(),
            line: None,
            focus: None,
            pastes: false,
            tail: true,
            again: false,
            foot: 0.0,
            reader: Reader::default(),
            area: [0.0; 4],
        }
    }

    /// The line that takes the keys.
    fn written(&self, shell: &Shell) -> Option<&String> {
        let chosen = self.line.as_ref().filter(|line| self.lines.contains(line));
        chosen.or_else(|| self.lines.first().filter(|_| !shell.tablet()))
    }

    fn settings(&self, shell: &Shell) -> BTreeMap<String, String> {
        let panels = shell.panels.borrow();
        let mut all = BTreeMap::new();
        for setting in panels.dash.settings(&self.id) {
            if setting.ask == crate::dash::Ask::City {
                all.insert("zone".to_owned(), panels.dash.setting(&self.id, "zone"));
            }
            let text = panels.dash.setting(&self.id, &setting.key);
            all.insert(setting.key, text);
        }
        all
    }

    fn run(&mut self, shell: &Shell) {
        // What is typed into a setting is not finished while the sheet is there.
        let waits = shell.panels.borrow().sheet.is_some();
        if waits {
            return;
        }
        let settings = self.settings(shell);
        let Some(custom) = self.custom.as_ref().filter(|_| self.runner.as_ref().is_none_or(|r| r.settings != settings)) else {
            return;
        };
        // The picture of the last time is good until its turn is over.
        let rest = shell.pictures.borrow().get(&self.id).filter(|s| s.settings == settings && s.picture.is_ok()).and_then(|shown| {
            custom.interval().map(|every| every.saturating_sub(shown.at.elapsed()))
        });
        let (id, given, post) = (self.id.clone(), settings.clone(), shell.post());
        self.runner = None;
        self.runner = Some(Runner::start(custom.clone(), id.clone(), settings, rest.unwrap_or(Duration::ZERO), move |picture| {
            post(Message::Picture(id.clone(), Shown { picture, at: Instant::now(), settings: given.clone() }));
        }));
    }

    fn click(&mut self, id: &str, rect: [f32; 4], area: [f32; 4]) {
        if id.is_empty() {
            return;
        }
        // What the edge hides is not to be hit.
        let top = rect[1].max(area[1]);
        let bottom = (rect[1] + rect[3]).min(area[1] + area[3]);
        if bottom > top {
            self.hits.push((id.to_owned(), [rect[0], top, rect[2], bottom - top]));
        }
    }

    /// Draws an item and returns its height.
    fn item(&mut self, shell: &Shell, paint: &mut Paint, item: &Item, [x, y, w]: [f32; 3], area: [f32; 4]) -> f32 {
        let theme = &shell.theme;
        let seen = |tall: f32| y < area[1] + area[3] && y + tall > area[1];
        let lit = |guest: &Self, id: &str, rect: [f32; 4]| !id.is_empty() && guest.pointer.at.is_some_and(|p| inside(area, p) && inside(rect, p));
        let back = |guest: &Self, paint: &mut Paint, id: &str, rect: [f32; 4]| {
            if lit(guest, id, rect) {
                paint.rect([rect[0] - 6.0, rect[1] - 2.0, rect[2] + 12.0, rect[3] + 4.0], theme.hover(), RADIUS);
            }
        };
        match item {
            Item::Text { text, size, tone: of, align, id } => {
                // The breaks of lines are the same for the layout and for the selection.
                let text = text.replace("\r\n", "\n").replace('\r', "\n");
                let layout = paint.layout(&text, Font::mono(points(*size)), Some(w));
                let tall = layout.height;
                let left = x + across(*align, w, layout.width).max(0.0);
                // What is clicked is not selected, and the foot has its own area.
                let picked = if id.is_empty() && area == self.area { self.reader.put(&text, &layout, [left, y]) } else { Vec::new() };
                if seen(tall) {
                    back(self, paint, id, [x, y, w, tall]);
                    for rect in picked {
                        paint.rect(rect, alpha(theme.accent, 0.4), 0.0);
                    }
                    paint.draw_layout(&layout, left, y, tone(theme, of, theme.text));
                }
                self.click(id, [x, y, w, tall], area);
                tall
            }
            Item::Icon { icon, size, tone: of, align, id } => {
                let side = points(*size) * 1.4;
                let rect = [x + across(*align, w, side), y, side, side];
                if seen(side) {
                    back(self, paint, id, rect);
                    paint.centered(icon, Font::icons(side), rect, tone(theme, of, theme.text));
                }
                self.click(id, rect, area);
                side
            }
            Item::Pair { left, right, tone: of, id } => {
                let font = Font::mono(LETTERS);
                let name = paint.layout(left, font, None);
                let text = paint.layout(right, font, None);
                let tall = name.height.max(text.height);
                if seen(tall) {
                    back(self, paint, id, [x, y, w, tall]);
                    let room = (w - text.width - 10.0).max(0.0);
                    paint.with_clip([x, y, room, tall], |paint| paint.draw_layout(&name, x, y, theme.dull()));
                    paint.with_clip([x, y, w, tall], |paint| paint.draw_layout(&text, x + (w - text.width).max(0.0), y, tone(theme, of, theme.text)));
                }
                self.click(id, [x, y, w, tall], area);
                tall
            }
            Item::Meter { value } => {
                if seen(16.0) {
                    meter(paint, theme, [x, y, w, 16.0], shell.look.drift, *value, theme.pick_color());
                }
                16.0
            }
            Item::Chart { values } => {
                if seen(64.0) {
                    let rect = super::screen(paint, theme, [x, y, w, 64.0]);
                    scope(paint, theme, rect, shell.look.drift, 0.0, 0.0, values, theme.pick_color());
                }
                64.0
            }
            Item::Button { text, icon, active, id } => {
                let mut button = if icon.is_empty() { Button::words(text) } else { Button::icon(icon) };
                let rect = [x, y, w, 34.0];
                button.active = *active;
                button.hovered = lit(self, id, rect);
                button.pressed = button.hovered && self.pressed.as_ref() == Some(id);
                if seen(34.0) {
                    button.draw(paint, theme, rect);
                }
                self.click(id, rect, area);
                34.0
            }
            Item::Input { id, hint } => {
                let rect = [x, y, w, LINE];
                // The first time nobody knows yet which lines there are.
                let first = self.focus.is_none() && self.lines.is_empty() && !shell.tablet();
                let focused = first || self.focus.as_ref() == Some(id);
                self.lines.push(id.clone());
                let field = self.fields.entry(id.clone()).or_default();
                if seen(LINE) {
                    paint.outline(rect, theme.field(), if focused { theme.accent } else { theme.edge() }, 1.0, RADIUS);
                    field.draw(paint, theme, [x + 12.0, y, w - 24.0, LINE], 1.0, hint, focused);
                }
                self.click(id, rect, area);
                LINE
            }
            Item::Row { items, gap } => {
                let gap = gap.clamp(0.0, 200.0);
                let wide = ((w + gap) / items.len().max(1) as f32 - gap).max(1.0);
                let tall = items.iter().enumerate().map(|(i, item)| self.item(shell, paint, item, [x + i as f32 * (wide + gap), y, wide], area));
                tall.fold(0.0, f32::max)
            }
            Item::Rule => {
                if seen(1.0) {
                    rule(paint, theme, x - SIDE, y, w + 2.0 * SIDE, false);
                }
                1.0
            }
            Item::Space { size } => size.clamp(0.0, 400.0),
            Item::Unknown => 0.0,
        }
    }
}

impl Part for Guest {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        self.run(shell);
        // The hand that selects is over the edge, so the text goes on under it.
        if self.reader.selecting()
            && let Some(p) = self.pointer.at
        {
            let [_, top, _, tall] = self.area;
            let over = (p[1] - top).min(0.0) + (p[1] - top - tall).max(0.0);
            let to = (self.scroll + over * 12.0 * dt).clamp(0.0, self.more.max(0.0));
            if to != self.scroll {
                self.scroll = to;
                self.tail = to >= self.more - 1.0;
                self.reader.drag(p);
                self.again = true;
            }
        }
        if self.pastes
            && let Some(text) = shell.panels.borrow_mut().pasted.take()
        {
            self.pastes = false;
            if let Some(field) = self.written(shell).cloned().and_then(|line| self.fields.get_mut(&line)) {
                let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                field.text.insert_str(field.caret, &text);
                field.caret += text.len();
            }
        }
        std::mem::take(&mut self.again)
    }

    fn scrolls(&self) -> bool {
        self.more > 1.0
    }

    fn deadline(&self) -> Option<Instant> {
        let line = self.line.as_ref().filter(|line| self.lines.contains(line)).or(self.lines.first())?;
        self.fields.get(line)?.deadline(true)
    }

    fn typing(&self) -> bool {
        self.line.as_ref().is_some_and(|line| self.lines.contains(line))
    }

    fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        if shortcut(key, 'c')
            && let Some(words) = self.reader.picked()
        {
            crate::settings::copy(words);
            return true;
        }
        if shortcut(key, 'a') && self.reader.touched() {
            self.reader.select_all();
            return true;
        }
        let Some(line) = self.written(shell).cloned() else { return false };
        let Some(field) = self.fields.get_mut(&line) else { return false };
        // On an empty line the arrows turn the themes, and Tab does it always.
        let turns = matches!(key.sym, Keysym::Left | Keysym::Right) && field.text.is_empty();
        if turns || matches!(key.sym, Keysym::Escape | Keysym::Tab | Keysym::ISO_Left_Tab) {
            return false;
        }
        if shortcut(key, 'v') {
            self.pastes = true;
            shell.panels.borrow_mut().awaits = true;
            super::memo::fetch(shell);
            return true;
        }
        match field.key(key) {
            Edit::Nothing => return false,
            Edit::Accepted => {
                let text = field.text.trim().to_owned();
                if let Some(runner) = self.runner.as_ref().filter(|_| !text.is_empty()) {
                    runner.text(&line, &text);
                    field.clear();
                    self.tail = true;
                }
            }
            Edit::Changed | Edit::Moved => {}
        }
        true
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        let under = self.pointer.at.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(id, _)| id.clone());
        match input {
            Input::Leave => {
                self.pressed = None;
                self.reader.release();
            }
            Input::Press(LEFT) => {
                match self.pointer.at.filter(|p| under.is_none() && inside(self.area, *p)) {
                    Some(p) => self.reader.press(p),
                    // The keys are for the line now.
                    None if under.as_ref().is_some_and(|id| self.lines.contains(id)) => self.reader.clear(),
                    None => {}
                }
                self.pressed = under;
            }
            Input::Move(p) => self.reader.drag(p),
            Input::Release(LEFT) => {
                self.reader.release();
                if let Some(id) = self.pressed.take().filter(|id| Some(id) == under.as_ref())
                {
                    if self.lines.contains(&id) {
                        self.line = Some(id);
                        if shell.tablet() {
                            shell.ask(Request::Keyboard { keyboard: Visibility::Show });
                        }
                    } else if let Some(runner) = &self.runner {
                        runner.click(&id);
                    }
                }
            }
            Input::Scroll { dy, fingers } => {
                self.scroll = (self.scroll + scrolled(dy, fingers, 40.0)).clamp(0.0, self.more.max(0.0));
                self.tail = self.scroll >= self.more - 1.0;
            }
            _ => {}
        }
        true
    }

    fn close(&mut self, _shell: &Shell) {
        self.runner = None;
        self.line = None;
        self.reader.clear();
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        self.hits.clear();
        self.reader.begin();
        self.area = [0.0; 4];
        self.focus = self.written(shell).cloned();
        self.lines.clear();
        let shown = shell.pictures.borrow().get(&self.id).map(|s| s.picture.clone());
        let picture: Picture = match (&self.custom, shown) {
            (None, _) => {
                paint.centered("This widget is not installed", Font::mono(LETTERS), [0.0, 0.0, w, h], theme.dull());
                return;
            }
            (Some(_), None) => {
                paint.centered("...", Font::mono(LETTERS), [0.0, 0.0, w, h], theme.dull());
                return;
            }
            (Some(custom), Some(Err(error))) => {
                words(paint, &custom.name, LETTERS, SIDE, 13.0, theme.text);
                paint.with_clip([0.0, 0.0, w, h - 10.0], |paint| paint.paragraph(&error, Font::mono(13.0), SIDE, 44.0, w - 2.0 * SIDE, theme.error));
                return;
            }
            (Some(_), Some(Ok(picture))) => picture,
        };
        let mut top = 14.0;
        if !picture.title.is_empty() {
            let wide = words_width(paint, &picture.title, LETTERS).min(w - 2.0 * SIDE);
            paint.with_clip([SIDE, 0.0, wide, 46.0], |paint| words(paint, &picture.title, LETTERS, SIDE, 13.0, theme.dull()));
            rule(paint, theme, 0.0, 46.0, w, false);
            top = 58.0;
        }
        let mut foot = 0.0;
        if !picture.foot.is_empty() {
            // How tall it is becomes known as it is drawn, so the first time it is out of sight.
            let all = [0.0, 0.0, w, h];
            let tall = std::mem::replace(&mut self.foot, 0.0);
            let from = h - 14.0 - tall;
            let mut y = if tall > 0.0 { from } else { h };
            let start = y;
            for item in &picture.foot {
                y += self.item(shell, paint, item, [SIDE, y, w - 2.0 * SIDE], all) + GAP;
            }
            self.foot = y - GAP - start;
            self.again |= (self.foot - tall).abs() > 0.5;
            foot = self.foot + GAP;
        }
        let area = [0.0, top, w, h - top - 12.0 - foot];
        self.area = area;
        self.scroll = self.scroll.clamp(0.0, self.more.max(0.0));
        let from = top - self.scroll.round();
        let mut y = from;
        paint.with_clip(area, |paint| {
            for item in &picture.items {
                y += self.item(shell, paint, item, [SIDE, y, w - 2.0 * SIDE], area) + GAP;
            }
        });
        self.more = y - GAP - from - area[3];
        self.again |= self.reader.end();
        if picture.follow && self.tail && !self.reader.selecting() && self.more > 0.0 && (self.scroll - self.more).abs() > 0.5 {
            self.scroll = self.more;
            self.again = true;
        }
    }
}
