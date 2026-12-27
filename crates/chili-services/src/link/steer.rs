//! The hands on another computer. The keyboards, the mice and the pen are taken from the
//! compositor here, and the other computer makes devices of the same kind, so a touchpad stays a
//! touchpad there, with its gestures, and a pen keeps its pressure and tilt. The kernel gives
//! everything back by itself if the shell falls.

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    io::{self, Read},
    os::{fd::AsRawFd, unix::net::UnixStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

use anyhow::{Context, Result, ensure};
use evdev::{
    AbsInfo, AbsoluteAxisCode, AttributeSet, BusType, Device, EventType, InputEvent, InputId, KeyCode, MiscCode, PropType, RelativeAxisCode,
    UinputAbsSetup, uinput::VirtualDevice,
};
use serde::{Deserialize, Serialize};

/// The devices that are made here begin with this, and are never taken.
pub const NAME: &str = "chili-link ";
/// Nobody has touched anything for so long: the hands come back, and the computer may sleep.
const REST: Duration = Duration::from_secs(300);
const MOST: usize = 16;
/// Where the button that brings the pen back is on the glass, as parts of it. A finger that comes
/// down there does not go to the other computer.
pub const STOP: [f32; 4] = [0.41, 0.055, 0.18, 0.06];
/// It is held for so long, as a palm may lie on it.
pub const STOP_HOLD: Duration = Duration::from_millis(700);
/// A device tells this about one event.
const EVENT: usize = 8;

const BTN_LEFT: u16 = KeyCode::BTN_LEFT.0;
const BTN_TOUCH: u16 = KeyCode::BTN_TOUCH.0;
const SLOT: u16 = AbsoluteAxisCode::ABS_MT_SLOT.0;
const PLACE: [AbsoluteAxisCode; 2] = [AbsoluteAxisCode::ABS_MT_POSITION_X, AbsoluteAxisCode::ABS_MT_POSITION_Y];
const TRACK: u16 = AbsoluteAxisCode::ABS_MT_TRACKING_ID.0;
const KEYS: u16 = EventType::KEY.0;
const AXES: u16 = EventType::ABSOLUTE.0;

/// What a device can do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shape {
    name: String,
    /// Bus, vendor, product and version.
    id: [u16; 4],
    keys: Vec<u16>,
    ways: Vec<u16>,
    /// The code, the smallest and the largest value, the fuzz, the flat part and the resolution.
    axes: Vec<(u16, [i32; 5])>,
    marks: Vec<u16>,
    notes: Vec<u16>,
}

impl Shape {
    fn of(device: &Device) -> Result<Self> {
        let id = device.input_id();
        Ok(Self {
            name: device.name().unwrap_or("unnamed").to_owned(),
            id: [id.bus_type().0, id.vendor(), id.product(), id.version()],
            // The other computer is not turned off with a key of this one.
            keys: device.supported_keys().map(|k| k.iter().map(|k| k.0).filter(|k| *k != KeyCode::KEY_POWER.0).collect()).unwrap_or_default(),
            ways: device.supported_relative_axes().map(|a| a.iter().map(|a| a.0).collect()).unwrap_or_default(),
            axes: device.get_absinfo()?.map(|(code, i)| (code.0, [i.minimum(), i.maximum(), i.fuzz(), i.flat(), i.resolution()])).collect(),
            marks: device.properties().iter().map(|p| p.0).collect(),
            notes: device.misc_properties().map(|m| m.iter().map(|m| m.0).collect()).unwrap_or_default(),
        })
    }

    fn is_pen(&self) -> bool {
        self.keys.contains(&KeyCode::BTN_TOOL_PEN.0)
    }

    fn is_keyboard(&self) -> bool {
        [KeyCode::KEY_A, KeyCode::KEY_SPACE, KeyCode::KEY_ENTER].iter().all(|k| self.keys.contains(&k.0))
    }

    fn is_touch(&self) -> bool {
        !self.is_pen() && self.marks.contains(&PropType::DIRECT.0) && [SLOT, PLACE[0].0, PLACE[1].0].iter().all(|c| self.axis(*c).is_some())
    }

    fn is_mouse(&self) -> bool {
        let mouse = self.ways.contains(&RelativeAxisCode::REL_X.0) && self.keys.contains(&BTN_LEFT);
        !self.is_pen() && (mouse || self.is_pad())
    }

    fn is_pad(&self) -> bool {
        self.keys.contains(&KeyCode::BTN_TOOL_FINGER.0) && !self.marks.contains(&PropType::DIRECT.0)
    }

    fn axis(&self, code: u16) -> Option<[i32; 5]> {
        self.axes.iter().find(|(c, _)| *c == code).map(|(_, a)| *a)
    }

    /// The name of its copy, of letters that mean nothing to anybody.
    fn copy_name(&self) -> String {
        let plain = self.name.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-')).take(60);
        format!("{NAME}{}", plain.collect::<String>())
    }

    /// The same as Hyprland writes it.
    pub fn compositor_name(&self) -> String {
        self.copy_name().to_lowercase().replace(' ', "-")
    }
}

/// How the pen's glass lies on the screen of the other computer, so that a circle stays one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// Quarters by which this screen is turned.
    pub turn: u8,
    /// The part of the glass, across and down as it is seen, that stands for the whole screen.
    pub part: [f32; 2],
}

impl Fit {
    /// Of a glass and a screen by how much wider they are than tall.
    pub fn new(glass: f32, screen: f32, turn: u8) -> Self {
        let glass = if turn % 2 == 1 { 1.0 / glass } else { glass };
        let part = if screen > glass { [1.0, glass / screen] } else { [screen / glass, 1.0] };
        Self { turn, part }
    }

    /// From a place on the glass as it was built to the one that is seen, both from 0 to 1.
    fn seen(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        match self.turn % 4 {
            1 => [1.0 - y, x],
            2 => [1.0 - x, 1.0 - y],
            3 => [y, 1.0 - x],
            _ => [x, y],
        }
    }

    /// And to the one on the screen of the other computer.
    fn place(&self, at: [f32; 2]) -> [f32; 2] {
        let seen = self.seen(at);
        [0, 1].map(|i| ((seen[i] - (1.0 - self.part[i]) / 2.0) / self.part[i]).clamp(0.0, 1.0))
    }

    fn tilt(&self, [x, y]: [i32; 2]) -> [i32; 2] {
        match self.turn % 4 {
            1 => [-y, x],
            2 => [-x, -y],
            3 => [y, -x],
            _ => [x, y],
        }
    }
}

/// A pair of axes that is told together once it is turned.
struct Pair {
    codes: [u16; 2],
    ends: [[i32; 5]; 2],
    now: [i32; 2],
}

/// Where this value is along its axis, from 0 to 1, and back.
fn part(end: [i32; 5], value: i32) -> f32 {
    (value - end[0]) as f32 / (end[1] - end[0]).max(1) as f32
}

fn whole(end: [i32; 5], part: f32) -> i32 {
    end[0] + (part * (end[1] - end[0]) as f32).round() as i32
}

/// A finger on the touchscreen.
#[derive(Debug, Clone, Copy, Default)]
struct Finger {
    at: [i32; 2],
    on: bool,
    /// Since when it holds the button, if it is there and not for the other computer.
    stops: Option<Instant>,
    /// It is for this computer until it leaves the glass.
    kept: bool,
}

/// The fingers of a touchscreen, told in the way the other screen sees them.
struct Touch {
    ends: [[i32; 5]; 2],
    slot: i32,
    fingers: BTreeMap<i32, Finger>,
}

impl Touch {
    fn at(&self, finger: &Finger) -> [f32; 2] {
        [0, 1].map(|i| part(self.ends[i], finger.at[i]))
    }

    fn translate(&mut self, events: &[InputEvent], fit: Fit) -> Vec<InputEvent> {
        // What each finger does, in its order, and what is of no finger.
        let mut parts: Vec<(i32, Vec<InputEvent>, bool)> = Vec::new();
        let mut rest = Vec::new();
        for event in events {
            let code = event.code();
            // All axes from the slot on are of one finger.
            if event.event_type().0 != AXES || code < SLOT {
                rest.push(*event);
                continue;
            }
            if code == SLOT {
                self.slot = event.value();
                continue;
            }
            if parts.last().is_none_or(|p| p.0 != self.slot) {
                parts.push((self.slot, Vec::new(), false));
            }
            let Some(own) = parts.last_mut() else { continue };
            let finger = self.fingers.entry(self.slot).or_default();
            if let Some(i) = PLACE.iter().position(|p| p.0 == code) {
                finger.at[i] = event.value();
                own.2 = true;
            } else {
                if code == TRACK {
                    finger.on = event.value() >= 0;
                    own.2 |= finger.on;
                    if finger.on {
                        // Decided below, once it is known where it came down.
                        *finger = Finger { at: finger.at, on: true, stops: Some(Instant::now()), kept: false };
                    }
                }
                own.1.push(*event);
            }
        }
        let mut out = Vec::new();
        let mut kept = false;
        for (slot, events, moved) in parts {
            let others = self.fingers.iter().any(|(s, f)| *s != slot && f.on);
            let Some(finger) = self.fingers.get(&slot).copied() else { continue };
            let seen = fit.seen(self.at(&finger));
            let stops = (0..2).all(|i| (STOP[i]..STOP[i] + STOP[i + 2]).contains(&seen[i]));
            let began = events.iter().any(|e| e.code() == TRACK && e.value() >= 0);
            let place = fit.place(self.at(&finger));
            let Some(own) = self.fingers.get_mut(&slot) else { continue };
            if began {
                own.kept = stops && !others;
            }
            if !stops || !own.on || !own.kept {
                own.stops = None;
            }
            if own.kept {
                kept = true;
                continue;
            }
            // One that was there before the hands went is nobody's.
            if !own.on && !events.iter().any(|e| e.code() == TRACK) {
                continue;
            }
            out.push(InputEvent::new(AXES, SLOT, slot));
            out.extend(events);
            if moved {
                out.extend([0, 1].map(|i| InputEvent::new(AXES, PLACE[i].0, whole(self.ends[i], place[i]))));
            }
        }
        if !kept || self.fingers.values().any(|f| f.on && !f.kept) {
            out.extend(rest);
        }
        out
    }

    /// Since when the button is held.
    fn stops(&self) -> Option<Instant> {
        self.fingers.values().find_map(|f| f.stops.filter(|_| f.on && f.kept))
    }
}

pub struct Source {
    device: Device,
    pub shape: Shape,
    place: Option<Pair>,
    tilt: Option<Pair>,
    touch: Option<Touch>,
    /// It could not be taken, and stays with this computer.
    stays: bool,
}

impl Source {
    fn new(device: Device) -> Result<Self> {
        let shape = Shape::of(&device)?;
        let pair = |codes: [AbsoluteAxisCode; 2]| {
            let codes = codes.map(|c| c.0);
            Some(Pair { codes, ends: [shape.axis(codes[0])?, shape.axis(codes[1])?], now: [0; 2] })
        };
        let ends = shape.axis(PLACE[0].0).zip(shape.axis(PLACE[1].0));
        let touch = ends.filter(|_| shape.is_touch()).map(|(x, y)| Touch { ends: [x, y], slot: 0, fingers: BTreeMap::new() });
        let (place, tilt) = if shape.is_pen() {
            (pair([AbsoluteAxisCode::ABS_X, AbsoluteAxisCode::ABS_Y]), pair([AbsoluteAxisCode::ABS_TILT_X, AbsoluteAxisCode::ABS_TILT_Y]))
        } else if touch.is_some() {
            (pair([AbsoluteAxisCode::ABS_X, AbsoluteAxisCode::ABS_Y]), None)
        } else {
            (None, None)
        };
        Ok(Self { device, shape, place, tilt, touch, stays: false })
    }

    /// How much wider the glass of the pen is than tall.
    pub fn glass(&self) -> Option<f32> {
        let long = |e: [i32; 5]| (e[1] - e[0]) as f32 / e[4].max(1) as f32;
        let place = self.place.as_ref().filter(|_| self.shape.is_pen())?;
        Some(long(place.ends[0]) / long(place.ends[1]))
    }

    /// For everybody who hears the device, whatever is held on it is let go. What the hand still
    /// holds begins anew for those who hear it next.
    fn let_go(&mut self) {
        let held: Vec<u16> = self.device.get_key_state().map(|k| k.iter().map(|k| k.0).collect()).unwrap_or_default();
        let mut events: Vec<InputEvent> = Vec::new();
        if let Some([_, last, ..]) = self.shape.axis(SLOT) {
            for slot in 0..=last.clamp(0, 31) {
                events.push(InputEvent::new(AXES, SLOT, slot));
                events.push(InputEvent::new(AXES, TRACK, -1));
            }
        }
        events.extend(held.into_iter().map(|key| InputEvent::new(KEYS, key, 0)));
        if !events.is_empty() {
            events.push(InputEvent::new(EventType::SYNCHRONIZATION.0, 0, 0));
            if let Err(error) = self.device.send_events(&events) {
                log::warn!("{} is not let go: {error}", self.shape.name);
            }
        }
    }

    fn holds(&self, key: u16) -> bool {
        self.device.get_key_state().is_ok_and(|k| k.contains(KeyCode(key)))
    }

    /// Something is dragged with it: its button is held, or a finger that has tapped before.
    fn drags(&self) -> bool {
        self.shape.is_mouse() && (self.holds(BTN_LEFT) || self.shape.is_pad() && self.holds(BTN_TOUCH))
    }

    /// The button is held by the hand, but not for the kernel, which would not tell its end.
    fn press(&mut self) {
        let events = [InputEvent::new(KEYS, BTN_LEFT, 1), InputEvent::new(EventType::SYNCHRONIZATION.0, 0, 0)];
        if let Err(error) = self.device.send_events(&events) {
            log::warn!("the button of {} is not held: {error}", self.shape.name);
        }
    }

    /// The events as they are for the other computer.
    fn translate(&mut self, events: &[InputEvent], fit: Option<Fit>) -> Vec<InputEvent> {
        let Some(fit) = fit.filter(|_| self.place.is_some() || self.touch.is_some()) else { return events.to_vec() };
        let fingers = self.touch.as_mut().map(|t| t.translate(events, fit));
        let events = fingers.as_deref().unwrap_or(events);
        let mut out = Vec::new();
        let (mut moved, mut leaned) = (false, false);
        for event in events {
            let mut taken = false;
            for (pair, changed) in [(&mut self.place, &mut moved), (&mut self.tilt, &mut leaned)] {
                if event.event_type().0 == AXES
                    && let Some(pair) = pair
                    && let Some(i) = pair.codes.iter().position(|c| *c == event.code())
                {
                    pair.now[i] = event.value();
                    *changed = true;
                    taken = true;
                }
            }
            if !taken {
                out.push(*event);
            }
        }
        if let Some(pair) = self.place.as_ref().filter(|_| moved) {
            let ends = pair.ends;
            let at = fit.place([0, 1].map(|i| part(ends[i], pair.now[i])));
            out.extend([0, 1].map(|i| InputEvent::new(AXES, pair.codes[i], whole(ends[i], at[i]))));
        }
        if let Some(pair) = self.tilt.as_ref().filter(|_| leaned) {
            let now = fit.tilt(pair.now);
            out.extend([0, 1].map(|i| InputEvent::new(AXES, pair.codes[i], now[i])));
        }
        out
    }

    /// The pen may already be over the glass, and tells only what changes.
    fn look(&mut self) {
        if let Ok(state) = self.device.get_abs_state() {
            for pair in [&mut self.place, &mut self.tilt].into_iter().flatten() {
                pair.now = pair.codes.map(|c| state[usize::from(c)].value);
            }
            if let (Some(touch), Some([_, last, ..])) = (&mut self.touch, self.shape.axis(SLOT)) {
                touch.slot = state[usize::from(SLOT)].value;
                let [x, y] = PLACE.map(|code| crate::hand::slots(&self.device, code, last.clamp(0, 63) as usize + 1));
                touch.fingers = x.into_iter().zip(y).enumerate().map(|(i, (x, y))| (i as i32, Finger { at: [x, y], ..Finger::default() })).collect();
            }
        }
    }
}

/// Only these devices, to try it without taking the hands of whoever sits here.
#[cfg(debug_assertions)]
fn allowed(name: &str) -> bool {
    std::env::var("CHILI_STEER_ONLY").map_or(true, |only| name.contains(&only))
}

#[cfg(not(debug_assertions))]
fn allowed(_: &str) -> bool {
    true
}

/// Tells when somebody moves the mouse, the touchpad or the pen of this computer. It listens until the
/// socket is dropped.
pub fn when_touched(tell: impl FnOnce() + Send + 'static) -> Result<UnixStream> {
    let (stop, stopped) = UnixStream::pair()?;
    std::thread::Builder::new().name("chili-touched".into()).spawn(move || {
        let mut tell = Some(tell);
        touched(&stopped, || {
            if let Some(tell) = tell.take() {
                tell();
            }
            false
        });
    })?;
    Ok(stop)
}

/// The same again and again, but not more often than this.
pub fn while_touched(rests: Duration, tell: impl Fn() + Send + 'static) -> Result<UnixStream> {
    let (stop, stopped) = UnixStream::pair()?;
    std::thread::Builder::new().name("chili-moved".into()).spawn(move || {
        touched(&stopped, || {
            tell();
            std::thread::sleep(rests);
            true
        });
    })?;
    Ok(stop)
}

/// When a device came or went, and whether that was just now. The files of a new one are there before
/// they may be read, so then it is to be looked again.
pub fn changed() -> (Option<SystemTime>, bool) {
    const YOUNG: Duration = Duration::from_millis(1500);
    let at = std::fs::metadata("/dev/input").and_then(|m| m.modified()).ok();
    (at, at.and_then(|at| at.elapsed().ok()).is_some_and(|age| age < YOUNG))
}

/// Tells of each touch for as long as the answer is yes.
fn touched(stopped: &UnixStream, mut heard: impl FnMut() -> bool) {
    /// Devices that come later are looked for so often.
    const AGAIN: i32 = 2000;
    /// And when one has just come.
    const SOON: i32 = 400;
    loop {
        let seen = changed();
        let mut devices: Vec<Device> = evdev::enumerate()
            .map(|(_, device)| device)
            .filter(|device| {
                let name = device.name().unwrap_or_default();
                !name.starts_with(NAME) && allowed(name) && Shape::of(device).is_ok_and(|s| s.is_mouse() || s.is_pen())
            })
            .collect();
        // Nobody could bring the pointer back.
        if devices.is_empty() && !heard() {
            return;
        }
        for device in &devices {
            let _ = device.set_nonblocking(true);
        }
        let mut files: Vec<libc::pollfd> = std::iter::once(stopped.as_raw_fd())
            .chain(devices.iter().map(|d| d.as_raw_fd()))
            .map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 })
            .collect();
        loop {
            // SAFETY: the array lives through the call, and the files are open.
            let ready = unsafe { libc::poll(files.as_mut_ptr(), files.len() as libc::nfds_t, if seen.1 { SOON } else { AGAIN }) };
            if ready > 0 {
                if files[0].revents != 0 || !heard() {
                    return;
                }
                // What has come in the meantime is the same touch. One that is gone is not heard any more.
                let gone = devices.iter_mut().any(|d| d.fetch_events().is_err_and(|e| e.kind() != io::ErrorKind::WouldBlock));
                if gone {
                    break;
                }
            }
            if ready < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                heard();
                return;
            }
            if changed() != seen {
                break;
            }
        }
    }
}

/// The devices for the hands, and for the pen the glass with it.
pub fn sources(pen: bool) -> Result<Vec<Source>> {
    let mut found = Vec::new();
    let mut others = Vec::new();
    for (path, device) in evdev::enumerate() {
        let name = device.name().unwrap_or_default().to_owned();
        if name.starts_with(NAME) || !allowed(&name) {
            others.push(device);
            continue;
        }
        let source = match Source::new(device) {
            Ok(source) => source,
            Err(error) => {
                log::debug!("{}: {error:#}", path.display());
                continue;
            }
        };
        let shape = &source.shape;
        if shape.is_keyboard() || shape.is_mouse() || pen && (shape.is_pen() || shape.is_touch()) {
            source.device.set_nonblocking(true)?;
            found.push(source);
        } else {
            others.push(source.device);
        }
    }
    // The kernel takes its time to close each of them, and nobody has to wait for that.
    std::thread::spawn(move || drop(others));
    found.sort_by(|a, b| a.shape.name.cmp(&b.shape.name));
    found.truncate(MOST);
    ensure!(!pen || found.iter().any(|s| s.shape.is_pen()), "there is no pen here");
    ensure!(!found.is_empty(), "no keyboard or mouse can be read: is the user in the group input?");
    Ok(found)
}

pub enum Out {
    /// A batch for the other computer.
    Batch(Vec<u8>),
    /// The screen was turned, and this part of the glass counts now.
    Part([f32; 2]),
    /// The button that brings the pen back is held, or no more.
    Held(bool),
    /// The hands are back.
    Home,
}

/// The devices belong to the other computer until this is dropped.
pub struct Hold {
    _stop: UnixStream,
    back: Arc<AtomicBool>,
}

impl Hold {
    /// The hands bring something back, so their button stays held.
    pub fn brings(&self) {
        self.back.store(true, Ordering::Relaxed);
    }
}

/// Whether something is dragged with these devices.
pub fn drags(sources: &[Source]) -> bool {
    sources.iter().any(Source::drags)
}

/// Waits until nothing is dragged with the mouse or the touchpad any more, but not for ever.
pub fn until_let_go() {
    const MOST: Duration = Duration::from_secs(120);
    /// A finger that was taken over is told of again only with its next move.
    const SURE: Duration = Duration::from_millis(250);
    let since = Instant::now();
    let Ok(sources) = sources(false) else { return };
    let mut last = Instant::now();
    while last.elapsed() < SURE && since.elapsed() < MOST {
        if drags(&sources) {
            last = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(12));
    }
}

/// Takes the devices from this computer and tells what they do. What the hands carry stays in them.
pub fn hold(mut sources: Vec<Source>, fit: Option<impl Fn() -> Fit + Send + 'static>, carries: bool, tell: impl Fn(Out) + Send + 'static) -> Result<Hold> {
    let (stop, mut stopped) = UnixStream::pair()?;
    let back = Arc::new(AtomicBool::new(false));
    let pressed: Vec<bool> = sources.iter().map(|s| carries && s.shape.is_mouse() && s.holds(BTN_LEFT)).collect();
    // One that was tapped has no button: the finger lets go of it.
    let mut taps = carries && !pressed.contains(&true);
    for (source, pressed) in sources.iter_mut().zip(pressed) {
        source.let_go();
        // What they did so far was for this computer.
        while source.device.fetch_events().is_ok_and(|events| events.count() > 0) {}
        source.look();
        let mut taken = source.device.grab();
        // The shell itself may have the touchscreen, and gives it back when nothing touches it.
        for _ in 0..10 {
            if taken.is_ok() || source.touch.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
            taken = source.device.grab();
        }
        if let Err(error) = taken {
            if source.touch.is_some() {
                log::warn!("{} stays here: {error}", source.shape.name);
                source.stays = true;
                continue;
            }
            // Those before it come back with their files.
            return Err(error).with_context(|| format!("{} belongs to somebody else", source.shape.name));
        }
        if pressed {
            // A mouse that was moved in between has pressed it here again.
            for _ in 0..10 {
                if !source.holds(BTN_LEFT) {
                    break;
                }
                source.device.ungrab()?;
                source.let_go();
                source.device.grab()?;
            }
            source.press();
        }
    }
    let brings = back.clone();
    std::thread::Builder::new().name("chili-steer".into()).spawn(move || {
        if let Err(error) = follow(&mut sources, fit.as_ref(), &mut taps, &mut stopped, &tell) {
            log::warn!("the hands come back: {error:#}");
        }
        // The kernel takes some time for each, and the mouse is waited for.
        std::thread::scope(|all| {
            for source in sources.iter_mut().filter(|s| !s.stays) {
                all.spawn(|| {
                    let pressed = brings.load(Ordering::Relaxed) && source.shape.is_mouse() && source.holds(BTN_LEFT);
                    source.let_go();
                    let _ = source.device.ungrab();
                    if pressed {
                        source.press();
                    }
                });
            }
        });
        tell(Out::Home);
    })?;
    Ok(Hold { _stop: stop, back })
}

fn follow(sources: &mut [Source], fit: Option<&impl Fn() -> Fit>, taps: &mut bool, stopped: &mut UnixStream, tell: &impl Fn(Out)) -> Result<()> {
    let mut held: HashSet<u16> = HashSet::new();
    let mut last = Instant::now();
    let mut turn = fit.map(|fit| fit().turn);
    let mut stops: Option<Instant> = None;
    loop {
        let mut files: Vec<libc::pollfd> = std::iter::once(stopped.as_raw_fd())
            .chain(sources.iter().map(|s| s.device.as_raw_fd()))
            .map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 })
            .collect();
        for (file, _) in files[1..].iter_mut().zip(sources.iter()).filter(|(_, s)| s.stays) {
            // The kernel passes over it.
            file.fd = -1;
        }
        let rests = REST.saturating_sub(last.elapsed());
        let wait = stops.map_or(rests, |since| rests.min(STOP_HOLD.saturating_sub(since.elapsed()))).as_millis() as i32 + 1;
        // SAFETY: the array lives through the call, and the files are open.
        if unsafe { libc::poll(files.as_mut_ptr(), files.len() as libc::nfds_t, wait) } < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error.into());
        }
        if files[0].revents != 0 {
            let _ = stopped.read(&mut [0; 8]);
            return Ok(());
        }
        if last.elapsed() >= REST || stops.is_some_and(|since| since.elapsed() >= STOP_HOLD) {
            return Ok(());
        }
        let now = fit.map(|fit| fit());
        if let Some(now) = now.filter(|now| turn != Some(now.turn)) {
            turn = Some(now.turn);
            tell(Out::Part(now.part));
        }
        for (i, source) in sources.iter_mut().enumerate() {
            if files[i + 1].revents == 0 {
                continue;
            }
            last = Instant::now();
            let events: Vec<InputEvent> = match source.device.fetch_events() {
                Ok(events) => events.collect(),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => continue,
                Err(error) => return Err(error).with_context(|| format!("{} is gone", source.shape.name)),
            };
            for group in events.split(|e| e.event_type() == EventType::SYNCHRONIZATION).filter(|g| !g.is_empty()) {
                for event in group.iter().filter(|e| e.event_type() == EventType::KEY) {
                    if event.value() == 0 {
                        held.remove(&event.code());
                    } else {
                        held.insert(event.code());
                    }
                }
                if calls_home(&held) {
                    return Ok(());
                }
                let events = source.translate(group, now);
                if !events.is_empty() {
                    tell(Out::Batch(encode(i as u8, &events)));
                }
                let lifted = |e: &InputEvent| e.event_type() == EventType::KEY && e.code() == BTN_TOUCH && e.value() == 0;
                if *taps && source.shape.is_pad() && group.iter().any(lifted) {
                    *taps = false;
                    tell(Out::Batch(encode(i as u8, &[InputEvent::new(KEYS, BTN_LEFT, 0)])));
                }
            }
        }
        let held = sources.iter().find_map(|s| s.touch.as_ref()?.stops());
        if held.is_some() != stops.is_some() {
            tell(Out::Held(held.is_some()));
        }
        stops = held;
    }
}

/// Ctrl+Alt+Esc.
fn calls_home(held: &HashSet<u16>) -> bool {
    let any = |keys: [KeyCode; 2]| keys.iter().any(|k| held.contains(&k.0));
    held.contains(&KeyCode::KEY_ESC.0) && any([KeyCode::KEY_LEFTCTRL, KeyCode::KEY_RIGHTCTRL]) && any([KeyCode::KEY_LEFTALT, KeyCode::KEY_RIGHTALT])
}

/// The device, how many events, and the events.
fn encode(device: u8, events: &[InputEvent]) -> Vec<u8> {
    let events = &events[..events.len().min(usize::from(u16::MAX))];
    let mut out = vec![device];
    out.extend((events.len() as u16).to_be_bytes());
    for event in events {
        out.extend(event.event_type().0.to_be_bytes());
        out.extend(event.code().to_be_bytes());
        out.extend(event.value().to_be_bytes());
    }
    out
}

pub const HEAD: usize = 3;
/// In place of the number of a device: the hands come, over this part of the edge if it is a number.
pub const GO: u8 = 0xff;
/// They have gone.
pub const END: u8 = 0xfe;

pub fn go(part: Option<f32>) -> Vec<u8> {
    encode(GO, &[InputEvent::new(0, 0, part.unwrap_or(f32::NAN).to_bits() as i32)])
}

pub fn end() -> Vec<u8> {
    encode(END, &[])
}

/// Adds the way of a mouse to the one before, if both are nothing else: the pointer goes as far, with
/// fewer words. Returns whether it did.
pub fn join(before: &mut [u8], next: &[u8]) -> bool {
    let way = |bytes: &[u8]| {
        let plain = bytes.len() > HEAD && bytes[0] < END && decode(&bytes[HEAD..]).all(|(kind, code, _)| EventType(kind) == EventType::RELATIVE && code < 2);
        plain.then(|| decode(&bytes[HEAD..]).map(|(_, code, _)| code).collect::<Vec<_>>())
    };
    if before.first() != next.first() || way(before).is_none_or(|codes| way(next) != Some(codes)) {
        return false;
    }
    for (one, two) in before[HEAD..].chunks_exact_mut(EVENT).zip(next[HEAD..].chunks_exact(EVENT)) {
        let value = |b: &[u8]| i32::from_be_bytes([b[4], b[5], b[6], b[7]]);
        let sum = value(one).saturating_add(value(two));
        one[4..].copy_from_slice(&sum.to_be_bytes());
    }
    true
}

/// Whether something is moved with these, and not only pressed.
pub fn moves(bytes: &[u8]) -> bool {
    decode(bytes).any(|(kind, ..)| matches!(EventType(kind), EventType::RELATIVE | EventType::ABSOLUTE))
}

/// While something is carried, its button is no button for the programs: it only lets go of it.
/// What is falling does not move any more. Returns the rest, and whether the button was let go.
pub fn carried(bytes: &[u8], falls: bool) -> (Vec<u8>, bool) {
    let mut let_go = false;
    let moves = |kind: u16, code: u16| match EventType(kind) {
        EventType::RELATIVE => true,
        EventType::ABSOLUTE => [0, 1, PLACE[0].0, PLACE[1].0].contains(&code),
        _ => false,
    };
    let mut rest = Vec::with_capacity(bytes.len());
    for event in bytes.chunks_exact(EVENT) {
        for (kind, code, value) in decode(event) {
            if kind == KEYS && code == BTN_LEFT {
                let_go |= value == 0;
            } else if !falls || !moves(kind, code) {
                rest.extend_from_slice(event);
            }
        }
    }
    (rest, let_go)
}

/// What was told with `go`.
pub fn part_of(bytes: &[u8]) -> Option<f32> {
    let (.., part) = decode(bytes).next()?;
    Some(f32::from_bits(part as u32)).filter(|p| p.is_finite()).map(|p| p.clamp(0.0, 1.0))
}

/// How many bytes come after this head.
pub fn rest_of(head: [u8; HEAD]) -> usize {
    usize::from(u16::from_be_bytes([head[1], head[2]])) * EVENT
}

fn decode(bytes: &[u8]) -> impl Iterator<Item = (u16, u16, i32)> {
    bytes.chunks_exact(EVENT).map(|b| (u16::from_be_bytes([b[0], b[1]]), u16::from_be_bytes([b[2], b[3]]), i32::from_be_bytes([b[4], b[5], b[6], b[7]])))
}

/// A device that is like one of another computer.
struct Copy {
    device: VirtualDevice,
    shape: Shape,
    held: BTreeSet<u16>,
    slot: i32,
    fingers: BTreeSet<i32>,
}

impl Copy {
    fn new(shape: &Shape) -> Result<Self> {
        let set = |codes: &[u16], most: u16| codes.iter().copied().filter(|c| *c <= most).collect::<Vec<_>>();
        let keys: AttributeSet<KeyCode> = set(&shape.keys, 0x2ff).into_iter().filter(|k| *k != KeyCode::KEY_POWER.0).map(KeyCode).collect();
        let ways: AttributeSet<RelativeAxisCode> = set(&shape.ways, 0x0f).into_iter().map(RelativeAxisCode).collect();
        let marks: AttributeSet<PropType> = set(&shape.marks, 0x1f).into_iter().map(PropType).collect();
        let notes: AttributeSet<MiscCode> = set(&shape.notes, 0x07).into_iter().map(MiscCode).collect();
        let name = shape.copy_name();
        let [bus, vendor, product, version] = shape.id;
        let mut builder = VirtualDevice::builder()
            .context("this computer lets nobody make devices: log in again after the update, or restart it")?
            .name(&name)
            .input_id(InputId::new(BusType(bus), vendor, product, version))
            .with_keys(&keys)?
            .with_relative_axes(&ways)?
            .with_properties(&marks)?
            .with_msc(&notes)?;
        for (code, [low, high, fuzz, flat, resolution]) in shape.axes.iter().filter(|(c, _)| *c < 0x40) {
            ensure!(low <= high, "a device with wrong axes");
            let start = if *code == TRACK { -1 } else { 0 };
            builder = builder.with_absolute_axis(&UinputAbsSetup::new(AbsoluteAxisCode(*code), AbsInfo::new(start, *low, *high, *fuzz, *flat, *resolution)))?;
        }
        Ok(Self { device: builder.build()?, shape: shape.clone(), held: BTreeSet::new(), slot: 0, fingers: BTreeSet::new() })
    }

    fn play(&mut self, bytes: &[u8]) -> io::Result<()> {
        let mut events = Vec::new();
        for (kind, code, value) in decode(bytes) {
            match (EventType(kind), code) {
                (EventType::KEY, _) if value == 0 => {
                    self.held.remove(&code);
                }
                (EventType::KEY, _) => {
                    self.held.insert(code);
                }
                (EventType::ABSOLUTE, SLOT) => self.slot = value,
                (EventType::ABSOLUTE, TRACK) if value < 0 => {
                    self.fingers.remove(&self.slot);
                }
                (EventType::ABSOLUTE, TRACK) => {
                    self.fingers.insert(self.slot);
                }
                (EventType::ABSOLUTE | EventType::RELATIVE | EventType::MISC, _) => {}
                _ => continue,
            }
            events.push(InputEvent::new(kind, code, value));
        }
        self.device.emit(&events)
    }

    /// Nothing stays pressed when the hands have gone.
    fn let_go(&mut self) {
        let mut events = Vec::new();
        for slot in std::mem::take(&mut self.fingers) {
            events.push(InputEvent::new(AXES, SLOT, slot));
            events.push(InputEvent::new(AXES, TRACK, -1));
        }
        let held = std::mem::take(&mut self.held);
        // The tip leaves the glass before the pen does.
        let (touch, rest): (Vec<u16>, Vec<u16>) = held.into_iter().partition(|k| *k == BTN_TOUCH);
        events.extend(touch.into_iter().chain(rest).map(|key| InputEvent::new(KEYS, key, 0)));
        if !events.is_empty() {
            let _ = self.device.emit(&events);
        }
    }
}

/// The copies of the devices of one computer. They stay for the next time.
pub struct Copies(Vec<Copy>);

impl Copies {
    pub fn new(shapes: &[Shape]) -> Result<Self> {
        ensure!(!shapes.is_empty() && shapes.len() <= MOST, "a wrong number of devices");
        Ok(Self(shapes.iter().map(Copy::new).collect::<Result<_>>()?))
    }

    pub fn are(&self, shapes: &[Shape]) -> bool {
        self.0.iter().map(|c| &c.shape).eq(shapes)
    }

    pub fn play(&mut self, device: u8, events: &[u8]) -> Result<()> {
        self.0.get_mut(usize::from(device)).context("there is no such device")?.play(events)?;
        Ok(())
    }

    pub fn let_go(&mut self) {
        self.0.iter_mut().for_each(Copy::let_go);
    }

    /// The pens and the touchscreens, by the names that Hyprland gives them.
    pub fn glasses(&self) -> Vec<String> {
        self.0.iter().filter(|c| c.shape.is_pen() || c.shape.is_touch()).map(|c| c.shape.compositor_name()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4
    }

    #[test]
    fn a_circle_stays_a_circle() {
        // A screen that is wider than the glass uses all of its width.
        let wide = Fit::new(16.0 / 9.0, 32.0 / 9.0, 0);
        assert!(near(wide.part, [1.0, 0.5]));
        assert!(near(wide.place([0.5, 0.5]), [0.5, 0.5]));
        assert!(near(wide.place([1.0, 0.75]), [1.0, 1.0]));
        assert!(near(wide.place([0.0, 0.0]), [0.0, 0.0]));
        assert!(near(Fit::new(1.6, 1.6, 0).part, [1.0, 1.0]));
    }

    #[test]
    fn a_turned_glass_is_seen_upright() {
        let half = Fit::new(1.6, 1.6, 2);
        assert!(near(half.place([0.1, 0.2]), [0.9, 0.8]));
        assert_eq!(half.tilt([10, -5]), [-10, 5]);
        let quarter = Fit::new(2.0, 0.5, 1);
        assert!(near(quarter.part, [1.0, 1.0]));
        assert!(near(quarter.place([0.0, 0.0]), [1.0, 0.0]));
    }

    fn touch() -> Touch {
        Touch { ends: [[0, 1000, 0, 0, 10]; 2], slot: 0, fingers: BTreeMap::new() }
    }

    fn told(events: &[(u16, i32)]) -> Vec<InputEvent> {
        events.iter().map(|(code, value)| InputEvent::new(AXES, *code, *value)).collect()
    }

    fn plain(events: Vec<InputEvent>) -> Vec<(u16, i32)> {
        events.iter().map(|e| (e.code(), e.value())).collect()
    }

    #[test]
    fn fingers_turn_with_the_screen() {
        let [x, y] = PLACE.map(|p| p.0);
        let (mut touch, quarter) = (touch(), Fit { turn: 1, part: [1.0, 1.0] });
        let down = touch.translate(&told(&[(TRACK, 5), (x, 200), (y, 300), (SLOT, 1), (TRACK, 6), (x, 0), (y, 900)]), quarter);
        assert_eq!(plain(down), [(SLOT, 0), (TRACK, 5), (x, 700), (y, 200), (SLOT, 1), (TRACK, 6), (x, 100), (y, 0)]);
        // One axis of the glass moves the other one of the screen.
        assert_eq!(plain(touch.translate(&told(&[(x, 250)]), quarter)), [(SLOT, 1), (x, 100), (y, 250)]);
        assert_eq!(plain(touch.translate(&told(&[(TRACK, -1)]), quarter)), [(SLOT, 1), (TRACK, -1)]);
    }

    #[test]
    fn a_finger_on_the_button_stays_here() {
        let [x, y] = PLACE.map(|p| p.0);
        let (mut touch, fit) = (touch(), Fit { turn: 0, part: [1.0, 1.0] });
        assert!(touch.translate(&told(&[(TRACK, 5), (x, 500), (y, 80)]), fit).is_empty());
        assert!(touch.stops().is_some());
        assert!(touch.translate(&told(&[(y, 500)]), fit).is_empty(), "also when it slips away");
        assert!(touch.stops().is_none());
        assert!(touch.translate(&told(&[(TRACK, -1)]), fit).is_empty());
        // With another finger on the glass it is a gesture.
        touch.translate(&told(&[(TRACK, 6), (x, 100), (y, 500)]), fit);
        assert!(!touch.translate(&told(&[(SLOT, 1), (TRACK, 7), (x, 500), (y, 80)]), fit).is_empty());
        assert!(touch.stops().is_none());
    }

    #[test]
    fn a_finger_from_before_is_nobodys() {
        assert!(touch().translate(&told(&[(PLACE[0].0, 500)]), Fit { turn: 0, part: [1.0, 1.0] }).is_empty());
    }

    #[test]
    fn events_go_through_as_they_are() {
        let events = [InputEvent::new(2, 0, -7), InputEvent::new(1, 272, 1)];
        let bytes = encode(3, &events);
        assert_eq!(bytes[0], 3);
        assert_eq!(rest_of([bytes[0], bytes[1], bytes[2]]), bytes.len() - HEAD);
        assert_eq!(decode(&bytes[HEAD..]).collect::<Vec<_>>(), [(2, 0, -7), (1, 272, 1)]);
    }

    #[test]
    fn the_button_of_a_load_only_lets_it_go() {
        let bytes = |events: &[InputEvent]| encode(0, events)[HEAD..].to_vec();
        let (moved, key) = (InputEvent::new(2, 0, 5), InputEvent::new(1, 30, 1));
        let [down, up] = [1, 0].map(|v| InputEvent::new(1, BTN_LEFT, v));
        assert_eq!(carried(&bytes(&[moved, down]), false), (bytes(&[moved]), false));
        assert_eq!(carried(&bytes(&[up, moved]), false), (bytes(&[moved]), true));
        assert_eq!(carried(&bytes(&[moved, key]), true), (bytes(&[key]), false));
    }

    #[test]
    fn the_ways_of_a_mouse_are_added() {
        let of = |device: u8, events: &[(u16, u16, i32)]| encode(device, &events.iter().map(|(k, c, v)| InputEvent::new(*k, *c, *v)).collect::<Vec<_>>());
        let mut way = of(1, &[(2, 0, 5), (2, 1, -2)]);
        assert!(join(&mut way, &of(1, &[(2, 0, 3), (2, 1, -4)])));
        assert_eq!(way, of(1, &[(2, 0, 8), (2, 1, -6)]));
        // Another device, a way in one direction only, a button and the wheel are words of their own.
        for next in [of(2, &[(2, 0, 3), (2, 1, 1)]), of(1, &[(2, 0, 3)]), of(1, &[(1, 272, 1)]), of(1, &[(2, 8, 1)]), end()] {
            assert!(!join(&mut way, &next));
        }
        assert!(!join(&mut end(), &end()));
        assert_eq!(way, of(1, &[(2, 0, 8), (2, 1, -6)]));
    }

    #[test]
    fn the_edge_is_told_with_the_hands() {
        for part in [Some(0.25), None] {
            let bytes = go(part);
            assert_eq!((bytes[0], rest_of([bytes[0], bytes[1], bytes[2]])), (GO, bytes.len() - HEAD));
            assert_eq!(part_of(&bytes[HEAD..]), part);
        }
        assert_eq!(end().len(), HEAD);
    }

    #[test]
    fn only_all_three_keys_call_home() {
        let held = |keys: &[KeyCode]| calls_home(&keys.iter().map(|k| k.0).collect());
        assert!(held(&[KeyCode::KEY_ESC, KeyCode::KEY_LEFTCTRL, KeyCode::KEY_RIGHTALT]));
        assert!(!held(&[KeyCode::KEY_ESC, KeyCode::KEY_LEFTCTRL]));
        assert!(!held(&[KeyCode::KEY_LEFTALT, KeyCode::KEY_LEFTCTRL]));
    }

    /// Makes copies of the keyboards, the mice and the pens that are here for some seconds, and takes nothing.
    #[test]
    #[ignore = "needs devices and the right to make them"]
    fn the_devices_here_can_be_copied() {
        let mut shapes: Vec<Shape> = [false, true].into_iter().filter_map(|pen| sources(pen).ok()).flatten().map(|s| s.shape).collect();
        shapes.dedup();
        let copies = Copies::new(&shapes).unwrap();
        assert!(copies.are(&shapes));
        std::thread::sleep(Duration::from_secs(4));
    }

    /// Opens the devices and takes nothing.
    #[test]
    #[ignore = "tells how long it takes to find the devices"]
    fn the_devices_are_found() {
        for _ in 0..4 {
            let since = Instant::now();
            let all: Vec<_> = evdev::enumerate().collect();
            let opened = since.elapsed();
            let count = all.len();
            drop(all);
            let closed = since.elapsed() - opened;
            let since = Instant::now();
            let found = sources(false).unwrap();
            println!("{count} opened in {opened:?}, closed in {closed:?}; {} found in {:?}", found.len(), since.elapsed());
        }
    }

    #[test]
    fn a_name_can_not_say_anything_to_the_compositor() {
        let shape = Shape { name: "Pen\" }) os.exit()--".into(), id: [3, 1, 2, 3], keys: vec![], ways: vec![], axes: vec![], marks: vec![], notes: vec![] };
        assert_eq!(shape.compositor_name(), "chili-link-pen--osexit--");
    }
}
