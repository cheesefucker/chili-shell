//! Fingers that the compositor does not see, and the calls of the menu around the hand: from the
//! touchscreen to the surface that is there.

use std::time::{Duration, Instant};

use calloop::timer::{TimeoutAction, Timer};
use chili_services::{
    config::PenButton,
    hand::{Button, Phase, Told},
};
use smithay_client_toolkit::{
    reexports::{
        client::{QueueHandle, protocol::wl_surface::WlSurface},
        protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
    },
    seat::pointer::{PointerEvent, PointerEventKind},
};

use crate::{
    app::{App, Ignore},
    shell::Shell,
    system::hyprland::{Hypr, Monitor},
    ui::input::LEFT,
    views::radial::Under,
};

/// How often the compositor is told that somebody is here.
const STIR: Duration = Duration::from_secs(5);

/// Tells the compositor that the computer is in use while it does not see the fingers.
#[derive(Default)]
pub struct Presence {
    pointer: Option<ZwlrVirtualPointerV1>,
    told: Option<Instant>,
}

/// Fingers from the brim of the glass have numbers from here on.
const BRIM: i32 = 1 << 20;

/// A place on the glass as it was built, on a screen that was turned by so many quarters.
fn turned([x, y]: [f32; 2], quarters: i32) -> [f32; 2] {
    match quarters.rem_euclid(4) {
        1 => [1.0 - y, x],
        2 => [1.0 - x, 1.0 - y],
        3 => [y, 1.0 - x],
        _ => [x, y],
    }
}

/// Whether the zero of the glass is at the far end of the screen, which does not belong to it.
fn outside([x, y]: [f32; 2], quarters: i32) -> bool {
    match quarters.rem_euclid(4) {
        1 => y == 0.0,
        2 => x == 0.0 || y == 0.0,
        3 => x == 0.0,
        _ => false,
    }
}

/// The screen with the glass.
fn built_in(shell: &Shell) -> Option<&Monitor> {
    let named = &shell.config.rotation.output;
    let monitors = &shell.hypr.monitors;
    monitors
        .iter()
        .find(|m| if named.is_empty() { ["eDP", "LVDS", "DSI"].iter().any(|p| m.name.starts_with(p)) } else { &m.name == named })
        .or_else(|| monitors.first().filter(|_| monitors.len() == 1))
}

/// The window at a point of all the screens, the way they lie over each other.
fn under(hypr: &Hypr, monitor: &Monitor, at: [f32; 2]) -> Option<Under> {
    let special = monitor.special.as_ref().map(|name| format!("special:{name}"));
    let here = |c: &&crate::system::hyprland::Client| {
        let (x, y) = (at[0] as i32 - c.at[0], at[1] as i32 - c.at[1]);
        x >= 0 && y >= 0 && x < c.size[0] && y < c.size[1]
    };
    let top = |shown: &dyn Fn(&crate::system::hyprland::Client) -> bool| {
        hypr.clients.iter().filter(|c| shown(c)).filter(here).min_by_key(|c| (!c.fullscreen, !c.floating, c.focus))
    };
    special
        .and_then(|name| top(&|c| c.workspace_name == name))
        .or_else(|| top(&|c| c.workspace == monitor.workspace))
        .map(|c| Under { address: c.address.clone(), class: c.class.clone() })
}

/// Whether a finger that rests on a window of this class presses the right button.
fn wants(classes: &[String], class: &str) -> bool {
    classes.iter().any(|one| one.eq_ignore_ascii_case(class))
}

/// There is such a window.
pub fn holds(shell: &Shell) -> bool {
    // Fingers that the programs do not see press nothing there.
    !shell.config.pen.only && shell.hypr.clients.iter().any(|c| wants(&shell.config.tablet.hold, &c.class))
}

/// Hears the pens and the fingers and tells the shell, with the place of the pointer when a button
/// goes down. It is asked here and not in the shell, which would wait for the answer.
pub fn follow(shell: &Shell) {
    let post = shell.post();
    chili_services::hand::listen(move |told| {
        let pointer = matches!(told, Told::Button { down: true, .. } | Told::Over | Told::Near(true)).then(crate::system::hyprland::pointer).flatten();
        post(crate::shell::Message::Hand(told, pointer));
    });
}

impl App {
    pub fn hand(&mut self, qh: &QueueHandle<Self>, told: Told, pointer: Option<[f32; 2]>) {
        match told {
            Told::Near(near) => {
                self.pen_near = near;
                if near {
                    self.trailed(qh, pointer, false);
                    self.point();
                } else {
                    self.trail.leave();
                    self.draw(qh);
                }
            }
            Told::Over => self.trailed(qh, pointer, true),
            Told::Touch => {
                self.trail.stop();
                self.draw(qh);
                self.touched(Instant::now());
            }
            Told::Tap(since) => self.touched(since),
            Told::Button { button, down } => {
                let menu = match self.shell.config.pen.button {
                    PenButton::First => button == Button::First,
                    PenButton::Second => button == Button::Second,
                    PenButton::Eraser => button == Button::Eraser,
                    PenButton::None => false,
                };
                if !menu {
                    return;
                }
                if !down {
                    for screen in &mut self.screens {
                        screen.menu_let_go(&self.shell);
                    }
                    return;
                }
                let Some(at) = pointer else { return };
                let place = self.shell.hypr.monitors.iter().find_map(|m| {
                    let p = [at[0] - m.x as f32, at[1] - m.y as f32];
                    let size = self.screens.iter().find(|s| s.name == m.name)?.size();
                    (p[0] >= 0.0 && p[1] >= 0.0 && p[0] < size[0] && p[1] < size[1]).then(|| (m.name.clone(), p))
                });
                if let Some((name, p)) = place {
                    // The second press puts the menu away. The programs of a tablet give it their place.
                    if self.screens.iter().any(|s| s.name == name && s.calling() && !s.ringed()) {
                        for screen in &mut self.screens {
                            screen.close_menu();
                        }
                        self.draw(qh);
                    } else {
                        self.call_menu(qh, &name, p, true);
                    }
                }
            }
            Told::Rest { at, fingers } => {
                if let Some((name, p)) = self.glass(at) {
                    // One finger is for the programs, if there are any under it.
                    let bare = self.shell.tablet() && self.screens.iter().any(|s| s.name == name && s.bare(&self.shell, p));
                    let shown = self.surface_at(&name, p).is_some_and(|(wl, _)| self.board.owns(&wl));
                    if fingers > 1 || bare && !shown {
                        self.fingers_hold = true;
                        self.call_menu(qh, &name, p, false);
                    } else if !bare {
                        self.finger_rested(qh, name, p);
                    }
                }
            }
            Told::Drag(at) => {
                if self.fingers_hold
                    && let Some((name, p)) = self.glass(at)
                {
                    for screen in self.screens.iter_mut().filter(|s| s.name == name) {
                        screen.menu_drag(&self.shell, p);
                    }
                    self.draw(qh);
                }
            }
            Told::Lift => {
                self.finger_rests = false;
                if std::mem::take(&mut self.fingers_hold) {
                    for screen in &mut self.screens {
                        screen.menu_lift(&self.shell);
                    }
                    self.draw(qh);
                }
            }
            Told::Crowd(crowd) => {
                for screen in &mut self.screens {
                    screen.crowd(&self.shell, crowd);
                }
                self.draw(qh);
            }
            Told::Swipe { phase, from, to } => {
                let (Some((name, a)), Some((_, b))) = (self.glass(from), self.glass(to)) else { return };
                if phase == Phase::Down {
                    let sideways = (b[0] - a[0]).abs() > 1.3 * (b[1] - a[1]).abs();
                    self.swiping = (sideways && self.begin_swipe(&name)).then_some((name, b[0]));
                }
                let Some((name, start)) = &self.swiping else { return };
                if let Some(screen) = self.screens.iter_mut().find(|s| s.name == *name) {
                    screen.swipe(phase, b[0] - start);
                }
                if phase == Phase::Up {
                    self.swiping = None;
                }
                self.draw(qh);
            }
            Told::Finger { id, phase, at } | Told::Brim { id, phase, at } => {
                let lost = matches!(told, Told::Brim { .. });
                // The compositor numbers its fingers by itself.
                let id = if lost { id + BRIM } else { id };
                if lost && phase == Phase::Down && self.shell.links.drawn.is_some() {
                    return;
                }
                if lost && phase == Phase::Down && !built_in(&self.shell).is_some_and(|m| outside(at, m.transform)) {
                    return;
                }
                let Some((name, p)) = self.glass(at) else { return };
                match phase {
                    Phase::Down => {
                        self.present(qh);
                        let found = self.surface_at(&name, p);
                        log::debug!("a finger on {name} at {p:?}: {found:?}");
                        match found {
                            Some((surface, position)) => self.finger_down(qh, surface, id, position, 0, 0),
                            None => self.beside(),
                        }
                    }
                    Phase::Move => {
                        // It stays with the surface it began on.
                        let Some((_, surface, _)) = self.finger.as_ref().filter(|f| f.0 == id) else { return };
                        let top = if self.board.owns(surface) { self.board_top(&name) } else { 0.0 };
                        self.finger_moved(qh, id, (p[0] as f64, (p[1] - top) as f64), 0);
                    }
                    Phase::Up => self.finger_up(qh, id, 0, 0),
                }
            }
        }
    }

    /// A finger or the pen has touched something. The shell hears of its own a little later than the
    /// kernel tells, and a program takes the focus away from a field that was left.
    fn touched(&mut self, since: Instant) {
        const SETTLES: Duration = Duration::from_millis(120);
        if !self.shell.tablet() || self.locker.active {
            return;
        }
        let Some(handle) = self.loop_handle.clone() else { return };
        let timer = Timer::from_duration(SETTLES);
        let _ = handle.insert_source(timer, move |_, _, app: &mut App| {
            if app.felt.is_none_or(|at| at + SETTLES / 3 < since) {
                app.shell.services.hub.touch_program();
                app.board.restart();
            }
            TimeoutAction::Drop
        });
    }

    /// One finger rests on a program. Some give up their own menu as soon as the finger slips a
    /// little, so they get the right button. The program may take a finger that rests for a click up
    /// to half a second, so it comes only after that.
    fn finger_rested(&mut self, qh: &QueueHandle<Self>, screen: String, p: [f32; 2]) {
        const LATER: Duration = Duration::from_millis(80);
        if !holds(&self.shell) || !self.shell.panels.borrow().open.is_empty() || self.asker.on(&screen).is_some() || self.surface_at(&screen, p).is_some() {
            return;
        }
        let Some(monitor) = self.shell.hypr.monitor(&screen) else { return };
        let at = [p[0] + monitor.x as f32, p[1] + monitor.y as f32];
        if !under(&self.shell.hypr, monitor, at).is_some_and(|u| wants(&self.shell.config.tablet.hold, &u.class)) {
            return;
        }
        let Some(handle) = self.loop_handle.clone() else { return };
        self.finger_rests = true;
        let qh = qh.clone();
        let _ = handle.insert_source(Timer::from_duration(LATER), move |_, _, app: &mut App| {
            if std::mem::take(&mut app.finger_rests) {
                log::debug!("a finger rests at {p:?}: the right button");
                app.right_click(&qh, &screen, p);
            }
            TimeoutAction::Drop
        });
    }

    /// Chooses the cursor: the arrow for a mouse, and for a pen the dot, or nothing while the dot is
    /// drawn with its drop.
    pub fn point(&mut self) {
        use crate::system::dot::Under;
        let pen = &self.shell.config.pen;
        let drawn = pen.trail && self.shell.theme.motion() > 0.0 && !self.locker.active;
        let under = match self.pen_near && pen.dot {
            false => Under::Arrow,
            // The compositor has the newest place of a pen that comes through the network.
            true if self.shell.links.drawn.is_some() => Under::Dot,
            // A mouse needs its arrow while the pen lies there.
            true if drawn && !self.trail.held() => Under::Arrow,
            true if drawn && self.trail.draws() => Under::Nothing,
            true => Under::Dot,
        };
        if under != self.dotted {
            self.dotted = under;
            let _ = self.dot.send(under);
        }
    }

    /// The pen goes over the screen without a touch, or has only come there.
    fn trailed(&mut self, qh: &QueueHandle<Self>, pointer: Option<[f32; 2]>, moves: bool) {
        let pen = &self.shell.config.pen;
        let (true, Some(at)) = (pen.trail && self.shell.theme.motion() > 0.0, pointer) else { return };
        let place = self.shell.hypr.monitors.iter().find_map(|m| {
            let p = [at[0] - m.x as f32, at[1] - m.y as f32];
            let size = self.screens.iter().find(|s| s.name == m.name)?.size();
            (p[0] >= 0.0 && p[1] >= 0.0 && p[0] < size[0] && p[1] < size[1]).then(|| (m.name.clone(), [m.x as f32, m.y as f32], p))
        });
        if let Some((name, origin, p)) = place {
            // Whole pixels are told, and the middle of one is nearer to the truth.
            self.trail.go(&name, origin, moves.then_some([p[0] + 0.5, p[1] + 0.5]));
            crate::trail::Trail::sync(self, qh);
            self.trail.draw(&self.shell.theme, self.shell.config.pen.dot, self.shell.links.drawn.is_some(), &mut self.text, &mut self.renderer, self.display, qh);
            self.point();
        }
    }

    /// The pen touched the shell. While a popup is open it has the pen everywhere: beside it the
    /// popup closes, as it does with a mouse.
    pub fn pen_events(&mut self, qh: &QueueHandle<Self>, events: &[PointerEvent]) {
        for event in events {
            if matches!(event.kind, PointerEventKind::Press { button: LEFT, .. })
                && let at = [event.position.0 as f32, event.position.1 as f32]
                && self.surface_mut(&event.surface).is_some_and(|s| !s.takes(at))
            {
                self.beside();
                continue;
            }
            self.route_pointer(std::slice::from_ref(event));
        }
        self.draw(qh);
    }

    /// Something was touched that is not of the shell.
    fn beside(&mut self) {
        let panels = self.shell.panels.get_mut();
        if !panels.open.is_empty() || !panels.parts.is_empty() {
            panels.close();
        }
    }

    /// The name of the screen with the glass, and the place on it.
    fn glass(&self, at: [f32; 2]) -> Option<(String, [f32; 2])> {
        if let Some(name) = &self.shell.links.drawn {
            // The glass is that of another computer, which has turned it already.
            let size = self.screens.iter().find(|s| s.name == *name)?.size();
            return Some((name.clone(), [0, 1].map(|i| (at[i] * size[i]).min(size[i] - 1.0))));
        }
        let monitor = built_in(&self.shell)?;
        let size = self.screens.iter().find(|s| s.name == monitor.name)?.size();
        let [x, y] = turned(at, monitor.transform);
        // The last pixel is the last place that is on it.
        Some((monitor.name.clone(), [(x * size[0]).min(size[0] - 1.0), (y * size[1]).min(size[1] - 1.0)]))
    }

    /// Where the surface of the keyboard begins: it stands on the bottom.
    fn board_top(&mut self, screen: &str) -> f32 {
        let high = self.screens.iter().find(|s| s.name == screen).map_or(0.0, |s| s.size()[1]);
        self.board.whereabouts().filter(|(output, _)| *output == screen).map_or(0.0, |(_, surface)| high - surface.height as f32)
    }

    /// What of the shell is at this point of a screen, from the top, as the compositor would find it.
    fn surface_at(&mut self, screen: &str, p: [f32; 2]) -> Option<(WlSurface, (f64, f64))> {
        let at = (p[0] as f64, p[1] as f64);
        if self.locker.active {
            return self.locker.screens.iter().find(|s| s.name == screen).map(|s| (s.surface.wl().clone(), at));
        }
        if let Some(surface) = self.asker.on(screen).or(self.edges.on(screen)) {
            return Some((surface.wl().clone(), at));
        }
        let own = self.screens.iter().find(|s| s.name == screen)?;
        if own.calling() {
            return own.touched(&self.shell, p).map(|wl| (wl.clone(), at));
        }
        let top = self.board_top(screen);
        if let Some((_, surface)) = self.board.whereabouts().filter(|(output, surface)| *output == screen && surface.takes([p[0], p[1] - top])) {
            return Some((surface.wl().clone(), (at.0, at.1 - top as f64)));
        }
        let own = self.screens.iter().find(|s| s.name == screen)?;
        own.touched(&self.shell, p).map(|wl| (wl.clone(), at))
    }

    /// Lets go what the first finger pressed, without a click.
    fn let_finger_go(&mut self) {
        if let Some((_, surface, position)) = self.finger.take() {
            let kinds = [PointerEventKind::Leave { serial: 0 }, PointerEventKind::Release { time: 0, button: LEFT, serial: 0 }];
            self.route_pointer(&kinds.map(|kind| PointerEvent { surface: surface.clone(), position, kind }));
        }
    }

    /// Three fingers take the desks. What lies over the windows goes away first.
    fn begin_swipe(&mut self, screen: &str) -> bool {
        // The open overview has swipes of its own.
        if self.locker.active || self.asker.on(screen).is_some() || self.shell.panels.borrow().open == "overview" {
            return false;
        }
        for one in &mut self.screens {
            one.forget(&self.shell);
            one.close_menu();
        }
        self.let_finger_go();
        self.beside();
        true
    }

    /// Opens the menu around this point, with the program that is there.
    fn call_menu(&mut self, qh: &QueueHandle<Self>, screen: &str, p: [f32; 2], pen: bool) {
        if self.locker.active || self.asker.on(screen).is_some() {
            return;
        }
        self.let_finger_go();
        // An open menu takes the whole screen, and is no reason to miss the window under it.
        let calling = self.screens.iter().any(|s| s.name == screen && s.calling());
        let covered = !calling && self.surface_at(screen, p).is_some_and(|(wl, _)| !self.screens.iter().any(|s| s.wl() == &wl));
        let Some(monitor) = self.shell.hypr.monitor(screen) else { return };
        let point = [p[0] + monitor.x as f32, p[1] + monitor.y as f32];
        let window = if covered { None } else { under(&self.shell.hypr, monitor, point) };
        for one in &mut self.screens {
            if one.name == screen {
                one.call_menu(&self.shell, p, window.clone(), pen);
            } else {
                one.close_menu();
            }
        }
        self.draw(qh);
    }

    /// Presses the right button there, for the menu that the program has itself.
    pub fn right_click(&mut self, qh: &QueueHandle<Self>, screen: &str, at: [f32; 2]) {
        use smithay_client_toolkit::reexports::client::protocol::wl_pointer::ButtonState;
        const RIGHT: u32 = 0x111;
        let Some(own) = self.screens.iter().find(|s| s.name == screen) else { return };
        let (size, seat) = (own.size(), self.seats.seats().next());
        let Some(pointer) = self.pointers.as_ref().map(|p| p.create_virtual_pointer_with_output(seat.as_ref(), Some(&own.output), qh, Ignore)) else { return };
        let time = self.started.elapsed().as_millis() as u32;
        let whole = |part: f32| part.max(0.0).round() as u32;
        pointer.motion_absolute(time, whole(at[0]), whole(at[1]), whole(size[0]), whole(size[1]));
        pointer.frame();
        for state in [ButtonState::Pressed, ButtonState::Released] {
            pointer.button(time, RIGHT, state);
            pointer.frame();
        }
        pointer.destroy();
    }

    /// The compositor counts the time without a hand, and the fingers are not told to it.
    fn present(&mut self, qh: &QueueHandle<Self>) {
        if self.presence.told.is_some_and(|at| at.elapsed() < STIR) {
            return;
        }
        self.presence.told = Some(Instant::now());
        if self.presence.pointer.is_none() {
            let seat = self.seats.seats().next();
            self.presence.pointer = self.pointers.as_ref().map(|p| p.create_virtual_pointer(seat.as_ref(), qh, Ignore));
        }
        if let Some(pointer) = &self.presence.pointer {
            // The end of a scroll that never was: the pointer stays where it is, and hidden. The
            // source goes last, for the axis takes its place.
            use smithay_client_toolkit::reexports::client::protocol::wl_pointer::{Axis, AxisSource};
            pointer.axis(self.started.elapsed().as_millis() as u32, Axis::VerticalScroll, 0.0);
            pointer.axis_source(AxisSource::Continuous);
            pointer.frame();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_chosen_programs_get_the_right_button() {
        let classes = chili_services::config::Tablet::default().hold;
        assert!(wants(&classes, "org.telegram.desktop") && wants(&classes, "org.Telegram.desktop"));
        assert!(!wants(&classes, "firefox") && !wants(&classes, ""));
    }
    use crate::system::hyprland::Client;

    #[test]
    fn the_glass_turns_with_the_screen() {
        // The corner at the top left of the glass, on each side of the screen in turn.
        assert_eq!(turned([0.0, 0.0], 0), [0.0, 0.0]);
        assert_eq!(turned([0.0, 0.0], 1), [1.0, 0.0]);
        assert_eq!(turned([0.0, 0.0], 2), [1.0, 1.0]);
        assert_eq!(turned([0.0, 0.0], 3), [0.0, 1.0]);
        assert_eq!(turned([0.25, 0.5], 3), [0.5, 0.75]);
    }

    #[test]
    fn the_zero_of_a_turned_glass_is_outside() {
        for quarters in 0..4 {
            for at in [[0.0, 0.5], [0.5, 0.0], [0.5, 0.5]] {
                assert_eq!(outside(at, quarters), turned(at, quarters).contains(&1.0), "{at:?} {quarters}");
            }
        }
    }

    #[test]
    fn a_floating_window_is_over_a_tiled_one() {
        let window = |address: &str, workspace: i64, floating: bool, focus: i64| Client {
            address: address.into(),
            workspace,
            workspace_name: if workspace < 0 { "special:chat".into() } else { workspace.to_string() },
            at: [100, 100],
            size: [200, 200],
            floating,
            focus,
            ..Client::default()
        };
        let mut hypr = Hypr { clients: vec![window("tiled", 1, false, 0), window("floats", 1, true, 1), window("other", 2, true, 2)], ..Hypr::default() };
        let mut monitor = Monitor { workspace: 1, ..Monitor::default() };
        let at = |hypr: &Hypr, monitor: &Monitor, p| under(hypr, monitor, p).map(|u| u.address);
        assert_eq!(at(&hypr, &monitor, [150.0, 150.0]).as_deref(), Some("floats"));
        assert_eq!(at(&hypr, &monitor, [50.0, 150.0]), None);
        hypr.clients.push(window("chat", -98, false, 3));
        monitor.special = Some("chat".into());
        assert_eq!(at(&hypr, &monitor, [150.0, 150.0]).as_deref(), Some("chat"));
    }
}
