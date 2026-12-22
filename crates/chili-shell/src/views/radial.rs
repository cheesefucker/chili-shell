//! The menu around the pen or the fingers, ring after ring: what the program under them is asked
//! for most, the shell itself, and on a tablet all the programs. The middle goes back. A button of
//! the pen that is held chooses when it is let go, and opens the next ring where it rests; let go
//! at once, or called by the fingers, the menu stays and takes taps.

use std::{
    f32::consts::TAU,
    time::{Duration, Instant},
};

use super::{
    found,
    launcher::Launcher,
    programs::{self, HOLD, Ring, Spot},
};
use crate::{
    shell::Shell,
    system::menus::{self, Act, Item},
    ui::{
        input::{Input, Key, LEFT},
        marks::charge_with,
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::alpha,
    },
};

/// From the middle to the items, and the size of an item.
const FAR: f32 = 142.0;
const ITEM: f32 = 96.0;
const MIDDLE: f32 = 72.0;
/// The ground reaches this far.
const REACH: f32 = FAR + ITEM / 2.0 + 14.0;
const PICTURE: f32 = 44.0;
/// A hand that went less than this with the button held has not chosen.
const SLIP: f32 = 26.0;
/// The held pen opens a ring where it rests this long.
const REST: Duration = Duration::from_millis(320);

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
}

/// What is shown around the hand.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    Program,
    Shell,
    Programs(Ring),
}

struct Press {
    hit: Option<Hit>,
    at: [f32; 2],
    since: Instant,
}

pub struct Radial {
    open: bool,
    /// The button that called it is still held.
    held: bool,
    /// The panels of the shell opened it, and close it.
    ring: bool,
    under: Option<Under>,
    /// The rings that were gone through; the last one is seen.
    ways: Vec<Way>,
    items: Vec<Spot>,
    middle: [f32; 2],
    from: [f32; 2],
    /// The held hand has left the place where this ring opened.
    gone: bool,
    at: Option<[f32; 2]>,
    /// What the held pen rests on, and since when.
    rest: Option<(Hit, Instant)>,
    pressed: Option<Press>,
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
            ring: false,
            under: None,
            ways: Vec::new(),
            items: Vec::new(),
            middle: [0.0; 2],
            from: [0.0; 2],
            gone: false,
            at: None,
            rest: None,
            pressed: None,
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

    pub fn call(&mut self, shell: &Shell, screen: &str, at: [f32; 2], size: [f32; 2], under: Option<Under>, held: bool) {
        // It takes the place of the programs.
        self.leave(shell);
        {
            let mut panels = shell.panels.borrow_mut();
            if panels.open == "ring" && panels.screen == screen {
                panels.close();
            }
        }
        self.begin(shell, if under.is_some() { Way::Program } else { Way::Shell }, under);
        self.place(at, size);
        self.open = true;
        self.held = held;
        self.from = at;
        self.grow.jump(0.0);
    }

    fn place(&mut self, at: [f32; 2], size: [f32; 2]) {
        let room = |at: f32, long: f32| at.min(long - REACH - 8.0).max(REACH + 8.0);
        self.middle = [room(at[0], size[0]), room(at[1], size[1])];
    }

    fn begin(&mut self, shell: &Shell, way: Way, under: Option<Under>) {
        self.held = false;
        self.gone = false;
        self.at = None;
        self.pressed = None;
        self.under = under;
        self.ways = vec![way];
        self.fill(shell);
        self.turn.jump(1.0);
    }

    fn fill(&mut self, shell: &Shell) {
        let of = |class: Option<&str>| menus::of(&shell.config.menu, class).into_iter().map(Spot::Item).collect();
        self.items = match self.ways.last() {
            Some(Way::Program) => of(self.under.as_ref().map(|u| u.class.as_str())),
            Some(Way::Programs(ring)) => programs::ring(shell, *ring),
            Some(Way::Shell) | None => of(None),
        };
        self.rest = None;
        self.lit = vec![Spring::new(0.0, 520.0, 34.0).precision(0.01); self.items.len()];
    }

    /// The ring in sight is another one now. A held hand has to leave its place to choose there.
    fn turned(&mut self, shell: &Shell) {
        self.fill(shell);
        self.turn.jump(0.0);
        self.gone = false;
        if let Some(at) = self.at {
            self.from = at;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.held = false;
        self.pressed = None;
        self.rest = None;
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

    /// The button that called it was let go.
    pub fn let_go(&mut self, shell: &Shell, screen: &str) {
        if !std::mem::take(&mut self.held) || !self.open {
            return;
        }
        self.rest = None;
        if let Some(Hit::Item(index)) = self.at.filter(|_| self.gone).and_then(|p| self.hit(p, true)) {
            self.choose(shell, screen, index);
        }
    }

    /// What is under a point. While the button is held the direction is enough.
    fn hit(&self, p: [f32; 2], direction: bool) -> Option<Hit> {
        let (x, y) = (p[0] - self.middle[0], p[1] - self.middle[1]);
        let far = x.hypot(y);
        if far < MIDDLE / 2.0 + 4.0 {
            return Some(Hit::Middle);
        }
        if self.items.is_empty() || !direction && far > REACH {
            return None;
        }
        // From the top, with the clock.
        let part = x.atan2(-y).rem_euclid(TAU) / TAU;
        Some(Hit::Item((part * self.items.len() as f32).round() as usize % self.items.len()))
    }

    /// Where this item leads, if it is not the end of the way.
    fn leads(&self, shell: &Shell, index: usize) -> Option<Way> {
        match self.items.get(index)? {
            Spot::Way { to, .. } => Some(Way::Programs(*to)),
            // The programs of a tablet are around the hand already.
            Spot::Item(Item { act: Act::Shell(name), .. }) if name == "launcher" && shell.tablet() => Some(Way::Programs(Ring::First(0))),
            _ => None,
        }
    }

    /// Where the middle leads from the first ring; from the others it goes back.
    fn back(&self) -> Option<Way> {
        (self.ways == [Way::Program]).then_some(Way::Shell)
    }

    fn go(&mut self, shell: &Shell, way: Way) {
        self.ways.push(way);
        self.turned(shell);
    }

    /// The middle was chosen; returns whether another ring is there.
    fn center(&mut self, shell: &Shell) -> bool {
        if let Some(way) = self.back() {
            self.go(shell, way);
        } else if self.ways.len() > 1 {
            self.ways.pop();
            self.turned(shell);
        } else {
            return false;
        }
        true
    }

    fn choose(&mut self, shell: &Shell, screen: &str, index: usize) {
        if let Some(way) = self.leads(shell, index) {
            self.go(shell, way);
            return;
        }
        match self.items.get(index) {
            Some(Spot::Item(item)) => {
                let act = item.act.clone();
                self.leave(shell);
                menus::act(shell, screen, &act, self.under.as_ref().map(|u| u.address.as_str()));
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
            Some(Spot::Way { .. }) | None => {}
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
                self.at = Some(p);
                self.gone |= (p[0] - self.from[0]).hypot(p[1] - self.from[1]) > SLIP;
            }
            Input::Leave => {
                self.at = None;
                self.pressed = None;
            }
            Input::Press(LEFT) => self.pressed = self.at.map(|p| Press { hit: self.hit(p, false), at: p, since: Instant::now() }),
            Input::Release(LEFT) => {
                // Only what began here ends here.
                let (Some(pressed), Some(p)) = (self.pressed.take(), self.at) else { return };
                if self.hit(p, false) != pressed.hit {
                    return;
                }
                match pressed.hit {
                    Some(Hit::Item(index)) => self.choose(shell, screen, index),
                    Some(Hit::Middle) if self.center(shell) => {}
                    _ => self.leave(shell),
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
        [self.holding().map(|h| h.1), self.rest.map(|(_, since)| since + REST)].into_iter().flatten().min()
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
            self.begin(shell, Way::Programs(Ring::First(0)), None);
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
        // The held pen goes from ring to ring.
        let on = self.current().filter(|hit| {
            self.held
                && match hit {
                    Hit::Item(index) => self.leads(shell, *index).is_some(),
                    Hit::Middle => self.back().is_some() || self.ways.len() > 1,
                }
        });
        match (on, self.rest) {
            (Some(hit), Some((rests, since))) if hit == rests => {
                if since + REST <= now {
                    match hit {
                        Hit::Item(index) => self.choose(shell, screen, index),
                        Hit::Middle => {
                            self.center(shell);
                        }
                    }
                }
            }
            _ => self.rest = on.map(|hit| (hit, now)),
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
        if self.held && !self.gone { None } else { self.hit(p, self.held) }
    }

    pub fn draw(&self, shell: &Shell, paint: &mut Paint) {
        let grow = self.grow.value;
        if grow <= 0.01 {
            return;
        }
        let theme = &shell.theme;
        let fade = grow.clamp(0.0, 1.0);
        let [x, y] = self.middle;
        let round = |x: f32, y: f32, size: f32| [x - size / 2.0, y - size / 2.0, size, size];
        let ground = 2.0 * REACH * (0.6 + 0.4 * grow);
        paint.outline(round(x, y, ground), alpha(theme.surface, 0.94 * fade), alpha(theme.text_dim, fade), 2.0, ground / 2.0);
        let turn = self.turn.value;
        let shown = fade * turn.clamp(0.0, 1.0);
        for (index, spot) in self.items.iter().enumerate() {
            let way = index as f32 / self.items.len() as f32 * TAU;
            let far = FAR * (0.55 + 0.45 * grow.min(turn));
            let lit = self.lit.get(index).map_or(0.0, |l| l.value.clamp(0.0, 1.0));
            let size = ITEM + 6.0 * lit;
            let rect = round((x + far * way.sin()).round(), (y - far * way.cos()).round(), size);
            let (cx, cy) = (rect[0] + size / 2.0, rect[1] + size / 2.0);
            // The programs are their pictures, and what does something is a button.
            if !matches!(spot, Spot::App(..)) {
                paint.outline(rect, alpha(theme.low, shown), alpha(if lit > 0.5 { theme.text } else { theme.edge() }, shown), 1.0, size / 2.0);
            }
            if lit > 0.01 {
                charge_with(paint, theme, alpha(theme.pick_color(), lit * shown), shell.look.drift, rect, size / 2.0);
            }
            let ink = alpha(theme.text, shown);
            let font = Font::mono(14.0);
            let (icon, title) = match spot {
                Spot::Item(item) => (item.icon.as_str(), item.title.as_str()),
                Spot::Way { icon, title, .. } => (*icon, *title),
                Spot::Search => ("search", "Search"),
                Spot::App(found, runs) => {
                    let picture = [(cx - PICTURE / 2.0).round(), (cy - 38.0).round(), PICTURE, PICTURE];
                    Launcher::emblem(shell, paint, picture, found, ink);
                    let title = paint.elided(&found.title, font, size - 8.0);
                    paint.centered(&title, font, [rect[0], cy + 10.0, size, 18.0], ink);
                    if *runs {
                        paint.rect([(cx - 8.0).round(), (cy + 32.0).round(), 16.0, 4.0], alpha(theme.accent, shown), 2.0);
                    }
                    continue;
                }
            };
            paint.centered(icon, Font::icons(28.0), [rect[0], cy - 30.0, size, 28.0], ink);
            let title = paint.elided(title, font, size - 14.0);
            paint.centered(&title, font, [rect[0], cy + 4.0, size, 18.0], ink);
        }
        let lit = self.current() == Some(Hit::Middle);
        let rect = round(x, y, MIDDLE);
        paint.outline(rect, alpha(if lit { theme.hover() } else { theme.surface }, fade), alpha(theme.text_dim, fade), 2.0, MIDDLE / 2.0);
        // The program goes to the shell, the next rings go back, and the first one closes the menu.
        let picture = self
            .under
            .as_ref()
            .filter(|_| self.ways == [Way::Program])
            .and_then(|under| shell.icons.borrow_mut().get_or_any(&under.class.to_lowercase(), 40));
        match picture {
            Some(picture) => paint.image(picture, round(x, y, 40.0), 0.0, fade),
            None => {
                let icon = if self.ways.len() > 1 { "arrow_back" } else { "close" };
                paint.centered(icon, Font::icons(28.0), rect, alpha(theme.text, fade));
            }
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

    #[test]
    fn the_middle_goes_back() {
        let mut radial = open(4);
        radial.under = Some(Under { address: String::new(), class: String::new() });
        radial.ways = vec![Way::Program];
        assert_eq!(radial.back(), Some(Way::Shell));
        radial.ways.push(Way::Shell);
        assert_eq!(radial.back(), None);
        radial.ways = vec![Way::Programs(Ring::First(0))];
        assert_eq!(radial.back(), None);
    }
}
