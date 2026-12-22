//! The window of the wallpaper: the pictures to choose from, the one under the pointer closer, and
//! the effects beside them.

use std::time::{SystemTime, UNIX_EPOCH};

use chili_gfx::Pass;
use chili_ipc::{Item, Request, SearchKind};

use super::{
    Part,
    effects::{self, Effects},
    rule,
};
use crate::{
    shell::Shell,
    ui::{
        button::Button,
        input::{Input, LEFT, Pointer, Stroke, inside, offset},
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS, alpha},
    },
};

const GAP: f32 = 10.0;
/// A picture is about as wide as this.
const CELL: f32 = 270.0;
/// The shape of a picture, like the one of a screen.
const SHAPE: f32 = 9.0 / 16.0;
const HEAD: f32 = 56.0;
const SIDE: f32 = 400.0;
/// Without so much width the effects take the place of the pictures.
const WIDE: f32 = 860.0;

/// Its size in this room.
pub fn size(shell: &Shell, drawer: f32, width: f32, tall: f32) -> [f32; 2] {
    if !shell.config.wallpaper.enabled {
        return [drawer, effects::height().min(tall)];
    }
    // The modes and the levels stand beside it.
    [(width - 740.0).clamp(drawer, 1180.0), 720.0_f32.min(tall)]
}

fn items(shell: &Shell) -> &[Item] {
    shell.answers.get(&SearchKind::Wallpapers).map(|(_, items)| items.as_slice()).unwrap_or_default()
}

/// The pictures in rows.
pub struct Pictures {
    pointer: Pointer,
    asked: bool,
    scroll: Spring,
    /// How much longer it is than its room.
    more: f32,
    size: [f32; 2],
    cells: Vec<(String, [f32; 4])>,
    pressed: Option<String>,
    /// The one that is set was brought into sight.
    found: bool,
}

impl Pictures {
    pub fn new() -> Self {
        Self {
            pointer: Pointer::default(),
            asked: false,
            scroll: Spring::new(0.0, 300.0, 34.0).precision(0.3),
            more: 0.0,
            size: [0.0; 2],
            cells: Vec::new(),
            pressed: None,
            found: false,
        }
    }

    /// The picture under the pointer.
    fn under(&self) -> Option<&str> {
        let p = self.pointer.at.filter(|p| inside([0.0, 0.0, self.size[0], self.size[1]], *p))?;
        let at = [p[0], p[1] + self.scroll.value];
        self.cells.iter().find(|(_, r)| inside(*r, at)).map(|(id, _)| id.as_str())
    }
}

impl Part for Pictures {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        if !self.asked {
            self.asked = true;
            shell.ask(Request::Search { kind: SearchKind::Wallpapers, text: String::new() });
        }
        self.scroll.step(dt)
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        match input {
            Input::Press(LEFT) => {
                self.pressed = self.under().map(str::to_owned);
                self.pressed.is_some()
            }
            Input::Release(LEFT) => match self.pressed.take() {
                Some(path) if self.under() == Some(&path) => {
                    shell.ask(Request::Wallpaper { path });
                    true
                }
                _ => false,
            },
            Input::Scroll { dy, fingers } => {
                let step = crate::ui::input::scrolled(dy, fingers, 60.0);
                let next = (self.scroll.target + step).clamp(0.0, self.more);
                self.scroll.set(next);
                if fingers {
                    self.scroll.jump(next);
                }
                true
            }
            Input::Move(_) | Input::Leave => true,
            _ => false,
        }
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        self.size = size;
        let items = items(shell);
        if items.is_empty() {
            if shell.answers.contains_key(&SearchKind::Wallpapers) {
                paint.centered("NO PICTURES", Font::mono(LETTERS), [0.0, 0.0, w, h], theme.text_dim);
            }
            self.cells.clear();
            return;
        }
        let columns = (w / CELL).round().max(2.0);
        // The bar of the scroll has room at the right.
        let cell_w = ((w - 10.0 + GAP) / columns).floor();
        let cell_h = ((cell_w - GAP) * SHAPE).round() + GAP;
        let rows = (items.len() as f32 / columns).ceil();
        let total = rows * cell_h - GAP;
        self.more = (total - h).max(0.0);
        let current = shell.state.wallpaper.as_deref().unwrap_or_default();
        if !self.found {
            self.found = true;
            if let Some(i) = items.iter().position(|item| item.id == current) {
                let middle = (i as f32 / columns).floor() * cell_h + (cell_h - GAP) / 2.0;
                self.scroll.jump((middle - h / 2.0).clamp(0.0, self.more));
            }
        }
        if self.scroll.target > self.more {
            self.scroll.jump(self.more);
        }
        let scroll = self.scroll.value;
        self.cells = items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let (column, row) = (i as f32 % columns, (i as f32 / columns).floor());
                (item.id.clone(), [column * cell_w, row * cell_h, cell_w - GAP, cell_h - GAP])
            })
            .collect();
        let hovered = self.under();
        let px = pixels(paint);
        paint.with_clip([0.0, 0.0, w, h], |paint| {
            for (item, (_, frame)) in items.iter().zip(&self.cells) {
                let seen = [frame[0], frame[1] - scroll, frame[2], frame[3]];
                if seen[1] + seen[3] < 0.0 || seen[1] > h {
                    continue;
                }
                paint.rect(seen, theme.low, RADIUS);
                if let Some(texture) = shell.icons.borrow_mut().wide(&item.id, px) {
                    paint.image(texture, seen, RADIUS, 1.0);
                }
                let over = hovered == Some(item.id.as_str());
                let on = item.id == current;
                if over {
                    let band = [seen[0], seen[1] + seen[3] - 28.0, seen[2], 28.0];
                    paint.rect(band, alpha(theme.surface, 0.85), 0.0);
                    paint.with_clip(band, |paint| {
                        paint.label(&item.title, Font::mono(14.0), band[0] + 8.0, band[1] + 5.0, theme.text);
                    });
                }
                if on {
                    let mark = [seen[0] + seen[2] - 34.0, seen[1] + 8.0, 26.0, 26.0];
                    paint.rect(mark, theme.accent, RADIUS);
                    paint.centered("check", Font::icons(18.0), mark, theme.surface);
                }
                let line = if on { theme.accent } else if over { theme.text } else { theme.edge() };
                paint.outline(seen, [0.0; 4], line, if on { 3.0 } else { 1.0 }, RADIUS);
            }
            if self.more > 0.0 {
                let long = (h * h / total).max(40.0);
                paint.rect([w - 3.0, (h - long) * scroll / self.more, 3.0, long], theme.dull(), 1.5);
            }
        });
    }
}

/// All of them are read once, for the largest place they are shown at.
fn pixels(paint: &Paint) -> u32 {
    ((SIDE - 32.0) * paint.scale).round() as u32
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    /// Any other picture.
    Random,
    Folders,
    /// The effects in place of the pictures.
    Effects,
}

pub struct Wallpapers {
    pointer: Pointer,
    pictures: Pictures,
    effects: Effects,
    size: [f32; 2],
    /// On a narrow one: the effects are shown.
    turned: bool,
    /// There are no pictures if another program draws the wallpaper.
    bare: bool,
    pressed: Option<Hit>,
}

impl Wallpapers {
    pub fn new(shell: &Shell) -> Self {
        Self {
            pointer: Pointer::default(),
            pictures: Pictures::new(),
            effects: Effects::new(),
            size: [0.0; 2],
            turned: false,
            bare: !shell.config.wallpaper.enabled,
            pressed: None,
        }
    }

    fn wide(&self) -> bool {
        self.size[0] >= WIDE
    }

    /// Where the pictures are.
    fn grid(&self) -> Option<[f32; 4]> {
        let [w, h] = self.size;
        let room = if self.wide() { w - SIDE } else { w };
        let shown = !self.bare && (self.wide() || !self.turned);
        shown.then_some([16.0, HEAD + 10.0, room - 26.0, h - HEAD - 26.0])
    }

    /// Where the large picture is, if there is room for it.
    fn large(&self) -> Option<[f32; 4]> {
        let wide = SIDE - 32.0;
        let tall = (wide * SHAPE).round();
        let fits = self.size[1] >= tall + 50.0 + effects::height();
        (!self.bare && self.wide() && fits).then_some([self.size[0] - SIDE + 16.0, 16.0, wide, tall])
    }

    fn effects(&self) -> Option<[f32; 4]> {
        let [w, h] = self.size;
        if self.bare {
            return Some([0.0, 0.0, w, h]);
        }
        if self.wide() {
            let top = self.large().map_or(0.0, |r| r[1] + r[3] + 34.0);
            return Some([w - SIDE, top, SIDE, h - top]);
        }
        self.turned.then_some([0.0, HEAD, w, h - HEAD])
    }

    fn buttons(&self) -> Vec<(Hit, &'static str, [f32; 4])> {
        if self.bare {
            return Vec::new();
        }
        let mut all = vec![(Hit::Folders, "folder_open"), (Hit::Random, "shuffle")];
        if !self.wide() {
            all.insert(0, (Hit::Effects, "tune"));
        }
        let right = if self.wide() { self.size[0] - SIDE } else { self.size[0] } - 16.0;
        all.into_iter()
            .enumerate()
            .map(|(i, (hit, icon))| (hit, icon, [right - 46.0 - i as f32 * 52.0, 11.0, 46.0, 34.0]))
            .collect()
    }

    fn under(&self) -> Option<Hit> {
        let p = self.pointer.at?;
        self.buttons().into_iter().find(|(_, _, r)| inside(*r, p)).map(|(hit, _, _)| hit)
    }

    fn act(&mut self, shell: &Shell, hit: Hit) {
        match hit {
            Hit::Random => {
                let current = shell.state.wallpaper.as_deref().unwrap_or_default();
                let others: Vec<&Item> = items(shell).iter().filter(|item| item.id != current).collect();
                let dice = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.subsec_micros() as usize);
                if !others.is_empty() {
                    shell.ask(Request::Wallpaper { path: others[dice % others.len()].id.clone() });
                }
            }
            Hit::Folders => {
                let screen = shell.focused_screen();
                let mut panels = shell.panels.borrow_mut();
                panels.page = "wallpaper".into();
                panels.show("settings", &screen, shell.tablet());
            }
            Hit::Effects => self.turned = !self.turned,
        }
    }
}

impl Part for Wallpapers {
    fn busy(&self) -> bool {
        self.effects.busy()
    }

    fn fingers(&mut self, shell: &Shell, stroke: Stroke) -> bool {
        self.effects().is_some() && self.effects.fingers(shell, stroke)
    }

    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        self.pictures.update(shell, dt) | self.effects.update(shell, dt)
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        match input {
            Input::Press(LEFT) => self.pressed = self.under(),
            Input::Release(LEFT) => {
                if let Some(hit) = self.pressed.take()
                    && self.under() == Some(hit)
                {
                    self.act(shell, hit);
                    return true;
                }
            }
            _ => {}
        }
        let at = self.pointer.at;
        // The moves and the end of a press are for both, the rest for the one under the pointer.
        let whole = matches!(input, Input::Move(_) | Input::Leave | Input::Release(_));
        let mut taken = self.pressed.is_some();
        if let Some(r) = self.grid()
            && (whole || at.is_some_and(|p| inside(r, p)))
        {
            taken |= self.pictures.input(shell, offset(input, r[0], r[1]));
        }
        if let Some(r) = self.effects()
            && (whole || at.is_some_and(|p| inside(r, p)))
        {
            taken |= self.effects.input(shell, offset(input, r[0], r[1]));
        }
        taken
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let h = size[1];
        self.size = size;
        let over = self.under();
        if let Some(r) = self.grid() {
            let pictures = &mut self.pictures;
            paint.with_origin([r[0], r[1]], |paint| pictures.draw(shell, paint, passes, [r[2], r[3]]));
        }
        if let Some(r) = self.effects() {
            let effects = &mut self.effects;
            paint.with_origin([r[0], r[1]], |paint| effects.draw(shell, paint, passes, [r[2], r[3]]));
        }
        if self.bare {
            return;
        }
        let font = Font::mono(LETTERS);
        let room = if self.wide() { size[0] - SIDE } else { size[0] };
        let title = paint.measure("WALLPAPER", font);
        paint.label("WALLPAPER", font, 18.0, (HEAD - title[1]) / 2.0, theme.text);
        paint.label(&items(shell).len().to_string(), font, 30.0 + title[0], (HEAD - title[1]) / 2.0, theme.text_dim);
        for (hit, icon, r) in self.buttons() {
            let mut button = Button::icon(icon);
            button.active = hit == Hit::Effects && self.turned;
            button.hovered = over == Some(hit);
            button.pressed = button.hovered && self.pressed == Some(hit);
            button.draw(paint, theme, r);
        }
        rule(paint, theme, 0.0, HEAD, room, false);
        if !self.wide() {
            return;
        }
        rule(paint, theme, room, 0.0, h, true);
        let Some(r) = self.large() else { return };
        // The one under the pointer, or the one that is set.
        let current = shell.state.wallpaper.as_deref().unwrap_or_default();
        let id = self.pictures.under().unwrap_or(current);
        paint.rect(r, theme.low, RADIUS);
        if let Some(texture) = shell.icons.borrow_mut().wide(id, pixels(paint)) {
            paint.image(texture, r, RADIUS, 1.0);
        }
        paint.outline(r, [0.0; 4], if id == current { theme.accent } else { theme.edge() }, 1.0, RADIUS);
        let name = std::path::Path::new(id).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let line = [r[0], r[1] + r[3] + 6.0, r[2], 24.0];
        paint.with_clip(line, |paint| paint.label(&name, Font::mono(14.0), line[0], line[1] + 2.0, theme.text));
        rule(paint, theme, room, r[1] + r[3] + 34.0, SIDE, false);
    }
}
