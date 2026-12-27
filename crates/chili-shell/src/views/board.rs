//! The dashboard of a tablet, inside the card from the middle of the status line. Its themes are
//! pages side by side: the tabs or a finger to the side turn them.

use std::time::Instant;

use chili_gfx::{Pass, renderer::Renderer};

use crate::{
    dash::{Column, Tab, kind_of},
    parts::{self, Part, topics::Topics},
    shell::Shell,
    views::badges,
    ui::{
        flick::Pace,
        input::{Input, Key, LEFT, inside, offset, scrolled},
        leaf::Leaf,
        paint::Paint,
        still::Still,
        theme::RADIUS,
    },
};

const PAD: f32 = 16.0;
const GAP: f32 = 10.0;
const LEFT_WIDE: f32 = 530.0;
const RIGHT_WIDE: f32 = 375.0;
const INNER: f32 = LEFT_WIDE + GAP + RIGHT_WIDE;
/// The widest the card may be.
pub const WIDE: f32 = INNER + 2.0 * PAD;
const TABS: f32 = 52.0;
const HEAD: f32 = 8.0 + TABS + GAP;
/// Columns that differ by less than this end together.
const EVEN: f32 = 24.0;
/// How tall the sheet of the edit mode is.
const SHEET: f32 = 600.0;
/// The finger has gone so far when it is clear where to.
const SURE: f32 = 12.0;

struct Slab {
    name: String,
    column: Column,
    part: Box<dyn Part>,
    tall: f32,
    /// On its page.
    rect: [f32; 4],
}

struct Page {
    name: String,
    slabs: Vec<Slab>,
    /// Its left column is the narrow one.
    narrow: bool,
    tall: f32,
    scroll: f32,
    /// Its picture while the pages turn.
    still: Still,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    /// Not clear yet: nobody was told of the finger.
    Unknown,
    Turns,
    /// A part of the page has it, a slider for one.
    Theirs(usize),
}

struct Press {
    from: [f32; 2],
    way: Way,
    pace: Pace,
}

pub struct Board {
    tabs: Topics,
    pages: Vec<Page>,
    /// The pictures of pages that are gone, to be freed.
    gone: Vec<Still>,
    leaf: Leaf,
    /// The pages turn: they go over the card as pictures.
    turning: bool,
    current: usize,
    at: Option<[f32; 2]>,
    press: Option<Press>,
    size: [f32; 2],
    /// What is typed into has to come into sight.
    reveal: bool,
    /// The block that was touched last is written in before the others.
    chosen: String,
    /// The sheet of the edit mode is in the place of the page.
    sheet: Option<Box<dyn Part>>,
}

/// Puts the blocks of a page in two columns with the wide ones under them, or in a single column
/// where there is no room for two. Returns the places and the height of it all.
fn lay(blocks: &[(Column, f32)], inner: f32, left_wide: f32) -> (Vec<[f32; 4]>, f32) {
    let mut rects = vec![[0.0; 4]; blocks.len()];
    let mut stack = |column: Option<Column>, x: f32, wide: f32, mut y: f32| {
        let mut last = None;
        for (i, (_, tall)) in blocks.iter().enumerate().filter(|(_, b)| column.is_none_or(|c| c == b.0)) {
            rects[i] = [x, y, wide, *tall];
            y += tall + GAP;
            last = Some(i);
        }
        (y, last)
    };
    if inner < INNER {
        let (end, _) = stack(None, PAD, inner, 0.0);
        return (rects, (end - GAP).max(0.0));
    }
    let (left, last_left) = stack(Some(Column::Left), PAD, left_wide, 0.0);
    let (right, last_right) = stack(Some(Column::Right), PAD + left_wide + GAP, INNER - GAP - left_wide, 0.0);
    let (end, _) = stack(Some(Column::Wide), PAD, INNER, left.max(right));
    let short = if left < right { last_left } else { last_right };
    if let Some(i) = short.filter(|_| (left - right).abs() < EVEN) {
        rects[i][3] += (left - right).abs();
    }
    (rects, (end - GAP).max(0.0))
}

/// The height of what may grow while it is open.
fn grown(shell: &Shell, name: &str) -> Option<f32> {
    match kind_of(name) {
        "devices" => Some(92.0 + parts::devices::rows(shell) as f32 * 38.0),
        "storage" => {
            let load = shell.load.borrow();
            load.stats.as_ref().map(|s| parts::storage::height(s.disks.len(), s.gpu.is_some()))
        }
        _ => None,
    }
}

impl Page {
    fn new(name: &str) -> Self {
        Self { name: name.to_owned(), slabs: Vec::new(), narrow: false, tall: 0.0, scroll: 0.0, still: Still::default() }
    }

    /// Has the widgets that the page has now, in their order. Those that are gone are dropped.
    fn follow(&mut self, shell: &Shell, theme: &Tab, dropped: &mut Vec<Box<dyn Part>>) {
        let mut old = std::mem::take(&mut self.slabs);
        for (column, names) in [(Column::Left, &theme.left), (Column::Right, &theme.right), (Column::Wide, &theme.wide)] {
            for name in names {
                if let Some(at) = old.iter().position(|s| &s.name == name) {
                    self.slabs.push(old.remove(at));
                    continue;
                }
                let exists = shell.panels.borrow().exists(name);
                if exists && let Some((part, [_, tall])) = parts::make(shell, name, INNER, 620.0) {
                    self.slabs.push(Slab { name: name.clone(), column, part, tall, rect: [0.0; 4] });
                }
            }
        }
        for mut slab in old {
            slab.part.close(shell);
            dropped.push(slab.part);
        }
        // The list of the notes is the narrow one, though it is on the left.
        self.narrow = theme.left == ["slips"] && theme.right == ["paper"];
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>) {
        let theme = &shell.theme;
        let editing = shell.panels.borrow().editing;
        for slab in &mut self.slabs {
            let [x, y, w, h] = slab.rect;
            paint.outline(slab.rect, theme.surface, theme.edge(), 1.0, RADIUS + 4.0);
            paint.with_clip(slab.rect, |paint| {
                paint.with_origin([x, y], |paint| {
                    slab.part.draw(shell, paint, passes, [w, h]);
                    if editing {
                        badges::draw(shell, paint, &slab.name, [w, h], RADIUS + 4.0, None);
                    }
                });
            });
        }
    }

    fn place(&mut self, shell: &Shell, inner: f32) {
        for slab in &mut self.slabs {
            slab.tall = grown(shell, &slab.name).unwrap_or(slab.tall);
        }
        let blocks: Vec<(Column, f32)> = self.slabs.iter().map(|s| (s.column, s.tall)).collect();
        let (rects, tall) = lay(&blocks, inner, if self.narrow { RIGHT_WIDE } else { LEFT_WIDE });
        for (slab, rect) in self.slabs.iter_mut().zip(rects) {
            slab.rect = rect;
        }
        self.tall = tall;
    }
}

impl Board {
    pub fn new() -> Self {
        Self {
            tabs: Topics::new(),
            pages: Vec::new(),
            gone: Vec::new(),
            leaf: Leaf::new(0, WIDE),
            turning: false,
            current: 0,
            chosen: String::new(),
            at: None,
            press: None,
            size: [WIDE, 0.0],
            reveal: false,
            sheet: None,
        }
    }

    /// Follows the theme that is chosen; returns whether it moves, and how tall the card has to be.
    pub fn update(&mut self, shell: &Shell, wide: f32, dropped: &mut Vec<Box<dyn Part>>, dt: f32) -> (bool, f32) {
        let themes: Vec<Tab> = shell.panels.borrow().themes().cloned().collect();
        self.current = shell.panels.borrow().theme_index();
        self.leaf.first = 0.0;
        self.leaf.last = themes.len() as f32 - 1.0;
        self.leaf.pitch = wide;
        if self.pages.is_empty() {
            self.leaf.jump(self.current as i32);
        }
        self.turning = self.leaf.step(self.current as i32, dt) || self.press.as_ref().is_some_and(|p| p.way == Way::Turns);
        let mut busy = self.turning;
        let leaf = self.leaf.value();
        shell.panels.borrow_mut().leaf = leaf;
        // Only what is seen lives.
        let wanted: Vec<&Tab> = themes
            .iter()
            .enumerate()
            .filter(|(i, _)| *i == self.current || (*i as f32 - leaf).abs() < 0.98)
            .map(|(_, theme)| theme)
            .collect();
        let (kept, gone): (Vec<Page>, Vec<Page>) =
            self.pages.drain(..).partition(|p| wanted.iter().any(|t| t.id == p.name));
        self.pages = kept;
        for mut page in gone {
            self.gone.push(std::mem::take(&mut page.still));
            Self::drop_page(shell, page, dropped);
        }
        for theme in wanted {
            let at = self.pages.iter().position(|p| p.name == theme.id).unwrap_or_else(|| {
                self.pages.push(Page::new(&theme.id));
                self.pages.len() - 1
            });
            self.pages[at].follow(shell, theme, dropped);
        }
        for page in &mut self.pages {
            page.place(shell, wide - 2.0 * PAD);
            for slab in &mut page.slabs {
                busy |= slab.part.update(shell, dt);
            }
        }
        let wants = shell.panels.borrow().sheet.is_some();
        if wants {
            let sheet = self.sheet.get_or_insert_with(|| parts::make(shell, "sheet", INNER, SHEET).expect("the sheet is always there").0);
            busy |= sheet.update(shell, dt);
            return (busy, HEAD + SHEET + PAD);
        }
        if let Some(mut sheet) = self.sheet.take() {
            sheet.close(shell);
            dropped.push(sheet);
        }
        let tall = self.page(shell).map_or(0.0, |at| self.pages[at].tall);
        // An empty page is seen as well.
        (busy, HEAD + tall.max(120.0) + PAD)
    }

    fn drop_page(shell: &Shell, page: Page, dropped: &mut Vec<Box<dyn Part>>) {
        for mut slab in page.slabs {
            slab.part.close(shell);
            dropped.push(slab.part);
        }
    }

    /// The card is gone, and what was in it rests.
    pub fn clear(&mut self, shell: &Shell, dropped: &mut Vec<Box<dyn Part>>) {
        for mut page in self.pages.drain(..) {
            self.gone.push(std::mem::take(&mut page.still));
            Self::drop_page(shell, page, dropped);
        }
        dropped.extend(self.sheet.take());
        self.press = None;
        self.at = None;
    }

    pub fn deadline(&self) -> Option<Instant> {
        let sheet = self.sheet.as_ref().and_then(|s| s.deadline());
        self.pages.iter().flat_map(|p| &p.slabs).filter_map(|s| s.part.deadline()).chain(sheet).min()
    }

    /// The page of the theme that is chosen.
    fn page(&self, shell: &Shell) -> Option<usize> {
        let name = shell.panels.borrow().current_theme().id.clone();
        self.pages.iter().position(|p| p.name == name)
    }

    /// Where the page begins on the card.
    fn origin(&self, page: usize) -> [f32; 2] {
        [(self.current as f32 - self.leaf.value()) * self.size[0], HEAD - self.pages[page].scroll]
    }

    /// The block of the chosen page at this point of the card.
    fn under(&self, shell: &Shell, p: [f32; 2]) -> Option<(usize, usize)> {
        if p[1] < HEAD {
            return None;
        }
        let page = self.page(shell)?;
        let [x, y] = self.origin(page);
        let slab = self.pages[page].slabs.iter().position(|s| inside(s.rect, [p[0] - x, p[1] - y]))?;
        Some((page, slab))
    }

    fn most(&self, page: usize) -> f32 {
        (self.pages[page].tall + PAD - (self.size[1] - HEAD)).max(0.0)
    }

    pub fn scrolls(&self, shell: &Shell, p: [f32; 2]) -> bool {
        if p[1] < HEAD {
            return false;
        }
        if let Some(sheet) = &self.sheet {
            return sheet.scrolls();
        }
        let theirs = self.under(shell, p).is_some_and(|(page, slab)| self.pages[page].slabs[slab].part.scrolls());
        theirs || self.page(shell).is_some_and(|page| self.most(page) > 0.5)
    }

    /// The block of the chosen page that waits for words.
    fn writes(&self, shell: &Shell) -> Option<(usize, usize)> {
        let page = self.page(shell)?;
        let slabs = &self.pages[page].slabs;
        let chosen = slabs.iter().position(|s| s.name == self.chosen && s.part.typing());
        let slab = chosen.or_else(|| slabs.iter().position(|s| s.part.typing()))?;
        Some((page, slab))
    }

    pub fn typing(&self, shell: &Shell) -> bool {
        match &self.sheet {
            Some(sheet) => sheet.typing(),
            None => self.writes(shell).is_some(),
        }
    }

    pub fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        if let Some(sheet) = self.sheet.as_mut() {
            return sheet.key(shell, key);
        }
        let Some((page, slab)) = self.writes(shell) else {
            return false;
        };
        self.reveal = true;
        self.pages[page].slabs[slab].part.key(shell, key)
    }

    /// Tells a block of the chosen page, in its own coordinates.
    fn tell(&mut self, shell: &Shell, slab: usize, inputs: &[Input]) {
        let Some(page) = self.page(shell) else { return };
        let [x, y] = self.origin(page);
        if let Some(slab) = self.pages[page].slabs.get_mut(slab) {
            for input in inputs {
                slab.part.input(shell, offset(*input, x + slab.rect[0], y + slab.rect[1]));
            }
        }
    }

    /// The finger goes to the side: a slider under it takes it, or the pages turn.
    fn decide(&mut self, shell: &Shell, from: [f32; 2]) -> Way {
        let still = self.sheet.is_some() || shell.panels.borrow().editing;
        if !still && let Some((page, slab)) = self.under(shell, from) {
            self.tell(shell, slab, &[Input::Move(from), Input::Press(LEFT)]);
            if self.pages[page].slabs[slab].part.busy() {
                return Way::Theirs(slab);
            }
            self.tell(shell, slab, &[Input::Leave, Input::Release(LEFT)]);
        }
        self.leaf.take();
        Way::Turns
    }

    pub fn input(&mut self, shell: &Shell, input: Input) {
        match input {
            Input::Move(p) => {
                self.at = Some(p);
                let Some(mut press) = self.press.take() else { return };
                press.pace.go(p[0]);
                let far = [p[0] - press.from[0], p[1] - press.from[1]];
                if press.way == Way::Unknown && far[0].abs() >= SURE && far[0].abs() > far[1].abs() {
                    press.way = self.decide(shell, press.from);
                }
                match press.way {
                    Way::Turns => self.leaf.pull(far[0]),
                    Way::Theirs(slab) => self.tell(shell, slab, &[input]),
                    Way::Unknown => {}
                }
                self.press = Some(press);
            }
            Input::Leave => self.at = None,
            Input::Press(LEFT) => {
                if let Some(p) = self.at {
                    self.press = Some(Press { from: p, way: Way::Unknown, pace: Pace::new(p[0]) });
                }
            }
            Input::Release(LEFT) => {
                let Some(press) = self.press.take() else { return };
                match press.way {
                    Way::Turns => {
                        let page = self.leaf.drop(press.pace.end());
                        let name = shell.panels.borrow().themes().nth(page.max(0) as usize).map(|t| t.id.clone());
                        if let Some(name) = name {
                            shell.panels.borrow_mut().choose(&name);
                        }
                    }
                    Way::Theirs(slab) => self.tell(shell, slab, &[input, Input::Leave]),
                    Way::Unknown => {
                        if let Some(p) = self.at {
                            self.tap(shell, p);
                        }
                    }
                }
            }
            Input::Scroll { dy, fingers } => {
                let Some(p) = self.at else { return };
                if let Some(sheet) = self.sheet.as_mut() {
                    sheet.input(shell, input);
                    return;
                }
                let under = self.under(shell, p);
                if let Some((page, slab)) = under
                    && self.pages[page].slabs[slab].part.scrolls()
                {
                    self.tell(shell, slab, &[Input::Move(p), input, Input::Leave]);
                } else if let Some(page) = self.page(shell) {
                    let most = self.most(page);
                    let scroll = &mut self.pages[page].scroll;
                    *scroll = (*scroll + scrolled(dy, fingers, 40.0)).clamp(0.0, most);
                }
            }
            _ => {}
        }
    }

    fn tap(&mut self, shell: &Shell, p: [f32; 2]) {
        let told = [Input::Move(p), Input::Press(LEFT), Input::Release(LEFT), Input::Leave];
        if p[1] < HEAD {
            for input in told {
                self.tabs.input(shell, offset(input, PAD, 8.0));
            }
        } else if let Some(sheet) = self.sheet.as_mut() {
            for input in told {
                sheet.input(shell, offset(input, PAD, HEAD));
            }
        } else if let Some((page, slab)) = self.under(shell, p) {
            let editing = shell.panels.borrow().editing;
            if !editing {
                self.chosen.clone_from(&self.pages[page].slabs[slab].name);
                self.tell(shell, slab, &told);
                return;
            }
            let [x, y] = self.origin(page);
            let slab = &self.pages[page].slabs[slab];
            let [left, top, wide, _] = slab.rect;
            if let Some(badge) = badges::under(shell, &slab.name, wide, [p[0] - x - left, p[1] - y - top]) {
                badges::run(shell, &slab.name.clone(), badge);
            }
        }
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, [w, h]: [f32; 2]) {
        // The keyboard makes the card lower, and may hide what it was called for.
        self.reveal |= self.size[1] != h;
        self.size = [w, h];
        if std::mem::take(&mut self.reveal)
            && let Some((page, slab)) = self.writes(shell)
        {
            let slab = &self.pages[page].slabs[slab];
            let [_, mut y, _, mut tall] = slab.rect;
            if let Some([top, bottom]) = slab.part.sight() {
                // A line more on both sides: the caret may be on its way there.
                y = (y + top - 30.0).max(0.0);
                tall = bottom - top + 60.0;
            }
            let view = h - HEAD - PAD;
            let page = &mut self.pages[page];
            page.scroll = page.scroll.max(y + tall - view).min(y).max(0.0);
        }
        for at in 0..self.pages.len() {
            let most = self.most(at);
            let page = &mut self.pages[at];
            page.scroll = page.scroll.min(most);
        }
        paint.with_origin([PAD, 8.0], |paint| self.tabs.draw(shell, paint, passes, [w - 2.0 * PAD, TABS]));
        let (leaf, turning) = (self.leaf.value(), self.turning);
        if let Some(sheet) = self.sheet.as_mut() {
            let rect = [PAD, HEAD, w - 2.0 * PAD, (h - HEAD - PAD).max(0.0)];
            paint.outline(rect, shell.theme.surface, shell.theme.edge(), 1.0, RADIUS + 4.0);
            paint.with_clip(rect, |paint| {
                paint.with_origin([rect[0], rect[1]], |paint| sheet.draw(shell, paint, passes, [rect[2], rect[3]]));
            });
            return;
        }
        let names: Vec<String> = shell.panels.borrow().themes().map(|t| t.id.clone()).collect();
        paint.with_clip([2.0, HEAD, w - 4.0, (h - HEAD - 2.0).max(0.0)], |paint| {
            for page in &mut self.pages {
                let at = names.iter().position(|n| *n == page.name).unwrap_or(0) as f32;
                let origin = [((at - leaf) * w).round(), HEAD - page.scroll.round()];
                if origin[0].abs() >= w {
                    continue;
                }
                let mut still = std::mem::take(&mut page.still);
                if turning {
                    let scroll = page.scroll.round();
                    still.draw(paint, passes, [origin[0], HEAD, w, h - HEAD], 0.0, |paint, passes| {
                        paint.with_origin([0.0, -scroll], |paint| page.draw(shell, paint, passes));
                    });
                } else {
                    still.free(paint.renderer);
                    paint.with_origin(origin, |paint| page.draw(shell, paint, passes));
                }
                page.still = still;
            }
        });
    }

    /// Frees the pictures of the pages that are gone.
    pub fn sweep(&mut self, renderer: &mut Renderer) {
        for mut still in self.gone.drain(..) {
            still.free(renderer);
        }
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        for still in self.pages.iter_mut().map(|p| &mut p.still).chain(&mut self.gone) {
            still.free(renderer);
        }
        for slab in self.pages.iter_mut().flat_map(|p| &mut p.slabs) {
            slab.part.free(renderer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCKS: [(Column, f32); 4] =
        [(Column::Left, 340.0), (Column::Right, 150.0), (Column::Right, 170.0), (Column::Wide, 130.0)];

    #[test]
    fn two_columns_end_together_over_the_wide_ones() {
        let (rects, tall) = lay(&BLOCKS, INNER, LEFT_WIDE);
        assert_eq!(rects[0], [PAD, 0.0, LEFT_WIDE, 340.0]);
        assert_eq!(rects[2][1] + rects[2][3], 340.0);
        assert_eq!(rects[3], [PAD, 350.0, INNER, 130.0]);
        assert_eq!(tall, 480.0);
    }

    #[test]
    fn a_narrow_card_has_one_column() {
        let (rects, tall) = lay(&BLOCKS, 600.0, LEFT_WIDE);
        assert!(rects.iter().all(|r| r[0] == PAD && r[2] == 600.0));
        assert_eq!(rects[3][1], 690.0);
        assert_eq!(tall, 820.0);
    }
}
