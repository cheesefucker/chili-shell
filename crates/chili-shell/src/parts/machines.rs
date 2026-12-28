//! The other devices: a list to pair them and to say what they may do here, and a widget that
//! shows one of the computers.

use std::time::{Duration, Instant};

use chili_gfx::Pass;
use chili_ipc::{
    Request,
    link::{Act, Health, LinkAsk, Links, Machine, Quality, Right, Rights, Screen, Side, Sound, Stream},
};

use super::{self as parts, Part, rule, words, words_right, words_width};
use crate::{
    shell::Shell,
    system::host,
    ui::{
        button::Button,
        input::{Input, LEFT, Pointer, inside},
        marks::charge_with,
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{Color, LETTERS, RADIUS, Theme, alpha, mix},
        toggle::{self, Toggle},
    },
};

/// A second click has to come in this time.
const SURE: Duration = Duration::from_secs(4);
/// How often a computer that is seen is asked how it is.
const LOOK: Duration = Duration::from_secs(3);
const FIND: Duration = Duration::from_secs(10);
/// A phone in the list is asked for its battery as often.
const CHARGE: Duration = Duration::from_secs(30);

const CARD: f32 = 158.0;
const HEAD: f32 = 58.0;
const RIGHT: f32 = 36.0;
/// The line that says where a computer stands.
const PLACE: f32 = 88.0;

pub const SIZE: [f32; 2] = [375.0, 496.0];
/// The tiles of the widget, and what is between them.
const TILE: f32 = 60.0;
const GAP: f32 = 8.0;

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
    View(String),
    Hide,
    /// How its screen is seen.
    Stream(Option<u32>, Option<Quality>, Option<Sound>, Option<Screen>),
    /// Its notifications come here, or do not.
    Hear(String, bool),
    /// Its sound is heard here.
    Listen(String),
    /// The sound of this one is heard there.
    Cast(String),
    /// Opens these choices, or closes them.
    Choices(Middle),
    /// Another of the computers.
    Next,
}

/// What is in the middle of the widget.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Middle {
    /// How the computer is, and what plays there.
    #[default]
    Health,
    /// How its screen is seen.
    Stream,
    /// The edge that leads to it.
    Edge,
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
        Hit::View(id) => {
            // The window opens under a panel.
            shell.panels.borrow_mut().close();
            ask(shell, LinkAsk::View { id: Some(id) });
        }
        Hit::Hear(id, on) => {
            let closed = shell.links.machines.iter().any(|m| m.id == id && !m.rights.notices);
            if on && closed {
                ask(shell, LinkAsk::Allow { id: id.clone(), right: Right::Notices, on });
            }
            ask(shell, LinkAsk::Mute { id, on: !on });
        }
        Hit::Hide => ask(shell, LinkAsk::Hide),
        Hit::Stream(frames, quality, sound, screen) => ask(shell, LinkAsk::Stream { frames, quality, sound, screen }),
        Hit::Listen(id) => ask(shell, LinkAsk::Listen { id: Some(id) }),
        Hit::Cast(id) => ask(shell, LinkAsk::Cast { id: Some(id) }),
        Hit::Next | Hit::Choices(_) => {}
    }
}

fn about(right: Right) -> &'static str {
    match right {
        Right::Clipboard => "Share the clipboard",
        Right::Notes => "Share the notes, not the secret ones",
        Right::Plans => "Share the calendar",
        Right::Links => "Its links open here",
        Right::Files => "It can offer files",
        Right::Look => "It sees how this one is",
        Right::Control => "It locks this one, puts it to sleep",
        Right::Hands => "Its mouse, keys and pen work here",
        Right::Screen => "It sees this screen and hears it",
        Right::Notices => "Share the notifications",
    }
}

fn about_phone(right: Right) -> &'static str {
    match right {
        Right::Control => "It locks this one, plays and pauses",
        Right::Notices => "It shows the notifications",
        Right::Hands => "It is a touchpad and a keyboard here",
        _ => about(right),
    }
}

/// How tall a device in the list is.
fn tall(machine: &Machine) -> f32 {
    let rights = Rights::of(machine.phone).len() as f32 * RIGHT;
    match (machine.paired, machine.phone) {
        (false, _) => HEAD,
        (true, true) => HEAD + rights + 12.0,
        (true, false) => HEAD + rights + PLACE,
    }
}

fn state(machine: &Machine) -> String {
    match (machine.paired, machine.online, machine.near) {
        (true, true, _) => {
            let ping = machine.ping.map(|ping| format!(", {ping} ms")).unwrap_or_default();
            let battery = machine.health.as_ref().filter(|_| machine.phone).and_then(|h| h.told.battery);
            format!("Connected{ping}{}", battery.map(|b| format!(", battery {b}%")).unwrap_or_default())
        }
        (true, false, true) if machine.phone => "The app does not answer".into(),
        (true, false, true) if !machine.trouble.is_empty() => machine.trouble.clone(),
        (true, false, true) => "Its shell does not answer".into(),
        (false, _, true) => "In the network".into(),
        _ => "Turned off".into(),
    }
}

/// The end of a long story of what went wrong, without its number.
fn reason(trouble: &str) -> &str {
    let last = trouble.rsplit(": ").next().unwrap_or(trouble);
    last.split(" (os error").next().unwrap_or(last)
}

/// What the line between the two computers is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wire {
    /// It is turned off, or has no network.
    Off,
    /// The network sees it, but its shell does not answer.
    Silent,
    /// They speak to each other.
    Joined,
    /// The mouse can go over.
    Open,
    /// The hands of this one are there, or on the way.
    Away { pen: bool, there: bool },
    /// The hands of that one are here.
    Guest { pen: bool },
}

impl Wire {
    fn of(links: &Links, machine: &Machine) -> Self {
        let away = links.away.as_ref().filter(|a| a.id == machine.id);
        match (machine.online, machine.near) {
            (false, false) => Self::Off,
            (false, true) => Self::Silent,
            _ if away.is_some() => Self::Away { pen: away.is_some_and(|a| a.tablet), there: away.is_some_and(|a| a.there) },
            _ if links.guest.as_ref() == Some(&machine.id) => Self::Guest { pen: links.drawn.is_some() },
            _ if machine.open && machine.side.is_some() => Self::Open,
            _ => Self::Joined,
        }
    }

    fn text(self) -> &'static str {
        match self {
            Self::Off => "Turned off",
            Self::Silent => "No answer",
            Self::Joined => "Connected",
            Self::Open => "Ready to go over",
            Self::Away { there: false, .. } => "On the way",
            Self::Away { pen: true, .. } => "The pen is there",
            Self::Away { .. } => "The mouse is there",
            Self::Guest { pen: true } => "Its pen is here",
            Self::Guest { .. } => "Its mouse is here",
        }
    }
}

/// How tall the list is with all that is in it.
pub fn height(links: &Links) -> f32 {
    let machines: f32 = links.machines.iter().map(tall).sum();
    let card = if links.pairing.is_some() { CARD } else { 0.0 };
    16.0 + card + if links.machines.is_empty() { 60.0 } else { machines }
}

#[derive(Default)]
pub struct Machines {
    hand: Hand,
    found: Option<Instant>,
    charge: Option<Instant>,
    toggles: Vec<Toggle>,
}

impl Part for Machines {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        if shell.links.enabled && self.found.is_none_or(|at| at.elapsed() >= FIND) {
            self.found = Some(Instant::now());
            ask(shell, LinkAsk::Find);
        }
        let phones = || shell.links.machines.iter().filter(|m| m.phone && m.online);
        if phones().next().is_some() && self.charge.is_none_or(|at| at.elapsed() >= CHARGE) {
            self.charge = Some(Instant::now());
            for phone in phones() {
                ask(shell, LinkAsk::Look { id: phone.id.clone() });
            }
        }
        let goals = shell.links.machines.iter().filter(|m| m.paired).flat_map(|m| Rights::of(m.phone).iter().map(|r| m.rights.has(*r)));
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
                _ => "No other devices",
            };
            words(paint, text, LETTERS, 18.0, y + (60.0 - line) / 2.0, if links.trouble.is_empty() { theme.dull() } else { theme.error });
        }
        let mut toggles = self.toggles.iter();
        for machine in &links.machines {
            let here = if machine.online || !machine.paired && machine.near { theme.text } else { theme.dull() };
            paint.centered(if machine.phone { "smartphone" } else { "computer" }, Font::icons(22.0), [14.0, y, 30.0, HEAD], here);
            words(paint, &machine.name, LETTERS, 56.0, y + HEAD / 2.0 - line, here);
            words(paint, &state(machine), LETTERS, 56.0, y + HEAD / 2.0, if machine.online { theme.accent } else { theme.dull() });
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
            let next = y + tall(machine);
            y += HEAD;
            if !machine.paired {
                continue;
            }
            for right in Rights::of(machine.phone).iter().copied() {
                let on = machine.rights.has(right);
                let hit = Hit::Allow(machine.id.clone(), right, !on);
                let rect = [50.0, y, w - 58.0, RIGHT];
                let over = self.hand.over().as_ref() == Some(&hit);
                let text = if machine.phone { about_phone(right) } else { about(right) };
                words(paint, text, LETTERS, 56.0, y + (RIGHT - line) / 2.0, if on || over { theme.text } else { theme.dull() });
                let at = [w - 14.0 - toggle::SIZE[0], y + (RIGHT - toggle::SIZE[1]) / 2.0];
                if let Some(toggle) = toggles.next() {
                    toggle.draw(paint, theme, at, on, self.hand.pressed.as_ref() == Some(&hit), 1.0);
                }
                hits.push((hit, rect));
                y += RIGHT;
            }
            if machine.phone {
                y = next;
                continue;
            }
            words(paint, "The mouse goes there over this edge", LETTERS, 56.0, y + 8.0, theme.dull());
            let sides = [(None, "NONE"), (Some(Side::Left), "LEFT"), (Some(Side::Right), "RIGHT"), (Some(Side::Above), "TOP"), (Some(Side::Below), "BOTTOM")];
            let each = ((w - 70.0 + 8.0) / sides.len() as f32 - 8.0).min(110.0);
            for (i, (side, title)) in sides.into_iter().enumerate() {
                let rect = [56.0 + i as f32 * (each + 8.0), y + 36.0, each, 32.0];
                let button = Button { active: machine.side == side, enabled: machine.online, ..Button::words(title) };
                self.hand.button(shell, paint, &mut hits, Hit::Place(machine.id.clone(), side), button, rect);
            }
            y = next;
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
    middle: Middle,
    /// The name of this computer.
    own: Option<String>,
    /// Where the sparks on the wire are, in seconds.
    time: f32,
    /// What the pointer has lit, and how much.
    lights: Vec<(Hit, f32)>,
    /// The dials run to their numbers.
    dials: Vec<Spring>,
}

impl Neighbour {
    fn machine<'a>(&self, shell: &'a Shell) -> Option<&'a Machine> {
        let mut paired = shell.links.machines.iter().filter(|m| m.paired && !m.phone);
        let picked = self.picked.as_ref().and_then(|id| paired.clone().find(|m| &m.id == id));
        picked.or_else(|| paired.clone().find(|m| m.online)).or_else(|| paired.next())
    }
}

impl Part for Neighbour {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        self.own.get_or_insert_with(host::name);
        if let Some(machine) = self.machine(shell).filter(|m| m.online)
            && (self.asked.is_none_or(|at| at.elapsed() >= LOOK) || machine.health.is_none() && self.asked.is_none_or(|at| at.elapsed() > LOOK / 3))
        {
            self.asked = Some(Instant::now());
            ask(shell, LinkAsk::Look { id: machine.id.clone() });
        }
        let runs = shell.theme.motion() > 0.0 && self.machine(shell).is_some_and(|m| m.online);
        if runs {
            self.time = (self.time + dt) % 600.0;
        }
        let parts: Vec<f32> = self.machine(shell).filter(|m| m.online).and_then(|m| m.health.as_ref()).map(dials).unwrap_or_default().iter().map(|d| f32::from(d.percent) / 100.0).collect();
        self.dials.resize_with(parts.len(), || Spring::new(0.0, 90.0, 17.0));
        let mut turning = false;
        for (dial, part) in self.dials.iter_mut().zip(parts) {
            dial.set(part);
            turning |= dial.step(dt);
        }
        let lights = self.light(dt);
        runs || turning || lights
    }

    fn deadline(&self) -> Option<Instant> {
        [self.hand.deadline(), self.asked.map(|at| at + LOOK)].into_iter().flatten().min()
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        match self.hand.feed(input) {
            Some(Hit::Next) => {
                let ids: Vec<&String> = shell.links.machines.iter().filter(|m| m.paired && !m.phone).map(|m| &m.id).collect();
                let now = self.machine(shell).and_then(|m| ids.iter().position(|id| **id == m.id)).unwrap_or(0);
                self.picked = ids.get((now + 1) % ids.len().max(1)).map(|id| (*id).clone());
                self.asked = None;
            }
            Some(Hit::Choices(middle)) => self.middle = if self.middle == middle { Middle::Health } else { middle },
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
        let wire = Wire::of(&shell.links, machine);
        let some = shell.links.machines.iter().filter(|m| m.paired && !m.phone).count() > 1;
        self.scheme(shell, paint, machine, wire, some, w);
        if some {
            let x = if machine.side == Some(Side::Left) { 18.0 } else { w / 2.0 };
            hits.push((Hit::Next, [x, 8.0, w / 2.0 - 18.0, 80.0]));
        }
        rule(paint, theme, 14.0, 92.0, w - 28.0, false);

        if self.middle != Middle::Health && machine.online {
            if self.middle == Middle::Edge {
                self.edge(shell, paint, machine, &mut hits, w);
            } else {
                self.stream(shell, paint, &mut hits, w);
            }
            self.keys(shell, paint, machine, &mut hits, w, h);
            self.hand.hits = hits;
            return;
        }
        let Some(health) = machine.health.as_ref().filter(|_| machine.online) else {
            let (title, detail) = match wire {
                Wire::Off => ("It is turned off", "or has no network"),
                Wire::Silent => ("Its shell does not answer", reason(&machine.trouble)),
                _ if self.asked.is_none_or(|at| at.elapsed() < LOOK / 3) => ("", ""),
                _ => ("It does not show how it is", "Allow it there in the settings"),
            };
            let top = if machine.online { 160.0 } else { 230.0 };
            if !machine.online {
                paint.centered(if wire == Wire::Off { "power_off" } else { "signal_wifi_off" }, Font::icons(56.0), [0.0, top - 76.0, w, 60.0], theme.dull());
            }
            paint.centered(&title.to_uppercase(), Font::mono(LETTERS), [0.0, top, w, 24.0], theme.text);
            let detail = paint.elided(&detail.to_uppercase(), Font::mono(LETTERS), width);
            paint.centered(&detail, Font::mono(LETTERS), [0.0, top + 24.0, w, 24.0], theme.dull());
            if machine.online {
                self.keys(shell, paint, machine, &mut hits, w, h);
            }
            self.hand.hits = hits;
            return;
        };
        let told = &health.told;
        for (i, dial) in dials(health).iter().enumerate() {
            let each = width / dials(health).len() as f32;
            let part = self.dials.get(i).map_or(0.0, |d| d.value);
            dial.draw(paint, theme, [18.0 + i as f32 * each, 104.0, each, 100.0], part);
        }

        // What plays there.
        let strip = [18.0, 212.0, width, 56.0];
        parts::screen(paint, theme, strip);
        if told.title.is_empty() {
            paint.centered("music_note", Font::icons(20.0), [strip[0] + 10.0, strip[1], 28.0, strip[3]], theme.dull());
            words(paint, "Nothing plays", LETTERS, strip[0] + 46.0, strip[1] + 18.0, theme.dull());
            let up = format!("Up {}", host::span(health.uptime as f64));
            words_right(paint, &up, LETTERS, strip[0] + width - 14.0, strip[1] + 18.0, width - 200.0, theme.text);
        } else {
            for i in 0..5 {
                let high = if told.playing { 0.3 + 0.7 * (self.time * (3.1 + i as f32 * 0.83) + i as f32 * 1.7).sin().abs() } else { 0.18 };
                let tall = (24.0 * high).round();
                let tone = if told.playing { mix(theme.text, theme.accent, high) } else { theme.dull() };
                paint.rect([strip[0] + 14.0 + i as f32 * 5.0, strip[1] + 40.0 - tall, 3.0, tall], tone, 1.0);
            }
            let keys = [(Act::Previous, "skip_previous"), (Act::Play, if told.playing { "pause" } else { "play" }), (Act::Next, "skip_next")];
            let mut x = strip[0] + width - 10.0 - 118.0;
            for (act, icon) in keys {
                let side = if act == Act::Play { 38.0 } else { 34.0 };
                let rect = [x, strip[1] + (strip[3] - side) / 2.0, side, side];
                self.round(paint, theme, &mut hits, Hit::Act(machine.id.clone(), act), icon, rect);
                x += side + 6.0;
            }
            let room = width - 46.0 - 138.0;
            for (text, y, ink) in [(&told.title, 8.0, theme.text), (&told.artist, 28.0, theme.dull())] {
                let text = paint.elided(text, Font::mono(LETTERS), room);
                paint.label(&text, Font::mono(LETTERS), strip[0] + 46.0, strip[1] + y, ink);
            }
        }
        self.keys(shell, paint, machine, &mut hits, w, h);
        self.hand.hits = hits;
    }
}

impl Neighbour {
    /// This computer and the other one as they stand, and what goes between them.
    fn scheme(&self, shell: &Shell, paint: &mut Paint, machine: &Machine, wire: Wire, some: bool, w: f32) {
        const BOX: f32 = 46.0;
        let theme = &shell.theme;
        let left = machine.side == Some(Side::Left);
        let held = matches!(wire, Wire::Away { .. } | Wire::Guest { .. });
        let line = match wire {
            Wire::Off | Wire::Silent => theme.dull(),
            Wire::Joined => mix(theme.surface, theme.text, 0.6),
            Wire::Open => theme.text,
            _ => theme.accent,
        };
        // The computer that is worked on burns.
        let there = matches!(wire, Wire::Away { there: true, .. });
        let locked = machine.online && machine.health.as_ref().is_some_and(|h| h.locked);
        let laptop = machine.health.as_ref().is_some_and(|h| h.told.battery.is_some());
        let theirs = if locked { "lock" } else if laptop { "laptop_windows" } else { "computer" };
        let own = if shell.system.battery.is_some() { "laptop_windows" } else { "computer" };
        let name = self.own.as_deref().unwrap_or_default();
        let ends = [(own, name, true, !there), (theirs, machine.name.as_str(), machine.online, there || !held)];
        for (i, (icon, name, alive, worked)) in ends.into_iter().enumerate() {
            let at_left = (i == 0) != left;
            let x = if at_left { 18.0 } else { w - 18.0 - BOX };
            let burns = held && worked;
            let ink = if burns { theme.accent } else if alive { theme.text } else { theme.dull() };
            if burns {
                paint.shadow([x, 10.0, BOX, BOX], alpha(theme.accent, 0.35 * theme.glow().min(1.5)), 9.0, 12.0);
            }
            paint.outline([x, 10.0, BOX, BOX], mix(theme.surface, [0.0, 0.0, 0.0, 1.0], 0.45), if burns { theme.accent } else { theme.edge() }, 1.0, 9.0);
            paint.centered(icon, Font::icons(26.0), [x, 10.0, BOX, BOX], ink);
            let more = some && i == 1;
            let room = w / 2.0 - 26.0 - if more { 22.0 } else { 0.0 };
            let name = paint.elided(&name.to_uppercase(), Font::mono(LETTERS), room);
            let ink = if i == 1 && alive { theme.text } else { theme.dull() };
            let long = words_width(paint, &name, LETTERS);
            let start = if at_left { 18.0 } else { w - 18.0 - long - if more { 22.0 } else { 0.0 } };
            words(paint, &name, LETTERS, start, 64.0, ink);
            if more {
                paint.centered("chevron_right", Font::icons(20.0), [start + long + 2.0, 62.0, 22.0, 24.0], theme.dull());
            }
        }

        let (from, to, y) = (18.0 + BOX + 10.0, w - 18.0 - BOX - 10.0, 33.0);
        let long = to - from;
        if machine.online {
            if held {
                paint.shadow([from, y - 1.0, long, 2.0], alpha(theme.accent, 0.5 * theme.glow().min(1.5)), 1.0, 7.0);
            }
            paint.rect([from, y - 1.0, long, 2.0], alpha(line, line[3] * if held { 0.7 } else { 0.4 }), 0.0);
            // Sparks run to the computer that is worked on, and one goes there and back while nobody goes.
            let goes = matches!(wire, Wire::Away { .. }) != left;
            let count = if held { 4 } else { 1 };
            for n in 0..count {
                let part = if held {
                    let part = (self.time * 0.55 + n as f32 / count as f32).fract();
                    if goes { part } else { 1.0 - part }
                } else {
                    0.5 - 0.5 * (self.time * 1.3).cos()
                };
                let edge = (part.min(1.0 - part) * 8.0).min(1.0);
                for k in 0..5 {
                    let tail = if held { k as f32 * 4.0 * if goes { -1.0 } else { 1.0 } } else { 0.0 };
                    let x = from + part * (long - 6.0) + tail;
                    if x >= from && x + 6.0 <= to && (held || k == 0) {
                        paint.rect([x, y - 1.5, 6.0, 3.0], alpha(line, edge * (1.0 - k as f32 * 0.2)), 1.5);
                    }
                }
            }
        } else {
            // It is broken in the middle.
            let mut x = 0.0;
            while x + 5.0 <= long {
                if (x + 2.5 - long / 2.0).abs() > 16.0 {
                    paint.rect([from + x, y - 1.0, 5.0, 2.0], alpha(line, line[3] * 0.7), 0.0);
                }
                x += 11.0;
            }
            paint.centered("close", Font::icons(18.0), [from, y - 12.0, long, 24.0], if wire == Wire::Silent { theme.error } else { line });
        }
        for x in [from - 2.0, to - 3.0] {
            paint.rect([x, y - 2.5, 5.0, 5.0], line, 0.0);
        }
        if let Some(ping) = machine.ping {
            paint.centered(&format!("{ping} MS"), Font::mono(LETTERS), [from, 6.0, long, 20.0], theme.dull());
        }
        // The state in a plate of its own, with a lamp.
        let text = wire.text().to_uppercase();
        let font = Font::mono(LETTERS - 3.0);
        let wide = paint.measure(&text, font)[0] + 34.0;
        let plate = [from + (long - wide) / 2.0, 43.0, wide, 22.0];
        let ink = if held { theme.surface } else if machine.online { theme.text } else { theme.dull() };
        if held {
            paint.shadow(plate, alpha(theme.accent, 0.4 * theme.glow().min(1.5)), 11.0, 10.0);
            paint.rect(plate, theme.accent, 11.0);
        } else {
            paint.outline(plate, mix(theme.surface, [0.0, 0.0, 0.0, 1.0], 0.45), theme.edge(), 1.0, 11.0);
        }
        let lamp = [plate[0] + 10.0, plate[1] + 8.0, 6.0, 6.0];
        let light = if held { theme.surface } else if machine.online { theme.accent } else if wire == Wire::Silent { theme.error } else { theme.dull() };
        if machine.online && !held {
            paint.shadow(lamp, alpha(theme.accent, 0.8 * theme.glow().min(1.5)), 3.0, 6.0);
        }
        paint.rect(lamp, light, 3.0);
        paint.centered(&text, font, [plate[0] + 14.0, plate[1], wide - 14.0, 22.0], ink);
    }

    /// How the screens of other computers are seen here.
    fn stream(&self, shell: &Shell, paint: &mut Paint, hits: &mut Vec<(Hit, [f32; 4])>, w: f32) {
        const TITLE: f32 = 100.0;
        let now = shell.links.stream;
        let frames = Stream::FRAMES.map(|n| (Hit::Stream(Some(n), None, None, None), n.to_string(), now.frames == n));
        let quality = [(Quality::Low, "LOW"), (Quality::Medium, "MEDIUM"), (Quality::High, "HIGH")];
        let quality = quality.map(|(q, text)| (Hit::Stream(None, Some(q), None, None), text.to_owned(), now.quality == q));
        let sound = [(Sound::Here, "HERE"), (Sound::There, "THERE"), (Sound::Both, "BOTH")];
        let sound = sound.map(|(s, text)| (Hit::Stream(None, None, Some(s), None), text.to_owned(), now.sound == s));
        let screen = [(Screen::Same, "SAME"), (Screen::Second, "SECOND"), (Screen::Only, "ONLY")];
        let screen = screen.map(|(s, text)| (Hit::Stream(None, None, None, Some(s)), text.to_owned(), now.screen == s));
        let theme = &shell.theme;
        for (row, (icon, title, choices)) in [("speed", "Frames", frames), ("image", "Quality", quality), ("volume_up", "Sound", sound), ("tv", "Screen", screen)].into_iter().enumerate() {
            let y = 106.0 + row as f32 * 41.0;
            paint.centered(icon, Font::icons(18.0), [18.0, y, 20.0, 34.0], theme.dull());
            words(paint, title, LETTERS, 44.0, y + 7.0, theme.dull());
            // One groove, and what is chosen lies in it.
            let groove = [18.0 + TITLE, y, w - 36.0 - TITLE, 34.0];
            paint.outline(groove, mix(theme.surface, [0.0, 0.0, 0.0, 1.0], 0.45), theme.edge(), 1.0, RADIUS);
            let each = (groove[2] - 6.0) / 3.0;
            for (i, (hit, text, active)) in choices.into_iter().enumerate() {
                let rect = [groove[0] + 3.0 + i as f32 * each, y + 3.0, each, 28.0];
                let lit = self.lit(&hit);
                if active {
                    paint.rect(rect, theme.text, RADIUS - 3.0);
                } else if lit > 0.01 {
                    paint.rect(rect, alpha(theme.text, 0.14 * lit), RADIUS - 3.0);
                }
                paint.centered(&text, Font::mono(LETTERS - 2.0), rect, if active { theme.surface } else { mix(theme.dull(), theme.text, lit) });
                hits.push((hit, rect));
            }
        }
    }

    /// This screen, and the other computer at the edge the mouse goes over.
    fn edge(&self, shell: &Shell, paint: &mut Paint, machine: &Machine, hits: &mut Vec<(Hit, [f32; 4])>, w: f32) {
        const OWN: [f32; 2] = [96.0, 60.0];
        const THEIRS: [f32; 2] = [84.0, 44.0];
        let theme = &shell.theme;
        let middle = [w / 2.0, 186.0];
        let own = [middle[0] - OWN[0] / 2.0, middle[1] - OWN[1] / 2.0, OWN[0], OWN[1]];
        paint.outline(own, mix(theme.surface, [0.0, 0.0, 0.0, 1.0], 0.45), theme.text, 1.0, RADIUS);
        paint.centered("mouse", Font::icons(24.0), own, theme.text);
        for side in [Side::Left, Side::Right, Side::Above, Side::Below] {
            // From the middle to the edge, and on to the other screen.
            let to: [f32; 2] = match side {
                Side::Left => [-1.0, 0.0],
                Side::Right => [1.0, 0.0],
                Side::Above => [0.0, -1.0],
                Side::Below => [0.0, 1.0],
            };
            let away = |i: usize| middle[i] + to[i] * (OWN[i] / 2.0 + 10.0 + THEIRS[i] / 2.0) - THEIRS[i] / 2.0;
            let rect = [away(0), away(1), THEIRS[0], THEIRS[1]];
            let chosen = machine.side == Some(side);
            let hit = Hit::Place(machine.id.clone(), Some(side));
            let lit = self.lit(&hit);
            if chosen {
                plane(paint, theme, shell.look.drift, rect, lit, Some(theme.pick_color()));
                paint.centered("computer", Font::icons(24.0), rect, theme.text);
            } else {
                paint.outline(rect, alpha(theme.text, 0.12 * lit), mix(theme.edge(), theme.accent, lit), 1.0, RADIUS);
                paint.centered("add", Font::icons(20.0), rect, mix(theme.dull(), theme.accent, lit));
            }
            // The edge itself burns.
            let long = if to[0] == 0.0 { [OWN[0] - 24.0, 4.0] } else { [4.0, OWN[1] - 24.0] };
            let bar = [middle[0] + to[0] * (OWN[0] / 2.0) - long[0] / 2.0, middle[1] + to[1] * (OWN[1] / 2.0) - long[1] / 2.0, long[0], long[1]];
            let light = if chosen { 1.0 } else { lit * 0.7 };
            if light > 0.01 {
                paint.shadow(bar, alpha(theme.accent, 0.8 * light * theme.glow().min(1.5)), 2.0, 8.0);
                paint.rect(bar, alpha(theme.accent, light), 2.0);
            }
            hits.push((hit, rect));
        }
        paint.label("The mouse", Font::mono(LETTERS - 3.0), 18.0, 106.0, theme.dull());
        paint.label("goes over", Font::mono(LETTERS - 3.0), 18.0, 124.0, theme.dull());
        let none = [w - 18.0 - THEIRS[0], 234.0, THEIRS[0], 32.0];
        let hit = Hit::Place(machine.id.clone(), None);
        let on = machine.side.is_none();
        let ink = plane(paint, theme, shell.look.drift, none, self.lit(&hit), on.then(|| theme.pick_color()));
        paint.centered("NOWHERE", Font::mono(LETTERS - 2.0), none, ink);
        hits.push((hit, none));
    }

    /// The tiles at the bottom: what goes there and back, and what is done with it.
    fn keys(&self, shell: &Shell, paint: &mut Paint, machine: &Machine, hits: &mut Vec<(Hit, [f32; 4])>, w: f32, h: f32) {
        let id = || machine.id.clone();
        let each = (w - 36.0 - 3.0 * GAP) / 4.0;
        let place = |column: usize, row: usize, wide: usize| {
            let y = h - 18.0 - (3 - row) as f32 * TILE - (2 - row) as f32 * GAP;
            [18.0 + column as f32 * (each + GAP), y, wide as f32 * (each + GAP) - GAP, TILE]
        };
        let links = &shell.links;

        let seen = links.view.as_ref().is_some_and(|v| v.id == machine.id);
        let (hit, look, detail) = match links.watcher.as_ref().is_some_and(|w| w.id == machine.id) {
            // It is this screen that is seen there.
            true => (Hit::Hide, ("visibility", "HIDE"), "IT IS SEEN"),
            false if seen => (Hit::View(id()), ("close", "CLOSE"), "IT IS HERE"),
            false => (Hit::View(id()), ("tv", "SCREEN"), "SEE IT"),
        };
        let on = seen || hit == Hit::Hide;
        self.broad(shell, paint, hits, hit, look, detail, on, Some(Middle::Stream), place(0, 0, 2));
        let hears = links.hears.as_ref().is_some_and(|e| e.id == machine.id);
        let look = if hears { ("stop_circle", "STOP") } else { ("headphones", "LISTEN") };
        self.tile(shell, paint, hits, Hit::Listen(id()), look, hears, place(2, 0, 1));
        let casts = links.casts.as_ref().is_some_and(|e| e.id == machine.id);
        let look = if casts { ("stop_circle", "STOP") } else { ("speaker", "CAST") };
        self.tile(shell, paint, hits, Hit::Cast(id()), look, casts, place(3, 0, 1));

        let away = links.away.as_ref().filter(|a| a.id == machine.id);
        let gone = |tablet: bool| away.is_some_and(|a| a.tablet == tablet);
        let look = if gone(false) { ("undo", "BACK") } else { ("mouse", "MOUSE") };
        let detail = match machine.side {
            None => "NO EDGE",
            Some(Side::Left) => "LEFT EDGE",
            Some(Side::Right) => "RIGHT EDGE",
            Some(Side::Above) => "TOP EDGE",
            Some(Side::Below) => "LOWER EDGE",
        };
        self.broad(shell, paint, hits, Hit::Steer(id(), false), look, detail, gone(false), Some(Middle::Edge), place(0, 1, 2));
        if chili_services::hand::pens().is_empty() {
            self.broad(shell, paint, hits, Hit::Pick(id()), ("send", "FILE"), "SEND IT", false, None, place(2, 1, 2));
        } else {
            let look = if gone(true) { ("undo", "BACK") } else { ("stylus", "PEN") };
            self.tile(shell, paint, hits, Hit::Steer(id(), true), look, gone(true), place(2, 1, 1));
            self.tile(shell, paint, hits, Hit::Pick(id()), ("send", "FILE"), false, place(3, 1, 1));
        }

        let comes = machine.rights.notices && !machine.muted;
        let (look, detail) = if comes { (("notifications", "ALERTS"), "THEY COME HERE") } else { (("notifications_off", "MUTED"), "THEY STAY THERE") };
        self.broad(shell, paint, hits, Hit::Hear(id(), !comes), look, detail, comes, None, place(0, 2, 2));
        self.tile(shell, paint, hits, Hit::Act(id(), Act::Lock), ("lock", "LOCK"), false, place(2, 2, 1));
        let sleep = Hit::Act(id(), Act::Sleep);
        let word = if self.hand.is_sure(&sleep) { "SURE?" } else { "SLEEP" };
        self.tile(shell, paint, hits, sleep, ("bedtime", word), false, place(3, 2, 1));
    }

    /// A wide tile: an icon beside two lines. A part of it may open its choices.
    #[allow(clippy::too_many_arguments)]
    fn broad(&self, shell: &Shell, paint: &mut Paint, hits: &mut Vec<(Hit, [f32; 4])>, hit: Hit, (icon, text): (&str, &str), detail: &str, on: bool, choices: Option<Middle>, rect: [f32; 4]) {
        let theme = &shell.theme;
        let [x, y, w, h] = rect;
        let own = self.lit(&hit);
        let more = choices.map_or(0.0, |middle| self.lit(&Hit::Choices(middle)));
        let ink = plane(paint, theme, shell.look.drift, rect, own.max(more * 0.6), on.then(|| theme.pick_color()));
        let down = if self.hand.pressed.as_ref() == Some(&hit) { 1.5 } else { 0.0 };
        paint.centered(icon, Font::icons(28.0), [x + 8.0, y + down, 34.0, h], if on { theme.text } else { mix(theme.text, theme.accent, own) });
        paint.label(text, Font::mono(LETTERS), x + 48.0, y + 12.0 + down, theme.text);
        let room = w - 48.0 - if choices.is_some() { 42.0 } else { 8.0 };
        let small = paint.elided(detail, Font::mono(12.0), room);
        paint.label(&small, Font::mono(12.0), x + 48.0, y + 34.0 + down, ink);
        if let Some(middle) = choices {
            let part = [x + w - 38.0, y, 38.0, h];
            paint.rect([part[0], y + 12.0, 1.0, h - 24.0], theme.edge(), 0.0);
            let tune = if self.middle == middle { theme.accent } else { mix(theme.dull(), theme.text, more) };
            paint.centered(if middle == Middle::Edge { "drag_pan" } else { "tune" }, Font::icons(20.0), part, tune);
            hits.push((Hit::Choices(middle), part));
        }
        hits.push((hit, rect));
    }

    /// How much the pointer has lit it.
    fn lit(&self, hit: &Hit) -> f32 {
        self.lights.iter().find(|(h, _)| h == hit).map_or(0.0, |(_, lit)| *lit)
    }

    /// Lights what the pointer is over, and lets the others go out.
    fn light(&mut self, dt: f32) -> bool {
        let over = self.hand.over();
        if let Some(hit) = over.as_ref().filter(|hit| !self.lights.iter().any(|(h, _)| h == *hit)) {
            self.lights.push((hit.clone(), 0.0));
        }
        let mut moving = false;
        for (hit, lit) in &mut self.lights {
            let goal = if over.as_ref() == Some(hit) { 1.0 } else { 0.0 };
            moving |= *lit != goal;
            *lit = if goal > *lit { (*lit + dt * 9.0).min(goal) } else { (*lit - dt * 5.0).max(goal) };
        }
        self.lights.retain(|(hit, lit)| *lit > 0.0 || over.as_ref() == Some(hit));
        moving
    }

    /// An icon over a word.
    #[allow(clippy::too_many_arguments)]
    fn tile(&self, shell: &Shell, paint: &mut Paint, hits: &mut Vec<(Hit, [f32; 4])>, hit: Hit, (icon, text): (&str, &str), on: bool, rect: [f32; 4]) {
        let theme = &shell.theme;
        let lit = self.lit(&hit);
        let tone = if self.hand.is_sure(&hit) { Some(theme.error) } else { on.then(|| theme.pick_color()) };
        let sure = self.hand.is_sure(&hit);
        let ink = plane(paint, theme, shell.look.drift, rect, lit, tone);
        // Red is too light for light letters.
        let ink = if sure { theme.surface } else { ink };
        // It gives way under the finger.
        let down = if self.hand.pressed.as_ref() == Some(&hit) { 1.5 } else { 0.0 };
        let [x, y, w, _] = rect;
        paint.centered(icon, Font::icons(24.0), [x, y + 9.0 + down, w, 24.0], if sure { theme.surface } else if tone.is_some() { theme.text } else { mix(theme.text, theme.accent, lit) });
        paint.centered(text, Font::mono(LETTERS - 2.0), [x, y + 36.0 + down, w, 16.0], ink);
        hits.push((hit, rect));
    }

    /// A round key of the player.
    fn round(&self, paint: &mut Paint, theme: &Theme, hits: &mut Vec<(Hit, [f32; 4])>, hit: Hit, icon: &str, rect: [f32; 4]) {
        let lit = self.lit(&hit);
        let main = matches!(hit, Hit::Act(_, Act::Play));
        let half = rect[3] / 2.0;
        if main {
            paint.shadow(rect, alpha(theme.accent, (0.2 + 0.3 * lit) * theme.glow().min(1.5)), half, 9.0);
            paint.rect(rect, mix(theme.text, theme.accent, lit), half);
        } else if lit > 0.01 {
            paint.rect(rect, alpha(theme.text, 0.16 * lit), half);
        }
        paint.centered(icon, Font::icons(if main { 24.0 } else { 22.0 }), rect, if main { theme.surface } else { mix(theme.dull(), theme.text, lit) });
        hits.push((hit, rect));
    }
}

/// The ground of a tile: dark glass that takes light, or a charge of this colour. Returns the ink for its small words.
fn plane(paint: &mut Paint, theme: &Theme, drift: f32, rect: [f32; 4], lit: f32, tone: Option<Color>) -> Color {
    if let Some(tone) = tone {
        paint.shadow(rect, alpha(tone, 0.35 * theme.glow().min(1.5)), RADIUS, 10.0);
        charge_with(paint, theme, mix(tone, theme.text, 0.18 * lit), drift, rect, RADIUS);
        return theme.text;
    }
    if lit > 0.01 {
        paint.shadow(rect, alpha(theme.accent, 0.22 * lit * theme.glow().min(1.5)), RADIUS, 10.0);
    }
    let ground = mix(theme.surface, theme.low, 0.55 + 0.45 * lit);
    paint.outline(rect, ground, mix(theme.edge(), theme.accent, lit), 1.0, RADIUS);
    // The light falls on it from above.
    paint.rect([rect[0] + RADIUS, rect[1] + 1.0, rect[2] - 2.0 * RADIUS, 1.0], alpha(theme.text, 0.16 + 0.2 * lit), 0.0);
    mix(theme.dull(), theme.text, lit)
}

/// One number of the other computer, as an arc of dots.
struct Dial {
    title: String,
    percent: u8,
    /// Something is wrong with so much, or so little.
    bad: bool,
    charging: bool,
}

fn dials(health: &Health) -> Vec<Dial> {
    let load = |title: String, percent: u8| Dial { title, percent, bad: percent > 90, charging: false };
    let heat = health.temperature.map_or_else(|| "CPU".to_owned(), |t| format!("CPU {t}°"));
    let mut all = vec![load(heat, health.cpu), load("MEMORY".into(), health.memory)];
    all.extend(health.gpu.map(|gpu| load("GPU".into(), gpu)));
    let charging = health.told.charging;
    all.extend(health.told.battery.map(|percent| Dial { title: "BATTERY".into(), percent, bad: percent < 15 && !charging, charging }));
    all
}

impl Dial {
    const DOTS: usize = 27;

    /// How many dots burn.
    fn burns(part: f32) -> usize {
        ((part.clamp(0.0, 1.0) * Self::DOTS as f32).round() as usize).max(usize::from(part > 0.004))
    }

    fn draw(&self, paint: &mut Paint, theme: &Theme, [x, y, w, _]: [f32; 4], part: f32) {
        const FAR: f32 = 33.0;
        const DOT: f32 = 4.0;
        let middle = [x + w / 2.0, y + FAR + DOT];
        let tone = if self.bad { theme.error } else { theme.text };
        let burns = Self::burns(part);
        for i in 0..Self::DOTS {
            // Three quarters of a turn, open at the bottom.
            let turn = (135.0 + 270.0 * i as f32 / (Self::DOTS - 1) as f32).to_radians();
            let at = [middle[0] + FAR * turn.cos() - DOT / 2.0, middle[1] + FAR * turn.sin() - DOT / 2.0, DOT, DOT];
            let last = i + 1 == burns;
            if last {
                paint.shadow(at, alpha(if self.bad { theme.error } else { theme.accent }, 0.8 * theme.glow().min(1.5)), DOT / 2.0, 6.0);
            }
            let ink = match i < burns {
                true if last && !self.bad => theme.accent,
                true => mix(theme.dull(), tone, 0.45 + 0.55 * i as f32 / burns as f32),
                false => theme.edge(),
            };
            paint.rect(at, ink, DOT / 2.0);
        }
        paint.centered(&format!("{}%", self.percent), Font::mono(19.0), [x, middle[1] - 14.0, w, 26.0], tone);
        if self.charging {
            paint.centered("bolt", Font::icons(15.0), [x, middle[1] + 13.0, w, 15.0], theme.accent);
        }
        paint.centered(&self.title, Font::mono(LETTERS - 2.0), [x, y + 74.0, w, 18.0], theme.dull());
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
    fn a_dial_is_dark_only_at_nothing() {
        assert_eq!(Dial::burns(0.0), 0);
        assert_eq!(Dial::burns(0.01), 1);
        assert_eq!(Dial::burns(0.5), 14);
        assert_eq!(Dial::burns(1.0), Dial::DOTS);
    }

    #[test]
    fn a_battery_is_bad_when_little_is_left_and_nothing_comes() {
        let health = |battery, charging| Health { told: chili_ipc::link::Told { battery: Some(battery), charging, ..Default::default() }, ..Health::default() };
        let bad = |health: Health| dials(&health).last().is_some_and(|d| d.bad);
        assert!(bad(health(9, false)));
        assert!(!bad(health(9, true)) && !bad(health(90, false)));
    }

    #[test]
    fn a_reason_is_short() {
        assert_eq!(reason("chili-shell does not answer there: Connection refused (os error 111)"), "Connection refused");
        assert_eq!(reason("it is turned off"), "it is turned off");
    }

    #[test]
    fn the_wire_tells_where_the_hands_are() {
        use chili_ipc::link::Away;
        let mut machine = Machine { id: "a".into(), paired: true, ..Machine::default() };
        let mut links = Links::default();
        assert_eq!(Wire::of(&links, &machine), Wire::Off);
        machine.near = true;
        assert_eq!(Wire::of(&links, &machine), Wire::Silent);
        machine.online = true;
        machine.open = true;
        assert_eq!(Wire::of(&links, &machine), Wire::Joined);
        machine.side = Some(Side::Left);
        assert_eq!(Wire::of(&links, &machine), Wire::Open);
        links.guest = Some("a".into());
        assert_eq!(Wire::of(&links, &machine), Wire::Guest { pen: false });
        links.away = Some(Away { id: "a".into(), there: true, ..Away::default() });
        assert_eq!(Wire::of(&links, &machine), Wire::Away { pen: false, there: true });
        links.away = Some(Away { id: "b".into(), ..Away::default() });
        links.guest = None;
        assert_eq!(Wire::of(&links, &machine), Wire::Open);
    }

    #[test]
    fn the_list_grows_with_the_computers() {
        let machine = |paired| Machine { paired, ..Machine::default() };
        let of = |machines| height(&Links { machines, ..Links::default() });
        assert!(of(vec![machine(true)]) > of(vec![machine(false)]));
        assert!(of(vec![machine(false), machine(false)]) > of(vec![machine(false)]));
    }
}
