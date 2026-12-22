//! The menu around the pen or the fingers: what the program under them is asked for most, and
//! the shell itself in the middle. A button of the pen that is held chooses when it is let go; let
//! go at once, or called by the fingers, the menu stays and takes a tap.

use std::f32::consts::TAU;

use crate::{
    shell::Shell,
    system::menus::{self, Item},
    ui::{
        input::{Input, LEFT},
        marks::charge_with,
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::alpha,
    },
};

/// From the middle to the items, and the size of an item.
const FAR: f32 = 126.0;
const ITEM: f32 = 86.0;
const MIDDLE: f32 = 72.0;
/// The ground reaches this far.
const REACH: f32 = FAR + ITEM / 2.0 + 12.0;
/// A hand that went less than this with the button held has not chosen.
const SLIP: f32 = 26.0;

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

pub struct Radial {
    open: bool,
    /// The button that called it is still held.
    held: bool,
    under: Option<Under>,
    /// The menu of the shell is shown instead of the one of the program.
    turned: bool,
    items: Vec<Item>,
    middle: [f32; 2],
    from: [f32; 2],
    at: Option<[f32; 2]>,
    pressed: Option<Option<Hit>>,
    grow: Spring,
    lit: Vec<Spring>,
}

impl Radial {
    pub fn new() -> Self {
        Self {
            open: false,
            held: false,
            under: None,
            turned: false,
            items: Vec::new(),
            middle: [0.0; 2],
            from: [0.0; 2],
            at: None,
            pressed: None,
            grow: Spring::new(0.0, 620.0, 40.0).precision(0.004),
            lit: Vec::new(),
        }
    }

    pub fn open(&self) -> bool {
        self.open
    }

    pub fn seen(&self) -> bool {
        self.open || self.grow.value > 0.01
    }

    pub fn call(&mut self, shell: &Shell, at: [f32; 2], size: [f32; 2], under: Option<Under>, held: bool) {
        let room = |at: f32, long: f32| at.min(long - REACH - 8.0).max(REACH + 8.0);
        self.open = true;
        self.held = held;
        self.turned = false;
        self.middle = [room(at[0], size[0]), room(at[1], size[1])];
        self.from = at;
        self.at = None;
        self.pressed = None;
        self.under = under;
        self.grow.jump(0.0);
        self.fill(shell);
    }

    fn fill(&mut self, shell: &Shell) {
        let class = self.under.as_ref().filter(|_| !self.turned).map(|u| u.class.as_str());
        self.items = menus::of(&shell.config.menu, class);
        self.lit = vec![Spring::new(0.0, 520.0, 34.0).precision(0.01); self.items.len()];
    }

    pub fn close(&mut self) {
        self.open = false;
        self.held = false;
        self.pressed = None;
    }

    /// The button that called it was let go.
    pub fn let_go(&mut self, shell: &Shell, screen: &str) {
        if !std::mem::take(&mut self.held) || !self.open {
            return;
        }
        if let Some(Hit::Item(index)) = self.at.filter(|p| self.gone(*p)).and_then(|p| self.hit(p, true)) {
            self.choose(shell, screen, index);
        }
    }

    fn gone(&self, p: [f32; 2]) -> bool {
        (p[0] - self.from[0]).hypot(p[1] - self.from[1]) > SLIP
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

    fn choose(&mut self, shell: &Shell, screen: &str, index: usize) {
        let Some(item) = self.items.get(index).cloned() else { return };
        self.close();
        menus::act(shell, screen, &item.act, self.under.as_ref().map(|u| u.address.as_str()));
    }

    /// While it is open everything is for it.
    pub fn input(&mut self, shell: &Shell, screen: &str, input: Input) {
        match input {
            Input::Move(p) => self.at = Some(p),
            Input::Leave => {
                self.at = None;
                self.pressed = None;
            }
            Input::Press(LEFT) => self.pressed = self.at.map(|p| self.hit(p, false)),
            Input::Release(LEFT) => {
                // Only what began here ends here.
                let (Some(pressed), Some(p)) = (self.pressed.take(), self.at) else { return };
                if self.hit(p, false) != pressed {
                    return;
                }
                match pressed {
                    Some(Hit::Item(index)) => self.choose(shell, screen, index),
                    Some(Hit::Middle) if self.under.is_some() => {
                        self.turned = !self.turned;
                        self.fill(shell);
                    }
                    _ => self.close(),
                }
            }
            _ => {}
        }
    }

    pub fn update(&mut self, dt: f32) -> bool {
        self.grow.set(if self.open { 1.0 } else { 0.0 });
        let current = self.current();
        let mut busy = self.grow.step(dt);
        for (index, lit) in self.lit.iter_mut().enumerate() {
            lit.set(if current == Some(Hit::Item(index)) { 1.0 } else { 0.0 });
            busy |= lit.step(dt);
        }
        busy
    }

    fn current(&self) -> Option<Hit> {
        let p = self.at.filter(|_| self.open)?;
        if self.held && !self.gone(p) { None } else { self.hit(p, self.held) }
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
        for (index, item) in self.items.iter().enumerate() {
            let turn = index as f32 / self.items.len() as f32 * TAU;
            let far = FAR * (0.55 + 0.45 * grow);
            let lit = self.lit.get(index).map_or(0.0, |l| l.value.clamp(0.0, 1.0));
            let size = ITEM + 6.0 * lit;
            let rect = round((x + far * turn.sin()).round(), (y - far * turn.cos()).round(), size);
            paint.outline(rect, alpha(theme.low, fade), alpha(if lit > 0.5 { theme.text } else { theme.edge() }, fade), 1.0, size / 2.0);
            if lit > 0.01 {
                charge_with(paint, theme, alpha(theme.pick_color(), lit * fade), shell.look.drift, rect, size / 2.0);
            }
            let ink = alpha(theme.text, fade);
            paint.centered(&item.icon, Font::icons(28.0), [rect[0], rect[1] + size / 2.0 - 30.0, size, 28.0], ink);
            let title = paint.elided(&item.title, Font::mono(14.0), size - 14.0);
            paint.centered(&title, Font::mono(14.0), [rect[0], rect[1] + size / 2.0 + 4.0, size, 18.0], ink);
        }
        let lit = self.current() == Some(Hit::Middle);
        let rect = round(x, y, MIDDLE);
        paint.outline(rect, alpha(if lit { theme.hover() } else { theme.surface }, fade), alpha(theme.text_dim, fade), 2.0, MIDDLE / 2.0);
        // The program goes to the shell and back, and the shell alone closes the menu.
        let picture = self
            .under
            .as_ref()
            .filter(|_| !self.turned)
            .and_then(|under| shell.icons.borrow_mut().get_or_any(&under.class.to_lowercase(), 40));
        match picture {
            Some(picture) => paint.image(picture, round(x, y, 40.0), 0.0, fade),
            None => {
                let icon = if self.turned { "arrow_back" } else { "close" };
                paint.centered(icon, Font::icons(28.0), rect, alpha(theme.text, fade));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::menus::Act;

    fn open(count: usize) -> Radial {
        let mut radial = Radial::new();
        radial.middle = [500.0, 500.0];
        radial.from = [500.0, 500.0];
        radial.items = vec![Item { icon: String::new(), title: String::new(), act: Act::Run(String::new()) }; count];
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
}
