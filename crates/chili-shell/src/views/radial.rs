//! The menu around the pen or the fingers: all the programs, the program under the hand, its text,
//! its window, the pen and the shell, each in a ring of its own. Nothing has to be pressed in it. The hand goes to an
//! item: a way opens its own ring there, where the hand rests or turns, and what is no way is done
//! when the hand goes through it. A line leads back to the rings before, and so does the hand.
//! While the button of the pen or the fingers that called it are still down, the choice is made when
//! they are let go.

use std::{
    f32::consts::TAU,
    time::{Duration, Instant},
};

use chili_gfx::TextureId;

use super::{
    found,
    found::Found,
    launcher::Launcher,
    programs::{self, HOLD, Ring, Spot},
};
use crate::{
    shell::Shell,
    system::menus::{self, Act, Item, Part},
    ui::{
        input::{Input, Key, LEFT},
        marks::charge_with,
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{Color, alpha},
    },
};

/// From the middle to the items, and the size of an item.
const FAR: f32 = 128.0;
const ITEM: f32 = 64.0;
const MIDDLE: f32 = 104.0;
/// The hand is at an item from here on, and here it has gone through it.
const AT: f32 = FAR - ITEM / 2.0;
const THROUGH: f32 = FAR + ITEM / 2.0 + 8.0;
/// Taps farther than this are beside the menu.
const REACH: f32 = THROUGH + 10.0;
/// From the middle to the ring before, and the size of what is left of it.
const LINK: f32 = 150.0;
const KNOT: f32 = 52.0;
const LINE: f32 = 5.0;
const PICTURE: f32 = 36.0;
/// A hand that went less than this with the button held has not chosen.
const SLIP: f32 = 26.0;
/// A hand that came from elsewhere has to be this near to the middle first.
const NEAR: f32 = 70.0;
/// The hand rests when it goes less than `STILL` for this long.
const REST: Duration = Duration::from_millis(70);
const STILL: f32 = 5.0;
/// A turn is seen over this way, when the direction is so much another one (a cosine).
const BEND: f32 = 18.0;
const TURNED: f32 = 0.77;

/// The window under the hand.
#[derive(Debug, Clone, PartialEq)]
pub struct Under {
    pub address: String,
    pub class: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Middle,
    Item(usize),
    /// So many rings back.
    Back(usize),
}

/// What is shown around the hand.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    Root,
    Part(Part),
    Programs(Ring),
}

/// A ring on the way of the hand.
#[derive(Debug, Clone, PartialEq)]
struct Level {
    way: Way,
    icon: String,
    title: String,
    /// The direction it lies in from the ring before it.
    angle: f32,
}

/// The hand on its way over an item that leads to another ring.
struct Stroke {
    /// Where a turn is measured from.
    corner: [f32; 2],
    /// It came from the middle, and not along the ring.
    straight: bool,
    still: [f32; 2],
    since: Instant,
}

struct Press {
    hit: Option<Hit>,
    /// A ring has opened under it since.
    went: bool,
    at: [f32; 2],
    since: Instant,
}

pub struct Radial {
    open: bool,
    /// The button or the fingers that called it are still down.
    held: bool,
    /// A pen called it.
    pen: bool,
    /// Where it was called.
    called: [f32; 2],
    /// The panels of the shell opened it, and close it.
    ring: bool,
    under: Option<Under>,
    /// The rings that were gone through; the last one is seen.
    ways: Vec<Level>,
    items: Vec<Spot>,
    middle: [f32; 2],
    /// Where the ring comes out of, and how far it was from the ring before then.
    start: [f32; 2],
    link: f32,
    from: [f32; 2],
    /// The held hand has left the place where this ring opened.
    gone: bool,
    at: Option<[f32; 2]>,
    /// Where it was before that.
    last: Option<[f32; 2]>,
    /// The hand was near the middle, so that where it goes means something.
    armed: bool,
    /// It has not come from elsewhere.
    known: bool,
    stroke: Option<Stroke>,
    pressed: Option<Press>,
    /// The size of the screen.
    size: [f32; 2],
    grow: Spring,
    /// The items of a new ring come out of the middle.
    turn: Spring,
    lit: Vec<Spring>,
}

impl Radial {
    pub fn new() -> Self {
        Self {
            open: false,
            held: false,
            pen: false,
            called: [0.0; 2],
            ring: false,
            under: None,
            ways: Vec::new(),
            items: Vec::new(),
            middle: [0.0; 2],
            start: [0.0; 2],
            link: LINK,
            from: [0.0; 2],
            gone: false,
            at: None,
            last: None,
            armed: false,
            known: false,
            stroke: None,
            pressed: None,
            size: [0.0; 2],
            grow: Spring::new(0.0, 620.0, 40.0).precision(0.004),
            turn: Spring::new(1.0, 620.0, 40.0).precision(0.004),
            lit: Vec::new(),
        }
    }

    pub fn open(&self) -> bool {
        self.open
    }

    /// It is open as the programs of a tablet.
    pub fn ringed(&self) -> bool {
        self.open && self.ring
    }

    pub fn seen(&self) -> bool {
        self.open || self.grow.value > 0.01
    }

    pub fn call(&mut self, shell: &Shell, screen: &str, at: [f32; 2], size: [f32; 2], under: Option<Under>, pen: bool) {
        // It takes the place of the programs.
        self.leave(shell);
        {
            let mut panels = shell.panels.borrow_mut();
            if panels.open == "ring" && panels.screen == screen {
                panels.close();
            }
        }
        self.pen = pen;
        self.begin(shell, Way::Root, under);
        self.place(at, size);
        self.open = true;
        self.held = true;
        self.called = at;
        self.from = at;
        self.known = true;
        self.armed = self.far(at) < AT;
        self.grow.jump(0.0);
    }

    fn place(&mut self, at: [f32; 2], size: [f32; 2]) {
        let room = |at: f32, long: f32| at.min(long - REACH - 8.0).max(REACH + 8.0);
        self.middle = [room(at[0], size[0]), room(at[1], size[1])];
        self.start = self.middle;
        self.size = size;
    }

    fn far(&self, p: [f32; 2]) -> f32 {
        (p[0] - self.middle[0]).hypot(p[1] - self.middle[1])
    }

    fn begin(&mut self, shell: &Shell, way: Way, under: Option<Under>) {
        self.held = false;
        self.gone = false;
        self.at = None;
        self.pressed = None;
        self.armed = false;
        self.known = false;
        self.under = under;
        self.ways = vec![Level { way, icon: "close".into(), title: String::new(), angle: 0.0 }];
        self.fill(shell);
        self.turn.jump(1.0);
    }

    fn fill(&mut self, shell: &Shell) {
        let class = self.under.as_ref().map_or("", |u| u.class.as_str());
        self.items = match self.ways.last().map(|l| l.way) {
            Some(Way::Part(part)) => menus::of(&shell.config.menu, part, class).into_iter().map(Spot::Item).collect(),
            Some(Way::Programs(ring)) => programs::ring(shell, ring),
            Some(Way::Root) | None => Part::all(self.under.is_some(), self.pen)
                .into_iter()
                .map(|part| {
                    let name = shell.apps.borrow().owner(class).filter(|_| part == Part::Program).map(|e| e.name.clone());
                    Spot::Part(part, name.unwrap_or_else(|| part.look().1.into()))
                })
                .collect(),
        };
        self.stroke = None;
        self.lit = vec![Spring::new(0.0, 520.0, 34.0).precision(0.01); self.items.len()];
    }

    /// The ring in sight is another one now, and it opens at this point.
    fn turned(&mut self, shell: &Shell, start: [f32; 2], link: f32, at: [f32; 2]) {
        self.fill(shell);
        self.place(at, self.size);
        self.start = start;
        self.link = link;
        self.turn.jump(0.0);
        self.gone = false;
        self.from = at;
        self.known = true;
        self.armed = self.far(at) < AT;
        if let Some(pressed) = &mut self.pressed {
            pressed.went = true;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.held = false;
        self.pressed = None;
        self.stroke = None;
    }

    /// Closes it, also for the panels.
    pub fn leave(&mut self, shell: &Shell) {
        self.close();
        if std::mem::take(&mut self.ring) {
            let mut panels = shell.panels.borrow_mut();
            if panels.open == "ring" {
                panels.close();
            }
        }
    }

    /// What called it was let go.
    pub fn let_go(&mut self, shell: &Shell, screen: &str) {
        if !std::mem::take(&mut self.held) || !self.open {
            return;
        }
        self.stroke = None;
        if let Some(p) = self.at.filter(|_| self.gone) {
            match self.hit(p, true) {
                Some(Hit::Item(index)) => self.choose(shell, screen, index, p),
                Some(Hit::Back(count)) => self.back(shell, count, p),
                _ => {}
            }
        }
    }

    /// The directions of the ring: the first one belongs to the way back, if there is one.
    fn slots(&self) -> (f32, usize) {
        let back = self.ways.len() > 1;
        let first = if back { self.ways.last().map_or(0.0, |l| l.angle) + TAU / 2.0 } else { 0.0 };
        (first, self.items.len() + back as usize)
    }

    /// The direction of an item, from the top with the clock.
    fn angle(&self, index: usize) -> f32 {
        let (first, count) = self.slots();
        let index = index + (self.ways.len() > 1) as usize;
        (first + index as f32 / count.max(1) as f32 * TAU).rem_euclid(TAU)
    }

    /// The middles of the rings before, the nearest one first.
    fn knots(&self, middle: [f32; 2], link: f32) -> Vec<[f32; 2]> {
        let mut at = middle;
        let mut long = link;
        (1..self.ways.len())
            .rev()
            .map(|index| {
                at = toward(at, self.ways[index].angle, -long);
                long = LINK;
                at
            })
            .collect()
    }

    /// What is under a point. While the hand draws, the direction is enough.
    fn hit(&self, p: [f32; 2], direction: bool) -> Option<Hit> {
        let (x, y) = (p[0] - self.middle[0], p[1] - self.middle[1]);
        let far = x.hypot(y);
        if far < MIDDLE / 2.0 + 4.0 {
            return Some(Hit::Middle);
        }
        if !direction {
            let knots = self.knots(self.middle, LINK);
            if let Some(index) = knots.iter().position(|k| (p[0] - k[0]).hypot(p[1] - k[1]) < KNOT / 2.0 + 4.0) {
                return Some(Hit::Back(index + 1));
            }
        }
        let (first, count) = self.slots();
        if count == 0 || !direction && far > REACH {
            return None;
        }
        let part = (x.atan2(-y) - first).rem_euclid(TAU) / TAU;
        let slot = (part * count as f32).round() as usize % count;
        Some(match (self.ways.len() > 1, slot) {
            (true, 0) => Hit::Back(1),
            (true, slot) => Hit::Item(slot - 1),
            (false, slot) => Hit::Item(slot),
        })
    }

    /// Where this item leads, if it is not the end of the way.
    fn leads(&self, shell: &Shell, index: usize) -> Option<Level> {
        let (way, icon, title) = match self.items.get(index)? {
            Spot::Way { to, icon, title } => (Way::Programs(*to), *icon, *title),
            Spot::Part(Part::Programs, title) => (Way::Programs(Ring::Kinds), Part::Programs.look().0, title.as_str()),
            Spot::Part(part, title) => (Way::Part(*part), part.look().0, title.as_str()),
            // The programs of a tablet are around the hand already.
            Spot::Item(Item { act: Act::Shell(name), icon, title }) if name == "launcher" && shell.tablet() => {
                (Way::Programs(Ring::Kinds), icon.as_str(), title.as_str())
            }
            _ => return None,
        };
        Some(Level { way, icon: icon.into(), title: title.into(), angle: self.angle(index) })
    }

    fn back(&mut self, shell: &Shell, count: usize, at: [f32; 2]) {
        let Some(start) = count.checked_sub(1).and_then(|index| self.knots(self.middle, LINK).get(index).copied()) else { return };
        self.ways.truncate(self.ways.len() - count);
        self.turned(shell, start, LINK, at);
    }

    /// An item was chosen with the hand at this point.
    fn choose(&mut self, shell: &Shell, screen: &str, index: usize, at: [f32; 2]) {
        if let Some(level) = self.leads(shell, index) {
            let start = toward(self.middle, level.angle, FAR);
            self.ways.push(level);
            self.turned(shell, start, FAR, at);
            return;
        }
        match self.items.get(index) {
            Some(Spot::Item(item)) => {
                let act = item.act.clone();
                self.leave(shell);
                menus::act(shell, screen, &act, self.under.as_ref().map(|u| u.address.as_str()), self.called);
            }
            Some(Spot::App(found, _)) => {
                let found = found.clone();
                self.leave(shell);
                programs::launch(shell, &found);
            }
            Some(Spot::Search) => {
                self.leave(shell);
                shell.panels.borrow_mut().show("search", screen, shell.tablet());
            }
            Some(Spot::Way { .. } | Spot::Part(..)) | None => {}
        }
    }

    /// Opens the ring that the hand has come to.
    fn arrive(&mut self, shell: &Shell, screen: &str, at: [f32; 2]) {
        self.stroke = None;
        match self.hit(at, true) {
            Some(Hit::Item(index)) => self.choose(shell, screen, index, at),
            Some(Hit::Back(count)) => self.back(shell, count, at),
            _ => {}
        }
    }

    /// The hand goes over the menu.
    fn goes(&mut self, shell: &Shell, screen: &str, p: [f32; 2]) {
        let far = self.far(p);
        if !self.armed {
            self.armed = far < if self.known { AT } else { NEAR };
        }
        if !self.open || !self.armed || far < AT {
            self.stroke = None;
            return;
        }
        let leads = match self.hit(p, true) {
            Some(Hit::Back(_)) => true,
            Some(Hit::Item(index)) => {
                let leads = self.leads(shell, index).is_some();
                if !leads && !self.held && far >= THROUGH {
                    self.choose(shell, screen, index, p);
                    return;
                }
                leads
            }
            _ => false,
        };
        let now = Instant::now();
        let Some(stroke) = &mut self.stroke else {
            if leads {
                let straight = self.last.is_none_or(|last| (last[0] - self.middle[0]).hypot(last[1] - self.middle[1]) < AT);
                self.stroke = Some(Stroke { corner: p, straight, still: p, since: now });
            }
            return;
        };
        let corner = stroke.corner;
        let went = [p[0] - corner[0], p[1] - corner[1]];
        if went[0].hypot(went[1]) >= BEND {
            if stroke.straight && bends([corner[0] - self.middle[0], corner[1] - self.middle[1]], went) {
                self.arrive(shell, screen, corner);
                return;
            }
            stroke.corner = p;
        }
        if !leads {
            self.stroke = None;
        } else if (p[0] - stroke.still[0]).hypot(p[1] - stroke.still[1]) > STILL {
            stroke.still = p;
            stroke.since = now;
        }
    }

    /// Letters begin a search, for there may be real keys.
    pub fn key(&mut self, shell: &Shell, screen: &str, key: &Key) -> bool {
        let Some(text) = key.text.as_ref().filter(|t| !key.ctrl && !key.alt && !t.trim().is_empty() && !t.chars().any(char::is_control)) else {
            return false;
        };
        self.leave(shell);
        let mut panels = shell.panels.borrow_mut();
        panels.show("search", screen, shell.tablet());
        panels.typed = Some(text.clone());
        true
    }

    /// While it is open everything is for it.
    pub fn input(&mut self, shell: &Shell, screen: &str, input: Input) {
        match input {
            Input::Move(p) => {
                self.last = self.at.replace(p);
                self.gone |= (p[0] - self.from[0]).hypot(p[1] - self.from[1]) > SLIP;
                self.goes(shell, screen, p);
            }
            Input::Leave => {
                self.at = None;
                self.pressed = None;
                self.stroke = None;
            }
            Input::Press(LEFT) => self.pressed = self.at.map(|p| Press { hit: self.hit(p, false), went: false, at: p, since: Instant::now() }),
            Input::Release(LEFT) => {
                // Only what began here ends here, or what a finger has gone to from the middle.
                let (Some(pressed), Some(p)) = (self.pressed.take(), self.at) else { return };
                let hit = self.hit(p, false);
                let same = hit == pressed.hit && !pressed.went;
                match hit {
                    Some(Hit::Item(index)) if same || pressed.went || pressed.hit == Some(Hit::Middle) => self.choose(shell, screen, index, p),
                    Some(Hit::Back(count)) if same => self.back(shell, count, p),
                    Some(Hit::Middle) if same && self.ways.len() > 1 => self.back(shell, 1, p),
                    Some(Hit::Middle) | None if same => self.leave(shell),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// The program under a finger that rests on it.
    fn holding(&self) -> Option<(&str, Instant)> {
        let press = self.pressed.as_ref().filter(|_| self.open)?;
        let at = self.at?;
        let Some(Hit::Item(index)) = press.hit else { return None };
        let still = (at[0] - press.at[0]).hypot(at[1] - press.at[1]) < SLIP;
        match self.items.get(index)? {
            Spot::App(found, _) if still => match &found.open {
                Some(found::Act::App(id)) => Some((id, press.since + HOLD)),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        [self.holding().map(|h| h.1), self.stroke.as_ref().map(|s| s.since + REST)].into_iter().flatten().min()
    }

    /// Goes after the panels: a swipe brings the programs, and what else opens takes them away.
    fn follow(&mut self, shell: &Shell, screen: &str, size: [f32; 2]) -> Option<f32> {
        let (mine, pulled, around) = {
            let panels = shell.panels.borrow();
            (panels.open == "ring" && panels.screen == screen, panels.pulled("ring", screen), panels.around)
        };
        if !mine && pulled.is_none() {
            if std::mem::take(&mut self.ring) {
                self.close();
            }
            return None;
        }
        if !self.ring {
            self.ring = true;
            self.open = false;
            self.begin(shell, Way::Programs(Ring::Kinds), None);
        }
        // It comes with the finger, and stays where that let it go.
        if !self.open {
            self.place(around.unwrap_or([size[0] / 2.0, size[1] / 2.0]), size);
            self.open = mine;
        }
        pulled
    }

    pub fn update(&mut self, shell: &Shell, screen: &str, size: [f32; 2], dt: f32) -> bool {
        let pulled = self.follow(shell, screen, size);
        let now = Instant::now();
        let mut busy = false;
        if let Some(id) = self.holding().filter(|h| h.1 <= now).map(|h| h.0.to_owned()) {
            let at = self.at.unwrap_or(self.middle);
            self.leave(shell);
            shell.panels.borrow_mut().menu = Some((id, at));
            busy = true;
        }
        // Where the hand rests, there is the next ring.
        if self.stroke.as_ref().is_some_and(|s| s.since + REST <= now)
            && let Some(at) = self.at
        {
            self.arrive(shell, screen, at);
            busy = true;
        }
        self.grow.set(pulled.unwrap_or(if self.open { 1.0 } else { 0.0 }));
        self.turn.set(1.0);
        let current = self.current();
        busy |= self.grow.step(dt);
        busy |= self.turn.step(dt);
        for (index, lit) in self.lit.iter_mut().enumerate() {
            lit.set(if current == Some(Hit::Item(index)) { 1.0 } else { 0.0 });
            busy |= lit.step(dt);
        }
        busy
    }

    fn current(&self) -> Option<Hit> {
        let p = self.at.filter(|_| self.open)?;
        if self.held && !self.gone { None } else { self.hit(p, self.held || self.armed) }
    }

    fn emblem(&self, shell: &Shell) -> Option<TextureId> {
        let class = self.under.as_ref()?.class.to_lowercase();
        shell.icons.borrow_mut().get_or_any(&class, 48)
    }

    /// A round item with its icon or picture. What waits for the hand is as the shell is, and
    /// under the hand it is charged.
    fn token(&self, shell: &Shell, paint: &mut Paint, [x, y]: [f32; 2], size: f32, lit: f32, shown: f32, face: Face) {
        let theme = &shell.theme;
        let rect = [x - size / 2.0, y - size / 2.0, size, size].map(f32::round);
        paint.outline(rect, alpha(theme.surface, shown), alpha(if lit > 0.5 { theme.text } else { theme.text_dim }, shown), 1.0, size / 2.0);
        if lit > 0.01 {
            charge_with(paint, theme, alpha(theme.pick_color(), lit * shown), shell.look.drift, rect, size / 2.0);
        }
        let ink = alpha(theme.text, shown);
        let zoom = size / ITEM;
        match face {
            Face::Icon(icon) => paint.centered(icon, Font::icons(28.0), rect, ink),
            Face::Under => {
                let side = (PICTURE * zoom).round();
                match self.emblem(shell) {
                    Some(picture) => paint.image(picture, [(x - side / 2.0).round(), (y - side / 2.0).round(), side, side], 0.0, shown),
                    None => paint.centered(Part::Program.look().0, Font::icons(28.0), rect, ink),
                }
            }
            Face::App(found, runs) => {
                let side = (PICTURE * zoom).round();
                Launcher::emblem_as(shell, paint, [(x - side / 2.0).round(), (y - side / 2.0).round(), side, side], PICTURE, found, ink);
                if runs {
                    paint.rect([(x - 6.0).round(), (y + size / 2.0 - 9.0).round(), 12.0, 3.0], alpha(theme.accent, shown), 1.5);
                }
            }
        }
    }

    pub fn draw(&self, shell: &Shell, paint: &mut Paint) {
        let grow = self.grow.value;
        if grow <= 0.01 {
            return;
        }
        let theme = &shell.theme;
        let fade = grow.clamp(0.0, 1.0);
        let turn = self.turn.value;
        let part = turn.clamp(0.0, 1.0);
        let shown = fade * part;
        // The ring goes from its item to the place where the hand has stopped.
        let middle: [f32; 2] = std::array::from_fn(|i| self.start[i] + (self.middle[i] - self.start[i]) * turn);
        let wide = 2.0 * REACH * (0.6 + 0.4 * grow);
        paint.shadow([middle[0] - wide / 2.0, middle[1] - wide / 2.0, wide, wide], alpha(theme.surface, 0.55 * fade), wide / 2.0, 60.0);

        let knots = self.knots(middle, self.link + (LINK - self.link) * turn);
        let current = self.current();
        // An item goes along with the hand that takes it farther.
        let reach = |at: usize, hit: Hit| -> f32 {
            let lit = self.lit.get(at).map_or(0.0, |l| l.value.clamp(0.0, 1.0));
            let pulled = self.at.filter(|_| current == Some(hit) && (self.armed || self.held)).map_or(0.0, |p| (self.far(p) - FAR).clamp(0.0, 400.0));
            FAR * (0.45 + 0.55 * grow.min(turn)) + pulled * lit
        };
        let line = alpha(theme.text_dim, fade);
        let mut from = middle;
        for knot in &knots {
            draw_line(paint, from, *knot, line);
            from = *knot;
        }
        if let Some(hit @ Hit::Item(index)) = current {
            let lit = self.lit.get(index).map_or(0.0, |l| l.value.clamp(0.0, 1.0));
            draw_line(paint, middle, toward(middle, self.angle(index), reach(index, hit)), alpha(theme.text_dim, shown * lit));
        }
        for (index, knot) in knots.iter().enumerate() {
            let level = &self.ways[self.ways.len() - 2 - index];
            let lit = if current == Some(Hit::Back(index + 1)) { 1.0 } else { 0.0 };
            let icon = if level.icon == "close" { "arrow_back" } else { &level.icon };
            let face = if level.way == Way::Part(Part::Program) { Face::Under } else { Face::Icon(icon) };
            self.token(shell, paint, *knot, KNOT, lit, fade, face);
        }
        for (index, spot) in self.items.iter().enumerate() {
            let lit = self.lit.get(index).map_or(0.0, |l| l.value.clamp(0.0, 1.0));
            let at = toward(middle, self.angle(index), reach(index, Hit::Item(index)));
            let face = match spot {
                Spot::App(found, runs) => Face::App(found, *runs),
                Spot::Part(Part::Program, _) => Face::Under,
                other => Face::Icon(words(other).0),
            };
            self.token(shell, paint, at, ITEM + 8.0 * lit, lit, shown, face);
        }

        // The middle tells what the hand is at.
        let size = ITEM + (MIDDLE - ITEM) * part;
        let rect = [middle[0] - size / 2.0, middle[1] - size / 2.0, size, size].map(f32::round);
        let lit = current == Some(Hit::Middle) && self.pressed.is_some();
        paint.outline(rect, alpha(if lit { theme.hover() } else { theme.surface }, fade), alpha(theme.text_dim, fade), 2.0, size / 2.0);
        let ink = alpha(theme.text, fade);
        let name = match current {
            Some(Hit::Item(index)) => self.items.get(index).map(|spot| words(spot).1),
            Some(Hit::Back(_)) => Some("Back"),
            _ => None,
        };
        if let Some(name) = name {
            tell(paint, name, rect, ink);
            return;
        }
        let level = self.ways.last();
        let picture = level.filter(|l| l.way == Way::Part(Part::Program)).and_then(|_| self.emblem(shell));
        match (picture, level) {
            (Some(picture), _) => paint.image(picture, [middle[0] - 24.0, middle[1] - 24.0, 48.0, 48.0].map(f32::round), 0.0, fade),
            (None, Some(level)) if self.ways.len() > 1 => {
                paint.centered(&level.icon, Font::icons(28.0), [rect[0], rect[1] + size / 2.0 - 30.0, size, 28.0], ink);
                let title = paint.elided(&level.title, Font::mono(14.0), MIDDLE - 14.0);
                paint.centered(&title, Font::mono(14.0), [rect[0], rect[1] + size / 2.0 + 4.0, size, 18.0], ink);
            }
            _ => paint.centered("close", Font::icons(28.0), rect, ink),
        }
    }
}

enum Face<'a> {
    Icon(&'a str),
    App(&'a Found, bool),
    /// The program under the hand.
    Under,
}

fn words(spot: &Spot) -> (&str, &str) {
    match spot {
        Spot::Item(item) => (&item.icon, &item.title),
        Spot::Way { icon, title, .. } => (icon, title),
        Spot::App(found, _) => ("", &found.title),
        Spot::Search => ("search", "Search"),
        Spot::Part(part, title) => (part.look().0, title),
    }
}

/// So far from a point, in a direction from the top with the clock.
fn toward([x, y]: [f32; 2], angle: f32, far: f32) -> [f32; 2] {
    [x + far * angle.sin(), y - far * angle.cos()]
}

/// Whether the hand does not go on as it went.
fn bends(before: [f32; 2], now: [f32; 2]) -> bool {
    let long = before[0].hypot(before[1]) * now[0].hypot(now[1]);
    long > 0.0 && (before[0] * now[0] + before[1] * now[1]) / long < TURNED
}

/// A line is made of round touches, for the pipeline has no turned plates.
fn draw_line(paint: &mut Paint, a: [f32; 2], b: [f32; 2], color: Color) {
    let long = (b[0] - a[0]).hypot(b[1] - a[1]);
    let count = (long / 1.25).ceil().max(1.0);
    // They lie over each other, and together are as strong as the colour.
    let strong = 1.0 - (1.0 - color[3].min(0.98)).powf(1.25 / LINE);
    for n in 0..=count as usize {
        let t = n as f32 / count;
        let (x, y) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
        paint.rect([x - LINE / 2.0, y - LINE / 2.0, LINE, LINE], alpha(color, strong), LINE / 2.0);
    }
}

/// A name in the middle, on two lines if one is not enough.
fn tell(paint: &mut Paint, name: &str, rect: [f32; 4], ink: Color) {
    let font = Font::mono(14.0);
    let room = MIDDLE - 14.0;
    let first = name
        .match_indices(' ')
        .map(|(at, _)| at)
        .filter(|at| paint.measure(&name[..*at], font)[0] <= room)
        .last()
        .filter(|_| paint.measure(name, font)[0] > room);
    let half = rect[1] + rect[3] / 2.0;
    match first {
        Some(at) => {
            paint.centered(&name[..at], font, [rect[0], half - 18.0, rect[2], 18.0], ink);
            let rest = paint.elided(name[at..].trim(), font, room);
            paint.centered(&rest, font, [rect[0], half, rect[2], 18.0], ink);
        }
        None => {
            let name = paint.elided(name, font, room);
            paint.centered(&name, font, rect, ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(count: usize) -> Radial {
        let mut radial = Radial::new();
        radial.middle = [500.0, 500.0];
        radial.from = [500.0, 500.0];
        radial.items = (0..count).map(|_| Spot::Search).collect();
        radial
    }

    #[test]
    fn items_go_with_the_clock_from_the_top() {
        let radial = open(8);
        assert_eq!(radial.hit([500.0, 380.0], false), Some(Hit::Item(0)));
        assert_eq!(radial.hit([620.0, 500.0], false), Some(Hit::Item(2)));
        assert_eq!(radial.hit([500.0, 620.0], false), Some(Hit::Item(4)));
        assert_eq!(radial.hit([380.0, 500.0], false), Some(Hit::Item(6)));
        assert_eq!(radial.hit([490.0, 380.0], false), Some(Hit::Item(0)));
    }

    #[test]
    fn beside_it_there_is_nothing_but_the_direction() {
        let radial = open(4);
        assert_eq!(radial.hit([505.0, 505.0], false), Some(Hit::Middle));
        assert_eq!(radial.hit([900.0, 500.0], false), None);
        assert_eq!(radial.hit([900.0, 500.0], true), Some(Hit::Item(1)));
        assert_eq!(open(0).hit([600.0, 500.0], true), None);
    }

    fn deeper(radial: &mut Radial, angle: f32) {
        for angle in [0.0, angle] {
            radial.ways.push(Level { way: Way::Root, icon: String::new(), title: String::new(), angle });
        }
    }

    #[test]
    fn the_way_back_has_a_direction_of_its_own() {
        // The ring was opened to the right, so what was before is at the left.
        let mut radial = open(3);
        deeper(&mut radial, TAU / 4.0);
        assert_eq!(radial.hit([380.0, 500.0], true), Some(Hit::Back(1)));
        assert_eq!(radial.hit([500.0, 380.0], true), Some(Hit::Item(0)));
        assert_eq!(radial.hit([620.0, 500.0], true), Some(Hit::Item(1)));
        assert_eq!(radial.hit([500.0, 620.0], true), Some(Hit::Item(2)));
        for index in 0..3 {
            assert_eq!(radial.hit(toward(radial.middle, radial.angle(index), FAR), false), Some(Hit::Item(index)));
        }
        let knot = radial.knots(radial.middle, LINK)[0];
        assert!((knot[0] - 350.0).abs() < 0.1 && (knot[1] - 500.0).abs() < 0.1, "{knot:?}");
    }

    #[test]
    fn a_turn_is_not_a_slip() {
        assert!(!bends([100.0, 0.0], [20.0, 6.0]));
        assert!(bends([100.0, 0.0], [2.0, 20.0]));
        assert!(bends([100.0, 0.0], [-20.0, 0.0]));
    }
}
