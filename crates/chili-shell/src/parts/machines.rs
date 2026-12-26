//! The other computers: a list to pair them and to say what they may do here, and a widget that
//! shows one of them.

use std::time::{Duration, Instant};

use chili_gfx::Pass;
use chili_ipc::{
    Request,
    link::{Act, LinkAsk, Links, Machine, Right, Rights, Side},
};

use super::{Part, host::pair, meter, rule, words, words_right, words_width};
use crate::{
    shell::Shell,
    system::host,
    ui::{
        button::Button,
        input::{Input, LEFT, Pointer, inside},
        paint::Paint,
        text::Font,
        theme::LETTERS,
        toggle::{self, Toggle},
    },
};

/// A second click has to come in this time.
const SURE: Duration = Duration::from_secs(4);
/// How often a computer that is seen is asked how it is.
const LOOK: Duration = Duration::from_secs(3);
const FIND: Duration = Duration::from_secs(10);

const CARD: f32 = 158.0;
const HEAD: f32 = 58.0;
const RIGHT: f32 = 36.0;
/// The line that says where a computer stands.
const PLACE: f32 = 88.0;

pub const SIZE: [f32; 2] = [375.0, 306.0];

#[derive(Debug, Clone, PartialEq)]
enum Hit {
    Agree(bool),
    Pair(String),
    Forget(String),
    Allow(String, Right, bool),
    Pick(String),
    Act(String, Act),
    Place(String, Option<Side>),
    /// The hands go there or come back; the pen, or the mouse and the keys.
    Steer(String, bool),
    /// Another of the computers.
    Next,
}

/// What both of them have: buttons, some of which want a second click.
#[derive(Default)]
struct Hand {
    pointer: Pointer,
    hits: Vec<(Hit, [f32; 4])>,
    pressed: Option<Hit>,
    sure: Option<(Hit, Instant)>,
}

impl Hand {
    fn over(&self) -> Option<Hit> {
        self.pointer.at.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(h, _)| h.clone())
    }

    /// What was clicked, once it is sure.
    fn feed(&mut self, input: Input) -> Option<Hit> {
        self.pointer.feed(input);
        let over = self.over();
        match input {
            Input::Press(LEFT) => self.pressed = over,
            Input::Release(LEFT) => {
                let hit = self.pressed.take().filter(|p| Some(p) == over.as_ref())?;
                let risky = matches!(hit, Hit::Forget(_) | Hit::Act(_, Act::Sleep));
                if risky && !self.is_sure(&hit) {
                    self.sure = Some((hit, Instant::now()));
                    return None;
                }
                self.sure = None;
                return Some(hit);
            }
            _ => {}
        }
        None
    }

    fn is_sure(&self, hit: &Hit) -> bool {
        self.sure.as_ref().is_some_and(|(h, at)| h == hit && at.elapsed() < SURE)
    }

    fn deadline(&self) -> Option<Instant> {
        self.sure.as_ref().map(|(_, at)| *at + SURE).filter(|at| *at > Instant::now())
    }

    fn button(&self, shell: &Shell, paint: &mut Paint, hits: &mut Vec<(Hit, [f32; 4])>, hit: Hit, button: Button, rect: [f32; 4]) {
        let sure = self.is_sure(&hit);
        Button {
            hovered: self.over().as_ref() == Some(&hit),
            pressed: self.pressed.as_ref() == Some(&hit),
            active: sure || button.active,
            tone: if sure { Some(shell.theme.error) } else { button.tone },
            ..button
        }
        .draw(paint, &shell.theme, rect);
        hits.push((hit, rect));
    }
}

fn ask(shell: &Shell, link: LinkAsk) {
    shell.ask(Request::Link { link });
}

fn perform(shell: &Shell, hit: Hit) {
    match hit {
        Hit::Agree(yes) => ask(shell, LinkAsk::Agree { yes }),
        Hit::Pair(id) => ask(shell, LinkAsk::Pair { id }),
        Hit::Forget(id) => ask(shell, LinkAsk::Forget { id }),
        Hit::Allow(id, right, on) => ask(shell, LinkAsk::Allow { id, right, on }),
        Hit::Pick(id) => {
            // The dialog is a window, and it would open under the panel.
            shell.panels.borrow_mut().close();
            ask(shell, LinkAsk::Pick { id });
        }
        Hit::Act(id, act) => ask(shell, LinkAsk::Act { id, act }),
        Hit::Place(id, side) => ask(shell, LinkAsk::Place { id, side }),
        Hit::Steer(id, tablet) => {
            // The sheet of the pen takes the screen, and a panel would hold the keys.
            shell.panels.borrow_mut().close();
            ask(shell, LinkAsk::Steer { id: Some(id), tablet });
        }
        Hit::Next => {}
    }
}

fn about(right: Right) -> &'static str {
    match right {
        Right::Clipboard => "Share the clipboard",
        Right::Links => "Its links open here",
        Right::Files => "It can offer files",
        Right::Look => "It sees how this one is",
        Right::Control => "It locks this one, puts it to sleep",
        Right::Hands => "Its mouse, keys and pen work here",
    }
}

fn state(machine: &Machine) -> &str {
    match (machine.paired, machine.online, machine.near) {
        (true, true, _) => "Connected",
        (true, false, true) if !machine.trouble.is_empty() => &machine.trouble,
        (true, false, true) => "Its shell does not answer",
        (false, _, true) => "In the network",
        _ => "Turned off",
    }
}

/// How tall the list is with all that is in it.
pub fn height(links: &Links) -> f32 {
    let machines: f32 = links.machines.iter().map(|m| HEAD + if m.paired { Rights::ALL.len() as f32 * RIGHT + PLACE } else { 0.0 }).sum();
    let card = if links.pairing.is_some() { CARD } else { 0.0 };
    16.0 + card + if links.machines.is_empty() { 60.0 } else { machines }
}

#[derive(Default)]
pub struct Machines {
    hand: Hand,
    found: Option<Instant>,
    toggles: Vec<Toggle>,
}

impl Part for Machines {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        if shell.links.enabled && self.found.is_none_or(|at| at.elapsed() >= FIND) {
            self.found = Some(Instant::now());
            ask(shell, LinkAsk::Find);
        }
        let goals = shell.links.machines.iter().filter(|m| m.paired).flat_map(|m| Rights::ALL.map(|r| m.rights.has(r)));
        let mut moving = false;
        for (i, on) in goals.enumerate() {
            if self.toggles.len() <= i {
                self.toggles.push(Toggle::new());
            }
            moving |= self.toggles[i].step(on, dt);
        }
        moving
    }

    fn deadline(&self) -> Option<Instant> {
        [self.hand.deadline(), self.found.map(|at| at + FIND)].into_iter().flatten().min()
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        if let Some(hit) = self.hand.feed(input) {
            perform(shell, hit);
        }
        !matches!(input, Input::Scroll { .. })
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let links = &shell.links;
        let w = size[0];
        let line = paint.measure("A", Font::mono(LETTERS))[1];
        let mut hits = Vec::new();
        let mut y = 8.0;

        if let Some(pairing) = &links.pairing {
            let title = if pairing.theirs { format!("{} wants to pair", pairing.name) } else { format!("Pair with {}", pairing.name) };
            words(paint, &title, LETTERS, 18.0, y + 4.0, theme.text);
            let question = match (pairing.code.is_empty(), pairing.agreed) {
                (true, _) => "Calling it...",
                (_, true) => "Agree on the other one too",
                _ => "Is the same code on both screens?",
            };
            words(paint, question, LETTERS, 18.0, y + 28.0, theme.dull());
            if !pairing.code.is_empty() {
                words(paint, &pairing.code, 48.0, 18.0, y + 50.0, theme.accent);
                let mut x = 18.0;
                if !pairing.agreed {
                    let yes = Button { active: true, ..Button::words("SAME") };
                    let width = yes.width(paint) + 16.0;
                    self.hand.button(shell, paint, &mut hits, Hit::Agree(true), yes, [x, y + 112.0, width, 32.0]);
                    x += width + 8.0;
                    let no = Button::words("NO");
                    let width = no.width(paint) + 16.0;
                    self.hand.button(shell, paint, &mut hits, Hit::Agree(false), no, [x, y + 112.0, width, 32.0]);
                }
            }
            y += CARD;
            rule(paint, theme, 14.0, y - 6.0, w - 28.0, false);
        }

        if links.machines.is_empty() {
            let text = match (links.enabled, links.trouble.is_empty()) {
                (false, _) => "Turned off",
                (_, false) => links.trouble.as_str(),
                _ => "No other computers",
            };
            words(paint, text, LETTERS, 18.0, y + (60.0 - line) / 2.0, if links.trouble.is_empty() { theme.dull() } else { theme.error });
        }
        let mut toggles = self.toggles.iter();
        for machine in &links.machines {
            let here = if machine.online || !machine.paired && machine.near { theme.text } else { theme.dull() };
            paint.centered("computer", Font::icons(22.0), [14.0, y, 30.0, HEAD], here);
            words(paint, &machine.name, LETTERS, 56.0, y + HEAD / 2.0 - line, here);
            words(paint, state(machine), LETTERS, 56.0, y + HEAD / 2.0, if machine.online { theme.accent } else { theme.dull() });
            let mut right = w - 14.0;
            let mut put = |hand: &Hand, paint: &mut Paint, hit: Hit, text: &str| {
                let button = Button::words(text);
                let width = button.width(paint);
                right -= width;
                hand.button(shell, paint, &mut hits, hit, button, [right, y + (HEAD - 32.0) / 2.0, width, 32.0]);
                right -= 8.0;
            };
            if machine.paired {
                let forget = Hit::Forget(machine.id.clone());
                let text = if self.hand.is_sure(&forget) { "SURE?" } else { "FORGET" };
                put(&self.hand, paint, forget, text);
                if machine.online {
                    put(&self.hand, paint, Hit::Pick(machine.id.clone()), "SEND A FILE");
                }
            } else if machine.near && links.pairing.is_none() {
                put(&self.hand, paint, Hit::Pair(machine.id.clone()), "PAIR");
            }
            y += HEAD;
            if !machine.paired {
                continue;
            }
            for right in Rights::ALL {
                let on = machine.rights.has(right);
                let hit = Hit::Allow(machine.id.clone(), right, !on);
                let rect = [50.0, y, w - 58.0, RIGHT];
                let over = self.hand.over().as_ref() == Some(&hit);
                words(paint, about(right), LETTERS, 56.0, y + (RIGHT - line) / 2.0, if on || over { theme.text } else { theme.dull() });
                let at = [w - 14.0 - toggle::SIZE[0], y + (RIGHT - toggle::SIZE[1]) / 2.0];
                if let Some(toggle) = toggles.next() {
                    toggle.draw(paint, theme, at, on, self.hand.pressed.as_ref() == Some(&hit), 1.0);
                }
                hits.push((hit, rect));
                y += RIGHT;
            }
            words(paint, "The mouse goes there over this edge", LETTERS, 56.0, y + 8.0, theme.dull());
            let sides = [(None, "NONE"), (Some(Side::Left), "LEFT"), (Some(Side::Right), "RIGHT"), (Some(Side::Above), "TOP"), (Some(Side::Below), "BOTTOM")];
            let each = ((w - 70.0 + 8.0) / sides.len() as f32 - 8.0).min(110.0);
            for (i, (side, title)) in sides.into_iter().enumerate() {
                let rect = [56.0 + i as f32 * (each + 8.0), y + 36.0, each, 32.0];
                let button = Button { active: machine.side == side, enabled: machine.online, ..Button::words(title) };
                self.hand.button(shell, paint, &mut hits, Hit::Place(machine.id.clone(), side), button, rect);
            }
            y += PLACE;
        }
        self.hand.hits = hits;
    }
}

/// One of the other computers on the dashboard.
#[derive(Default)]
pub struct Neighbour {
    hand: Hand,
    /// The one that was chosen by hand.
    picked: Option<String>,
    asked: Option<Instant>,
}

impl Neighbour {
    fn machine<'a>(&self, shell: &'a Shell) -> Option<&'a Machine> {
        let mut paired = shell.links.machines.iter().filter(|m| m.paired);
        let picked = self.picked.as_ref().and_then(|id| paired.clone().find(|m| &m.id == id));
        picked.or_else(|| paired.clone().find(|m| m.online)).or_else(|| paired.next())
    }
}

impl Part for Neighbour {
    fn update(&mut self, shell: &Shell, _dt: f32) -> bool {
        if let Some(machine) = self.machine(shell).filter(|m| m.online)
            && (self.asked.is_none_or(|at| at.elapsed() >= LOOK) || machine.health.is_none() && self.asked.is_none_or(|at| at.elapsed() > LOOK / 3))
        {
            self.asked = Some(Instant::now());
            ask(shell, LinkAsk::Look { id: machine.id.clone() });
        }
        false
    }

    fn deadline(&self) -> Option<Instant> {
        [self.hand.deadline(), self.asked.map(|at| at + LOOK)].into_iter().flatten().min()
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        match self.hand.feed(input) {
            Some(Hit::Next) => {
                let ids: Vec<&String> = shell.links.machines.iter().filter(|m| m.paired).map(|m| &m.id).collect();
                let now = self.machine(shell).and_then(|m| ids.iter().position(|id| **id == m.id)).unwrap_or(0);
                self.picked = ids.get((now + 1) % ids.len().max(1)).map(|id| (*id).clone());
                self.asked = None;
            }
            Some(hit) => {
                if matches!(hit, Hit::Act(..)) {
                    // What it did is seen sooner.
                    self.asked = Instant::now().checked_sub(LOOK * 3 / 4);
                }
                perform(shell, hit);
            }
            None => {}
        }
        !matches!(input, Input::Scroll { .. })
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        let width = w - 36.0;
        let mut hits = Vec::new();
        let Some(machine) = self.machine(shell) else {
            paint.centered("computer", Font::icons(40.0), [0.0, h / 2.0 - 60.0, w, 44.0], theme.dull());
            paint.centered("NO OTHER COMPUTER", Font::mono(LETTERS), [0.0, h / 2.0 - 6.0, w, 24.0], theme.text);
            paint.centered("Pair one in the settings", Font::mono(LETTERS), [0.0, h / 2.0 + 18.0, w, 24.0], theme.dull());
            self.hand.hits = hits;
            return;
        };
        let ink = if machine.online { theme.text } else { theme.dull() };
        let some = shell.links.machines.iter().filter(|m| m.paired).count() > 1;
        words(paint, &machine.name, 23.0, 18.0, 10.0, ink);
        if some {
            let name = words_width(paint, &machine.name, 23.0);
            let rect = [22.0 + name, 9.0, 28.0, 28.0];
            paint.centered("chevron_right", Font::icons(20.0), rect, theme.dull());
            hits.push((Hit::Next, [18.0, 6.0, name + 32.0, 34.0]));
        }
        let health = machine.health.as_ref().filter(|_| machine.online);
        let status = match health {
            Some(h) if h.locked => "Locked".to_owned(),
            Some(h) => host::span(h.uptime as f64),
            None if machine.online => "Connected".to_owned(),
            None => "Not there".to_owned(),
        };
        words_right(paint, &status, LETTERS, w - 18.0, 16.0, w / 2.0, if machine.online { theme.accent } else { theme.dull() });

        let Some(health) = health else {
            let text = if machine.online { "It does not show itself" } else { state(machine) };
            paint.centered(&text.to_uppercase(), Font::mono(LETTERS), [0.0, 48.0, w, 130.0], theme.dull());
            if machine.online {
                self.keys(shell, paint, machine, &mut hits, w, h);
            }
            self.hand.hits = hits;
            return;
        };
        let warm = |percent: u8| if percent > 90 { theme.error } else { theme.text };
        let half = (width - 18.0) / 2.0;
        let heat = health.temperature.map_or_else(String::new, |t| format!(" {t}°"));
        for (i, (title, percent, more)) in [("CPU", health.cpu, heat.as_str()), ("Memory", health.memory, "")].into_iter().enumerate() {
            let x = 18.0 + i as f32 * (half + 18.0);
            pair(paint, shell, title, &format!("{percent}%{more}"), warm(percent), x, 44.0, half);
            meter(paint, theme, [x, 78.0, half, 12.0], shell.look.drift, f32::from(percent) / 100.0, warm(percent));
        }
        let told = &health.told;
        match (told.battery, health.gpu) {
            (Some(percent), _) => {
                let text = format!("{percent}%{}", if told.charging { " +" } else { "" });
                pair(paint, shell, "Battery", &text, if percent < 15 && !told.charging { theme.error } else { theme.text }, 18.0, 98.0, width);
            }
            (None, Some(gpu)) => pair(paint, shell, "Graphics", &format!("{gpu}%"), warm(gpu), 18.0, 98.0, width),
            (None, None) => pair(paint, shell, "Battery", "None", theme.dull(), 18.0, 98.0, width),
        }
        rule(paint, theme, 14.0, 132.0, w - 28.0, false);
        if told.title.is_empty() {
            words(paint, "Nothing plays", LETTERS, 18.0, 154.0, theme.dull());
        } else {
            let keys = [
                (Act::Previous, "skip_previous"),
                (Act::Play, if told.playing { "pause" } else { "play_arrow" }),
                (Act::Next, "skip_next"),
            ];
            for (i, (act, icon)) in keys.into_iter().enumerate() {
                let rect = [w - 18.0 - (3 - i) as f32 * 38.0 + 6.0, 146.0, 32.0, 32.0];
                self.hand.button(shell, paint, &mut hits, Hit::Act(machine.id.clone(), act), Button::icon(icon), rect);
            }
            let room = width - 126.0;
            paint.with_clip([18.0, 138.0, room, 50.0], |paint| {
                words(paint, &told.title, LETTERS, 18.0, 142.0, theme.text);
                words(paint, &told.artist, LETTERS, 18.0, 163.0, theme.dull());
            });
        }
        self.keys(shell, paint, machine, &mut hits, w, h);
        self.hand.hits = hits;
    }
}

impl Neighbour {
    /// The rows of buttons at the bottom.
    fn keys(&self, shell: &Shell, paint: &mut Paint, machine: &Machine, hits: &mut Vec<(Hit, [f32; 4])>, w: f32, h: f32) {
        let id = || machine.id.clone();
        let sleep = Hit::Act(id(), Act::Sleep);
        let sleepy = if self.hand.is_sure(&sleep) { "SURE?" } else { "SLEEP" };
        let keys = [(Hit::Act(id(), Act::Lock), "LOCK"), (sleep, sleepy), (Hit::Pick(id()), "SEND FILE")];
        let each = (w - 36.0 - 16.0) / 3.0;
        for (i, (hit, text)) in keys.into_iter().enumerate() {
            let rect = [18.0 + i as f32 * (each + 8.0), h - 96.0, each, 36.0];
            self.hand.button(shell, paint, hits, hit, Button::words(text), rect);
        }
        let away = shell.links.away.as_ref().filter(|a| a.id == machine.id);
        let mut keys = vec![(false, "MOUSE AND KEYS")];
        if !chili_services::hand::pens().is_empty() {
            keys.push((true, "PEN TABLET"));
        }
        let each = (w - 36.0 - 8.0 * (keys.len() - 1) as f32) / keys.len() as f32;
        for (i, (tablet, text)) in keys.into_iter().enumerate() {
            let rect = [18.0 + i as f32 * (each + 8.0), h - 52.0, each, 36.0];
            let button = Button { active: away.is_some_and(|a| a.tablet == tablet), ..Button::words(text) };
            self.hand.button(shell, paint, hits, Hit::Steer(id(), tablet), button, rect);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_risky_button_wants_two_clicks() {
        let sleep = Hit::Act("a".into(), Act::Sleep);
        let lock = Hit::Act("a".into(), Act::Lock);
        let mut hand = Hand { hits: vec![(sleep.clone(), [0.0, 0.0, 10.0, 10.0]), (lock.clone(), [20.0, 0.0, 10.0, 10.0])], ..Hand::default() };
        let mut click = |x: f32| {
            hand.feed(Input::Move([x, 5.0]));
            hand.feed(Input::Press(LEFT));
            hand.feed(Input::Release(LEFT))
        };
        assert_eq!(click(5.0), None);
        assert_eq!(click(5.0), Some(sleep));
        assert_eq!(click(5.0), None);
        // Another button in between, and it is to be asked again.
        assert_eq!(click(25.0), Some(lock));
        assert_eq!(click(5.0), None);
    }

    #[test]
    fn the_list_grows_with_the_computers() {
        let machine = |paired| Machine { paired, ..Machine::default() };
        let of = |machines| height(&Links { machines, ..Links::default() });
        assert!(of(vec![machine(true)]) > of(vec![machine(false)]));
        assert!(of(vec![machine(false), machine(false)]) > of(vec![machine(false)]));
    }
}
