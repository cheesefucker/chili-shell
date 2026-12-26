//! The hands on another computer. The keyboards, the mice and the pen are taken from the
//! compositor here, and the other computer makes devices of the same kind, so a touchpad stays a
//! touchpad there, with its gestures, and a pen keeps its pressure and tilt. The kernel gives
//! everything back by itself if the shell falls.

use std::{
    collections::{BTreeSet, HashSet},
    io::{self, Read},
    os::{fd::AsRawFd, unix::net::UnixStream},
    time::{Duration, Instant},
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
/// A device tells this about one event.
const EVENT: usize = 8;

const BTN_TOUCH: u16 = KeyCode::BTN_TOUCH.0;
const SLOT: u16 = AbsoluteAxisCode::ABS_MT_SLOT.0;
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

    fn is_mouse(&self) -> bool {
        let mouse = self.ways.contains(&RelativeAxisCode::REL_X.0) && self.keys.contains(&KeyCode::BTN_LEFT.0);
        let pad = self.keys.contains(&KeyCode::BTN_TOOL_FINGER.0) && !self.marks.contains(&PropType::DIRECT.0);
        !self.is_pen() && (mouse || pad)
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

    /// From a place on the glass as it was built to the one on the screen, both from 0 to 1.
    fn place(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let seen = match self.turn % 4 {
            1 => [1.0 - y, x],
            2 => [1.0 - x, 1.0 - y],
            3 => [y, 1.0 - x],
            _ => [x, y],
        };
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

pub struct Source {
    device: Device,
    pub shape: Shape,
    place: Option<Pair>,
    tilt: Option<Pair>,
}

impl Source {
    fn new(device: Device) -> Result<Self> {
        let shape = Shape::of(&device)?;
        let pair = |codes: [AbsoluteAxisCode; 2]| {
            let codes = codes.map(|c| c.0);
            Some(Pair { codes, ends: [shape.axis(codes[0])?, shape.axis(codes[1])?], now: [0; 2] })
        };
        let (place, tilt) = if shape.is_pen() {
            (pair([AbsoluteAxisCode::ABS_X, AbsoluteAxisCode::ABS_Y]), pair([AbsoluteAxisCode::ABS_TILT_X, AbsoluteAxisCode::ABS_TILT_Y]))
        } else {
            (None, None)
        };
        Ok(Self { device, shape, place, tilt })
    }

    /// How much wider the glass of the pen is than tall.
    pub fn glass(&self) -> Option<f32> {
        let long = |e: [i32; 5]| (e[1] - e[0]) as f32 / e[4].max(1) as f32;
        let place = self.place.as_ref()?;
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

    /// The events as they are for the other computer.
    fn translate(&mut self, events: &[InputEvent], fit: Option<Fit>) -> Vec<InputEvent> {
        let Some(fit) = fit.filter(|_| self.place.is_some()) else { return events.to_vec() };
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
            let long = |i: usize| (ends[i][1] - ends[i][0]) as f32;
            let at = fit.place([0, 1].map(|i| (pair.now[i] - ends[i][0]) as f32 / long(i)));
            out.extend([0, 1].map(|i| InputEvent::new(AXES, pair.codes[i], ends[i][0] + (at[i] * long(i)).round() as i32)));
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

/// The devices for the hands, or for the pen with the keys beside it.
pub fn sources(pen: bool) -> Result<Vec<Source>> {
    let mut found = Vec::new();
    for (path, device) in evdev::enumerate() {
        let name = device.name().unwrap_or_default().to_owned();
        if name.starts_with(NAME) || !allowed(&name) {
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
        if shape.is_keyboard() || if pen { shape.is_pen() } else { shape.is_mouse() } {
            source.device.set_nonblocking(true)?;
            found.push(source);
        }
    }
    found.sort_by(|a, b| a.shape.name.cmp(&b.shape.name));
    found.truncate(MOST);
    ensure!(!pen || found.iter().any(|s| s.shape.is_pen()), "there is no pen here");
    ensure!(!found.is_empty(), "no keyboard or mouse can be read: is the user in the group input?");
    Ok(found)
}

pub enum Out {
    /// A batch for the other computer.
    Batch(Vec<u8>),
    /// The hands are back.
    Home,
}

/// The devices belong to the other computer until this is dropped.
pub struct Hold {
    _stop: UnixStream,
}

/// Takes the devices from this computer and tells what they do.
pub fn hold(mut sources: Vec<Source>, fit: Option<Fit>, tell: impl Fn(Out) + Send + 'static) -> Result<Hold> {
    let (stop, mut stopped) = UnixStream::pair()?;
    for source in &mut sources {
        source.let_go();
        // What they did so far was for this computer.
        while source.device.fetch_events().is_ok_and(|events| events.count() > 0) {}
        source.look();
        if let Err(error) = source.device.grab() {
            // Those before it come back with their files.
            return Err(error).with_context(|| format!("{} belongs to somebody else", source.shape.name));
        }
    }
    std::thread::Builder::new().name("chili-steer".into()).spawn(move || {
        if let Err(error) = follow(&mut sources, fit, &mut stopped, &tell) {
            log::warn!("the hands come back: {error:#}");
        }
        for source in &mut sources {
            source.let_go();
            let _ = source.device.ungrab();
        }
        tell(Out::Home);
    })?;
    Ok(Hold { _stop: stop })
}

fn follow(sources: &mut [Source], fit: Option<Fit>, stopped: &mut UnixStream, tell: &impl Fn(Out)) -> Result<()> {
    let mut held: HashSet<u16> = HashSet::new();
    let mut last = Instant::now();
    loop {
        let mut files: Vec<libc::pollfd> = std::iter::once(stopped.as_raw_fd())
            .chain(sources.iter().map(|s| s.device.as_raw_fd()))
            .map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 })
            .collect();
        let wait = REST.saturating_sub(last.elapsed()).as_millis() as i32 + 1;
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
        if last.elapsed() >= REST {
            return Ok(());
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
                tell(Out::Batch(encode(i as u8, &source.translate(group, fit))));
            }
        }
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

    /// The pens, by the names that Hyprland gives them.
    pub fn pens(&self) -> Vec<String> {
        self.0.iter().filter(|c| c.shape.is_pen()).map(|c| c.shape.compositor_name()).collect()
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

    #[test]
    fn events_go_through_as_they_are() {
        let events = [InputEvent::new(2, 0, -7), InputEvent::new(1, 272, 1)];
        let bytes = encode(3, &events);
        assert_eq!(bytes[0], 3);
        assert_eq!(rest_of([bytes[0], bytes[1], bytes[2]]), bytes.len() - HEAD);
        assert_eq!(decode(&bytes[HEAD..]).collect::<Vec<_>>(), [(2, 0, -7), (1, 272, 1)]);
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

    #[test]
    fn a_name_can_not_say_anything_to_the_compositor() {
        let shape = Shape { name: "Pen\" }) os.exit()--".into(), id: [3, 1, 2, 3], keys: vec![], ways: vec![], axes: vec![], marks: vec![], notes: vec![] };
        assert_eq!(shape.compositor_name(), "chili-link-pen--osexit--");
    }
}
