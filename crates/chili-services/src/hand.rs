//! Pens and touchscreens, read from the devices themselves: when a pen is near and which of its
//! buttons is held, and two fingers that rest on the screen. When only the pen may touch the
//! programs, the touchscreen is taken from the compositor, and the fingers are told to the shell.
//! The kernel gives it back by itself if the shell falls.

use std::{
    collections::{BTreeMap, HashMap},
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, RawFd},
        unix::net::UnixStream,
    },
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, mpsc::Sender},
    time::{Duration, Instant},
};

use anyhow::Result;
use evdev::{AbsoluteAxisCode, Device, EventSummary, KeyCode, PropType};
use inotify::{Inotify, WatchMask};

use crate::hub::Hub;

/// Two fingers have to rest this long.
const HOLD: Duration = Duration::from_millis(450);
/// The second finger comes not later than this after the first.
const TOGETHER: Duration = Duration::from_millis(250);
/// Three fingers begin to swipe when each of them has gone this far, in millimetres.
const SWEPT: f32 = 6.0;
/// How far a finger that rests may slip, in millimetres.
const SLIP: f32 = 3.0;
/// How far apart the two fingers are, in millimetres. A palm is closer or wider.
const APART: std::ops::Range<f32> = 8.0..110.0;
/// The way of a pen is told not more often than this.
const OVER: Duration = Duration::from_millis(7);
/// A hand that has just drawn still lies on the screen.
const PALM: Duration = Duration::from_millis(500);

/// A button at the side of a pen, or its other end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    First,
    Second,
    Eraser,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
}

/// Places are parts of the touchscreen as it was built, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Told {
    Button { button: Button, down: bool },
    /// A pen has come near the screen, or has gone.
    Near(bool),
    /// It has moved without touching. Told not more often than it can be shown.
    Over,
    /// Its tip has touched the screen.
    Touch,
    /// A finger that the compositor does not see.
    Finger { id: i32, phase: Phase, at: [f32; 2] },
    /// A finger that came down on the very brim of the glass, at its zero. On a turned screen that is
    /// one step outside, and the compositor gives it to nobody.
    Brim { id: i32, phase: Phase, at: [f32; 2] },
    /// One finger has touched the screen for a moment, since then, and did not slip. Only what the
    /// compositor has seen as well.
    Tap(Instant),
    /// So many fingers rest, one or two, with this point between them.
    Rest { at: [f32; 2], fingers: usize },
    /// Those that rested go on without leaving the screen, and are here now.
    Drag([f32; 2]),
    /// One of them has left it.
    Lift,
    /// Three fingers or more are on the screen, or all of them have left it again.
    Crowd(bool),
    /// Three fingers go together, and are now there between them. They came down around `from`.
    Swipe { phase: Phase, from: [f32; 2], to: [f32; 2] },
}

/// What the shell wants of the hands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Want {
    /// Only the pen touches the programs.
    pub only: bool,
    /// Two resting fingers are told.
    pub rest: bool,
    /// One is told as well.
    pub hold: bool,
    /// Three that go together are told.
    pub swipe: bool,
    /// The way of a pen in the air is told.
    pub trail: bool,
}

type Listener = Box<dyn Fn(Told) + Send + Sync>;

#[derive(Default)]
struct Shared {
    want: Want,
    wake: Option<UnixStream>,
    pens: Vec<String>,
    touch: bool,
    /// Another computer has them now.
    lent: bool,
}

static LISTENER: OnceLock<Listener> = OnceLock::new();
static SHARED: Mutex<Option<Shared>> = Mutex::new(None);

fn shared() -> MutexGuard<'static, Option<Shared>> {
    SHARED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Hears the hands. There is one listener: the shell.
pub fn listen(listener: impl Fn(Told) + Send + Sync + 'static) {
    let _ = LISTENER.set(Box::new(listener));
}

fn tell(told: Told) {
    if let Some(listener) = LISTENER.get() {
        listener(told);
    }
}

pub fn want(want: Want) {
    let mut shared = shared();
    let shared = shared.get_or_insert_default();
    if shared.want != want {
        shared.want = want;
        if let Some(wake) = &mut shared.wake {
            let _ = wake.write_all(&[1]);
        }
    }
}

/// The touchscreen is let go for another computer, or may be taken again.
pub fn lend(lent: bool) {
    let mut shared = shared();
    let shared = shared.get_or_insert_default();
    shared.lent = lent;
    if let Some(wake) = &mut shared.wake {
        let _ = wake.write_all(&[1]);
    }
}

/// The names of the pens that are here.
pub fn pens() -> Vec<String> {
    shared().as_ref().map(|s| s.pens.clone()).unwrap_or_default()
}

/// Whether there is a touchscreen whose fingers are seen.
pub fn touch() -> bool {
    shared().as_ref().is_some_and(|s| s.touch)
}

pub fn spawn(hub: &Arc<Hub>) {
    let near = crate::pen::spawn(hub);
    let hub = hub.clone();
    crate::keep::thread("hand", move || {
        if let Err(error) = follow(&near, &hub) {
            log::error!("the pen and the fingers are not followed: {error:#}");
        }
    });
}

struct Pen {
    device: Device,
    name: String,
    /// It is the pen of a linked computer: it draws here, but no hand lies on this glass.
    far: bool,
    /// Its tip touches the screen.
    down: bool,
    over: Option<Instant>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Contact {
    id: i32,
    at: [f32; 2],
    from: [f32; 2],
    since: Instant,
    /// It was told that it is down.
    told: bool,
    /// It came down on the brim, and the compositor has the touchscreen.
    brim: bool,
    /// It is a palm, or came before the touchscreen was taken.
    dead: bool,
    moved: bool,
}

impl Contact {
    fn says(&self, phase: Phase) -> Told {
        let (id, at) = (self.id, self.at);
        if self.brim { Told::Brim { id, phase, at } } else { Told::Finger { id, phase, at } }
    }
}

struct Panel {
    device: Device,
    name: String,
    /// It is that of a linked computer.
    far: bool,
    grabbed: bool,
    /// The smallest value and the length of each axis.
    axes: [(f32, f32); 2],
    fingers: Fingers,
}

#[derive(Debug, Clone, Copy)]
struct Swept {
    ids: [i32; 3],
    from: [f32; 2],
    to: [f32; 2],
}

/// The fingers on one touchscreen.
struct Fingers {
    /// Its size in millimetres.
    size: [f32; 2],
    slot: i32,
    slots: BTreeMap<i32, Contact>,
    /// Where the last finger of each slot was. The kernel does not tell what did not change, so a
    /// new finger on the same line begins from there.
    places: BTreeMap<i32, [f32; 2]>,
    /// The device says that something touches it.
    touched: bool,
    /// The fingers that lie there have been told to rest, or have gone.
    done: bool,
    /// The finger that is followed after the rest, and how far from it the told point is.
    held: Option<(i32, [f32; 2])>,
    /// The three that swipe.
    swept: Option<Swept>,
    /// It was told that there are three.
    crowd: bool,
}

impl Fingers {
    fn new(size: [f32; 2]) -> Self {
        Self { size, slot: 0, slots: BTreeMap::new(), places: BTreeMap::new(), touched: false, done: false, held: None, swept: None, crowd: false }
    }

    fn idle(&self) -> bool {
        self.slots.is_empty() && !self.touched
    }

    fn far(&self, a: [f32; 2], b: [f32; 2]) -> f32 {
        ((a[0] - b[0]) * self.size[0]).hypot((a[1] - b[1]) * self.size[1])
    }

    /// A finger begins in the slot, or the one that was there is gone.
    fn track(&mut self, id: i32, now: Instant, dead: bool, tell: &mut impl FnMut(Told)) {
        if let Some(old) = self.slots.remove(&self.slot) {
            if old.told {
                tell(old.says(Phase::Up));
            } else if id < 0 && !old.dead && !self.done && self.slots.is_empty() && now - old.since < HOLD && self.far(old.at, old.from) < SLIP {
                tell(Told::Tap(old.since));
            }
        }
        if id < 0 && self.held.take().is_some() {
            tell(Told::Lift);
        }
        if id < 0 {
            self.done = !self.slots.is_empty();
        } else {
            let at = self.places.get(&self.slot).copied().unwrap_or_default();
            let contact = Contact { id, at, from: [f32::NAN; 2], since: now, told: false, brim: false, dead, moved: true };
            self.slots.insert(self.slot, contact);
        }
    }

    fn go(&mut self, axis: usize, part: f32) {
        self.places.entry(self.slot).or_default()[axis] = part;
        if let Some(contact) = self.slots.get_mut(&self.slot) {
            contact.at[axis] = part;
            contact.moved = true;
        }
    }

    /// Everything of one moment has come.
    fn frame(&mut self, grabbed: bool, tell: &mut impl FnMut(Told)) {
        let crowd = !self.slots.is_empty() && (self.crowd || self.slots.values().filter(|c| !c.dead).count() > 2);
        if crowd != self.crowd {
            self.crowd = crowd;
            tell(Told::Crowd(crowd));
        }
        for contact in self.slots.values_mut().filter(|c| c.moved) {
            contact.moved = false;
            if let Some((_, off)) = self.held.filter(|h| h.0 == contact.id) {
                tell(Told::Drag([contact.at[0] + off[0], contact.at[1] + off[1]]));
            }
            if contact.from[0].is_nan() {
                contact.from = contact.at;
                contact.brim = !grabbed && contact.at.contains(&0.0);
            }
            if (grabbed || contact.brim) && !contact.dead {
                let phase = if contact.told { Phase::Move } else { Phase::Down };
                contact.told = true;
                tell(contact.says(phase));
            }
        }
    }

    /// When the two fingers that rest have rested enough, or the only one where that is wanted.
    fn rest_at(&self, one: bool) -> Option<Instant> {
        if self.done || self.slots.len() != 2 && !(one && self.slots.len() == 1) {
            return None;
        }
        let mut both = self.slots.values();
        if self.slots.len() == 1 {
            return both.next().filter(|c| !c.dead && self.far(c.at, c.from) < SLIP).map(|c| c.since + HOLD);
        }
        let (a, b) = (both.next()?, both.next()?);
        let still = |c: &Contact| !c.dead && self.far(c.at, c.from) < SLIP;
        let (first, last) = (a.since.min(b.since), a.since.max(b.since));
        (still(a) && still(b) && last - first < TOGETHER && APART.contains(&self.far(a.at, b.at))).then(|| last + HOLD)
    }

    fn rested(&mut self) -> Option<Told> {
        self.done = true;
        let mut both = self.slots.values();
        let a = both.next()?;
        let b = both.next().unwrap_or(a);
        let at = [(a.at[0] + b.at[0]) / 2.0, (a.at[1] + b.at[1]) / 2.0];
        self.held = Some((a.id, [at[0] - a.at[0], at[1] - a.at[1]]));
        Some(Told::Rest { at, fingers: self.slots.len() })
    }

    /// Three fingers that came together have gone the same way, and go on until one of them leaves
    /// the screen, or nobody wants them.
    fn swiped(&mut self, wanted: bool) -> Option<Told> {
        if let Some(mut swipe) = self.swept {
            let to = self.middle(swipe.ids, |c| c.at).filter(|_| wanted);
            let phase = if to.is_some() { Phase::Move } else { Phase::Up };
            if to == Some(swipe.to) {
                return None;
            }
            swipe.to = to.unwrap_or(swipe.to);
            self.swept = to.map(|_| swipe);
            return Some(Told::Swipe { phase, from: swipe.from, to: swipe.to });
        }
        if !wanted || self.done || self.slots.len() != 3 {
            return None;
        }
        let all: Vec<Contact> = self.slots.values().copied().collect();
        let first = all.iter().map(|c| c.since).min()?;
        let gone = |c: &Contact| [(c.at[0] - c.from[0]) * self.size[0], (c.at[1] - c.from[1]) * self.size[1]];
        let ways = [gone(&all[0]), gone(&all[1]), gone(&all[2])];
        // Fingers that are spread or pinched go different ways.
        let together = |a: [f32; 2], b: [f32; 2]| a[0] * b[0] + a[1] * b[1] > 0.8 * a[0].hypot(a[1]) * b[0].hypot(b[1]);
        let fits = all.iter().all(|c| !c.dead && c.since - first < TOGETHER)
            && ways.iter().all(|w| w[0].hypot(w[1]) >= SWEPT)
            && together(ways[0], ways[1])
            && together(ways[0], ways[2])
            && together(ways[1], ways[2]);
        if !fits {
            return None;
        }
        let ids = [all[0].id, all[1].id, all[2].id];
        let (from, to) = (self.middle(ids, |c| c.from)?, self.middle(ids, |c| c.at)?);
        self.swept = Some(Swept { ids, from, to });
        self.done = true;
        Some(Told::Swipe { phase: Phase::Down, from, to })
    }

    /// The point between three fingers, while all of them are there.
    fn middle(&self, ids: [i32; 3], of: fn(&Contact) -> [f32; 2]) -> Option<[f32; 2]> {
        let mut sum = [0.0; 2];
        for id in ids {
            let at = of(self.slots.values().find(|c| c.id == id)?);
            sum = [sum[0] + at[0], sum[1] + at[1]];
        }
        Some(sum.map(|v| v / 3.0))
    }

    /// Nothing is on the screen, whatever was known before.
    fn clear(&mut self, tell: &mut impl FnMut(Told)) {
        for contact in std::mem::take(&mut self.slots).into_values().filter(|c| c.told) {
            tell(contact.says(Phase::Up));
        }
        self.done = false;
        if self.held.take().is_some() {
            tell(Told::Lift);
        }
        if std::mem::take(&mut self.crowd) {
            tell(Told::Crowd(false));
        }
    }
}

/// What the kernel knows of an axis in each slot.
pub fn slots(device: &Device, code: AbsoluteAxisCode, count: usize) -> Vec<i32> {
    let mut told = vec![0_i32; count + 1];
    told[0] = i32::from(code.0);
    let size = std::mem::size_of_val(told.as_slice());
    // EVIOCGMTSLOTS, which takes the size of what it fills.
    let request = (2_u64 << 30) | ((size as u64) << 16) | (u64::from(b'E') << 8) | 0x0a;
    // SAFETY: the kernel writes no more than the size in the request, and the memory is that long.
    if unsafe { libc::ioctl(device.as_raw_fd(), request as _, told.as_mut_ptr()) } < 0 {
        log::warn!("the fingers cannot be asked for: {}", io::Error::last_os_error());
    }
    told.split_off(1)
}

impl Panel {
    fn open(device: Device, far: bool) -> Option<Self> {
        let axis = |wanted: AbsoluteAxisCode| device.get_absinfo().ok()?.find(|(code, _)| *code == wanted).map(|(_, info)| info);
        let x = axis(AbsoluteAxisCode::ABS_MT_POSITION_X)?;
        let y = axis(AbsoluteAxisCode::ABS_MT_POSITION_Y)?;
        let slot = axis(AbsoluteAxisCode::ABS_MT_SLOT)?;
        let long = [&x, &y].map(|a| ((a.maximum() - a.minimum()) as f32).max(1.0));
        // Without a resolution it is taken for a common laptop.
        let size = if x.resolution() > 0 && y.resolution() > 0 {
            [long[0] / x.resolution() as f32, long[1] / y.resolution() as f32]
        } else {
            [290.0, 290.0 * long[1] / long[0]]
        };
        let axes = [(x.minimum() as f32, long[0]), (y.minimum() as f32, long[1])];
        let mut fingers = Fingers::new(size);
        fingers.slot = slot.value();
        let count = slot.maximum().clamp(0, 63) as usize + 1;
        let places = [AbsoluteAxisCode::ABS_MT_POSITION_X, AbsoluteAxisCode::ABS_MT_POSITION_Y].map(|code| slots(&device, code, count));
        for (index, (x, y)) in places[0].iter().zip(&places[1]).enumerate() {
            fingers.places.insert(index as i32, [(*x as f32 - axes[0].0) / axes[0].1, (*y as f32 - axes[1].0) / axes[1].1]);
        }
        fingers.touched = device.get_key_state().is_ok_and(|keys| keys.contains(KeyCode::BTN_TOUCH));
        let name = device.name().unwrap_or("unnamed").to_owned();
        Some(Self { device, name, far, grabbed: false, axes, fingers })
    }

    /// Takes the touchscreen from the compositor or gives it back, while nothing touches it: a
    /// finger that lies there would stay down for the programs.
    fn settle(&mut self, only: bool) {
        if self.grabbed == only || !self.fingers.idle() {
            return;
        }
        let done = if only { self.device.grab() } else { self.device.ungrab() };
        match done {
            Ok(()) => log::info!("{}: {}", self.name, if only { "only for the shell" } else { "for everything" }),
            Err(error) => log::warn!("{} cannot be taken: {error}", self.name),
        }
        self.grabbed = only;
    }

    fn read(&mut self, palm: bool) -> io::Result<()> {
        let now = Instant::now();
        let events: Vec<EventSummary> = match self.device.fetch_events() {
            Ok(events) => events.map(|e| e.destructure()).collect(),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(()),
            Err(error) => return Err(error),
        };
        for event in events {
            match event {
                EventSummary::AbsoluteAxis(_, AbsoluteAxisCode::ABS_MT_SLOT, slot) => self.fingers.slot = slot,
                EventSummary::AbsoluteAxis(_, AbsoluteAxisCode::ABS_MT_TRACKING_ID, id) => self.fingers.track(id, now, palm, &mut tell),
                EventSummary::AbsoluteAxis(_, AbsoluteAxisCode::ABS_MT_POSITION_X, x) => {
                    self.fingers.go(0, (x as f32 - self.axes[0].0) / self.axes[0].1);
                }
                EventSummary::AbsoluteAxis(_, AbsoluteAxisCode::ABS_MT_POSITION_Y, y) => {
                    self.fingers.go(1, (y as f32 - self.axes[1].0) / self.axes[1].1);
                }
                EventSummary::Key(_, KeyCode::BTN_TOUCH, down) => {
                    self.fingers.touched = down != 0;
                    if down == 0 {
                        self.fingers.clear(&mut tell);
                    }
                }
                EventSummary::Synchronization(..) => self.fingers.frame(self.grabbed, &mut tell),
                _ => {}
            }
        }
        Ok(())
    }
}

/// Keeps the pen of a test from the compositor of whoever sits here.
#[cfg(debug_assertions)]
fn kept(mut device: Device, far: bool) -> Option<Device> {
    if far && std::env::var_os("CHILI_STEER_KEEP").is_some() {
        device.grab().ok()?;
    }
    Some(device)
}

/// The devices by their files.
#[derive(Default)]
struct Devices {
    pens: HashMap<PathBuf, Pen>,
    panels: HashMap<PathBuf, Panel>,
}

impl Devices {
    /// Finds those that came. What has gone fails when it is read.
    fn find(&mut self, hub: &Hub) {
        for (path, device) in evdev::enumerate() {
            if self.pens.contains_key(&path) || self.panels.contains_key(&path) || device.set_nonblocking(true).is_err() {
                continue;
            }
            let name = device.name().unwrap_or("unnamed").to_owned();
            let far = name.starts_with(crate::link::steer::NAME);
            let pen = device.supported_keys().is_some_and(|keys| keys.contains(KeyCode::BTN_TOOL_PEN));
            if !pen && !device.properties().contains(PropType::DIRECT) {
                continue;
            }
            #[cfg(debug_assertions)]
            let device = match kept(device, far) {
                Some(device) => device,
                None => continue,
            };
            if pen {
                log::info!("pen: {name} ({})", path.display());
                self.pens.insert(path, Pen { device, name, far, down: false, over: None });
            } else if let Some(panel) = Panel::open(device, far) {
                log::info!("touchscreen: {name} ({})", path.display());
                self.panels.insert(path, panel);
            }
        }
        self.report(hub);
    }

    fn report(&self, hub: &Hub) {
        hub.set_touch(!self.panels.is_empty());
        let mut shared = shared();
        let shared = shared.get_or_insert_default();
        shared.pens = self.pens.values().filter(|p| !p.far).map(|p| p.name.clone()).collect();
        shared.touch = self.panels.values().any(|p| !p.far);
    }
}

fn follow(near: &Sender<bool>, hub: &Hub) -> Result<()> {
    let (ours, mut woken) = UnixStream::pair()?;
    ours.set_nonblocking(true)?;
    woken.set_nonblocking(true)?;
    shared().get_or_insert_default().wake = Some(ours);
    let mut inotify = Inotify::init()?;
    // The rights to a new device come a little after it.
    inotify.watches().add("/dev/input", WatchMask::CREATE | WatchMask::ATTRIB)?;
    let mut devices = Devices::default();
    devices.find(hub);
    let mut buffer = [0; 4096];
    // The pens of this computer, and those of another one: a hand lies on the glass of its own pen.
    let mut close = [false; 2];
    let mut left: [Option<Instant>; 2] = [None; 2];
    loop {
        let (want, lent) = shared().as_ref().map(|s| (s.want, s.lent)).unwrap_or_default();
        // Without a pen the fingers are all there is.
        let only = want.only && !lent && devices.pens.values().any(|p| !p.far);
        for panel in devices.panels.values_mut() {
            panel.settle(only && !panel.far);
        }
        let palm = [0, 1].map(|i| close[i] || left[i].is_some_and(|at| at.elapsed() < PALM));
        let rest = devices.panels.values().filter(|p| want.rest && !palm[usize::from(p.far)]).filter_map(|p| p.fingers.rest_at(want.hold)).min();
        let mut files: Vec<libc::pollfd> = [woken.as_raw_fd(), inotify.as_raw_fd()]
            .into_iter()
            .chain(devices.pens.values().map(|p| p.device.as_raw_fd()))
            .chain(devices.panels.values().map(|p| p.device.as_raw_fd()))
            .map(|fd: RawFd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 })
            .collect();
        let wait = rest.map_or(-1, |at| at.saturating_duration_since(Instant::now()).as_millis() as i32 + 1);
        // SAFETY: the array lives through the call, and the files are open.
        if unsafe { libc::poll(files.as_mut_ptr(), files.len() as libc::nfds_t, wait) } < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error.into());
        }
        let ready = |fd: RawFd| files.iter().any(|f| f.fd == fd && f.revents != 0);
        if ready(woken.as_raw_fd()) {
            let _ = woken.read(&mut buffer);
        }
        let mut lost = Vec::new();
        for (path, pen) in &mut devices.pens {
            if !ready(pen.device.as_raw_fd()) {
                continue;
            }
            match read_pen(pen, near, want.trail) {
                Ok(Some(now)) => {
                    tell(Told::Near(now));
                    let glass = usize::from(pen.far);
                    left[glass] = (close[glass] && !now).then(Instant::now);
                    close[glass] = now;
                }
                Ok(None) => {}
                Err(error) => {
                    log::info!("the pen {} is gone: {error}", pen.name);
                    tell(Told::Near(false));
                    close[usize::from(pen.far)] = false;
                    lost.push(path.clone());
                }
            }
        }
        let palms = [0, 1].map(|i| close[i] || left[i].is_some_and(|at| at.elapsed() < PALM));
        for (path, panel) in &mut devices.panels {
            let palm = palms[usize::from(panel.far)];
            if ready(panel.device.as_raw_fd())
                && let Err(error) = panel.read(palm)
            {
                log::info!("the touchscreen {} is gone: {error}", panel.name);
                panel.fingers.clear(&mut tell);
                lost.push(path.clone());
            }
            if let Some(told) = panel.fingers.swiped(want.swipe && !palm) {
                tell(told);
            }
            if want.rest
                && !palm
                && panel.fingers.rest_at(want.hold).is_some_and(|at| at <= Instant::now())
                && let Some(told) = panel.fingers.rested()
            {
                tell(told);
            }
        }
        for path in lost {
            devices.pens.remove(&path);
            devices.panels.remove(&path);
            devices.report(hub);
        }
        if ready(inotify.as_raw_fd()) {
            let _ = inotify.read_events(&mut buffer).map(Iterator::count);
            devices.find(hub);
        }
    }
}

/// Tells the buttons; returns whether the pen has come near, or has gone.
fn read_pen(pen: &mut Pen, near: &Sender<bool>, trail: bool) -> io::Result<Option<bool>> {
    let mut close = None;
    let events = match pen.device.fetch_events() {
        Ok(events) => events,
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut moved = false;
    for event in events {
        let (key, value) = match event.destructure() {
            EventSummary::Key(_, key, value) => (key, value),
            EventSummary::AbsoluteAxis(_, AbsoluteAxisCode::ABS_X | AbsoluteAxisCode::ABS_Y, _) => {
                moved = true;
                continue;
            }
            _ => continue,
        };
        let down = value != 0;
        if matches!(key, KeyCode::BTN_TOOL_PEN | KeyCode::BTN_TOOL_RUBBER) {
            close = Some(down);
            let _ = near.send(down);
        }
        if key == KeyCode::BTN_TOUCH {
            pen.down = down;
            if down {
                tell(Told::Touch);
            }
        }
        let button = match key {
            KeyCode::BTN_STYLUS => Button::First,
            KeyCode::BTN_STYLUS2 => Button::Second,
            KeyCode::BTN_TOOL_RUBBER => Button::Eraser,
            _ => continue,
        };
        tell(Told::Button { button, down });
    }
    if trail && moved && !pen.down && close != Some(false) && pen.over.is_none_or(|at| at.elapsed() >= OVER) {
        pen.over = Some(Instant::now());
        tell(Told::Over);
    }
    Ok(close)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn down(fingers: &mut Fingers, slot: i32, id: i32, at: [f32; 2], now: Instant, told: &mut Vec<Told>) {
        fingers.slot = slot;
        fingers.track(id, now, false, &mut |t| told.push(t));
        fingers.go(0, at[0]);
        fingers.go(1, at[1]);
        fingers.frame(true, &mut |t| told.push(t));
    }

    #[test]
    fn two_fingers_rest_until_one_moves() {
        let mut fingers = Fingers::new([300.0, 170.0]);
        let (now, mut told) = (Instant::now(), Vec::new());
        down(&mut fingers, 0, 1, [0.5, 0.5], now, &mut told);
        assert_eq!(fingers.rest_at(false), None);
        down(&mut fingers, 1, 2, [0.6, 0.5], now, &mut told);
        assert_eq!(fingers.rest_at(false), Some(now + HOLD));
        fingers.go(0, 0.7);
        assert_eq!(fingers.rest_at(false), None);
        fingers.go(0, 0.6);
        assert!(matches!(fingers.rested(), Some(Told::Rest { at, fingers: 2 }) if (at[0] - 0.55).abs() < 1e-4));
        assert_eq!(fingers.rest_at(false), None, "told once");
    }

    #[test]
    fn what_rested_is_followed_until_it_leaves() {
        let mut fingers = Fingers::new([300.0, 170.0]);
        let (now, mut told) = (Instant::now(), Vec::new());
        down(&mut fingers, 0, 1, [0.5, 0.5], now, &mut told);
        assert_eq!(fingers.rest_at(false), None);
        assert_eq!(fingers.rest_at(true), Some(now + HOLD));
        assert_eq!(fingers.rested(), Some(Told::Rest { at: [0.5, 0.5], fingers: 1 }));
        told.clear();
        fingers.go(0, 0.75);
        fingers.frame(false, &mut |t| told.push(t));
        fingers.track(-1, now, false, &mut |t| told.push(t));
        assert_eq!(told.first(), Some(&Told::Drag([0.75, 0.5])));
        assert_eq!(told.last(), Some(&Told::Lift));
    }

    #[test]
    fn three_fingers_are_a_crowd_until_all_leave() {
        let mut all = Fingers::new([290.0, 165.0]);
        let (now, mut told) = (Instant::now(), Vec::new());
        for slot in 0..3 {
            assert!(told.is_empty());
            all.slot = slot;
            all.track(slot + 1, now, false, &mut |t| told.push(t));
            all.go(0, 0.3 + slot as f32 * 0.1);
            all.go(1, 0.5);
            all.frame(false, &mut |t| told.push(t));
        }
        assert_eq!(told, [Told::Crowd(true)]);
        for slot in 0..3 {
            assert_eq!(told.len(), 1);
            all.slot = slot;
            all.track(-1, now, false, &mut |_| {});
            all.frame(false, &mut |t| told.push(t));
        }
        all.clear(&mut |t| told.push(t));
        assert_eq!(told, [Told::Crowd(true), Told::Crowd(false)]);
    }

    #[test]
    fn a_tap_is_one_finger_that_does_not_slip() {
        let begin = Instant::now();
        let tapped = |fingers: i32, slip: f32, ms: u64| {
            let mut all = Fingers::new([290.0, 165.0]);
            let mut told = Vec::new();
            for slot in 0..fingers {
                all.slot = slot;
                all.track(slot + 1, begin, false, &mut |t| told.push(t));
                all.go(0, 0.3 + slot as f32 * 0.1);
                all.go(1, 0.5);
                all.frame(false, &mut |t| told.push(t));
            }
            for slot in 0..fingers {
                all.slot = slot;
                all.go(0, 0.3 + slot as f32 * 0.1 + slip);
                all.track(-1, begin + Duration::from_millis(ms), false, &mut |t| told.push(t));
            }
            told.contains(&Told::Tap(begin))
        };
        assert!(tapped(1, 0.0, 80));
        assert!(!tapped(1, 0.1, 80), "a swipe");
        assert!(!tapped(1, 0.0, 600), "a rest");
        assert!(!tapped(2, 0.0, 80));
    }

    #[test]
    fn a_finger_from_the_brim_is_told() {
        let mut fingers = Fingers::new([290.0, 165.0]);
        let (now, mut told) = (Instant::now(), Vec::new());
        let mut go = |fingers: &mut Fingers, slot: i32, id: i32, y: f32| {
            fingers.slot = slot;
            if !fingers.slots.contains_key(&slot) {
                fingers.track(id, now, false, &mut |t| told.push(t));
                fingers.go(0, 0.5);
            }
            fingers.go(1, y);
            fingers.frame(false, &mut |t| told.push(t));
        };
        go(&mut fingers, 0, 1, 0.0);
        go(&mut fingers, 0, 1, 0.1);
        go(&mut fingers, 1, 2, 0.01);
        fingers.clear(&mut |t| told.push(t));
        let brim = |phase, y| Told::Brim { id: 1, phase, at: [0.5, y] };
        assert_eq!(told, [brim(Phase::Down, 0.0), brim(Phase::Move, 0.1), brim(Phase::Up, 0.1)]);
    }

    #[test]
    fn three_fingers_that_go_together_swipe_until_one_leaves() {
        let mut fingers = Fingers::new([300.0, 170.0]);
        let (now, mut told) = (Instant::now(), Vec::new());
        for slot in 0..3 {
            down(&mut fingers, slot, slot + 1, [0.4 + slot as f32 * 0.1, 0.5], now, &mut told);
        }
        let go = |fingers: &mut Fingers, far: [f32; 3]| {
            for slot in 0..3 {
                fingers.slot = slot;
                fingers.go(0, 0.4 + slot as f32 * 0.1 + far[slot as usize]);
            }
        };
        go(&mut fingers, [0.02; 3]);
        assert_eq!(fingers.swiped(true), None, "too near");
        go(&mut fingers, [-0.06, 0.06, 0.06]);
        assert_eq!(fingers.swiped(true), None, "a spread");
        go(&mut fingers, [-0.06; 3]);
        assert_eq!(fingers.swiped(false), None, "nobody wants it");
        let way = |told: Option<Told>| match told {
            Some(Told::Swipe { phase, from, to }) => Some((phase, ((to[0] - from[0]) * 100.0).round())),
            _ => None,
        };
        assert_eq!(way(fingers.swiped(true)), Some((Phase::Down, -6.0)));
        assert_eq!(fingers.swiped(true), None, "it stands");
        go(&mut fingers, [-0.2; 3]);
        assert_eq!(way(fingers.swiped(true)), Some((Phase::Move, -20.0)));
        fingers.slot = 1;
        fingers.track(-1, now, false, &mut |t| told.push(t));
        assert_eq!(way(fingers.swiped(true)), Some((Phase::Up, -20.0)), "one has left");
        down(&mut fingers, 1, 9, [0.5, 0.5], now, &mut told);
        assert_eq!(fingers.swiped(true), None, "the others have to leave first");
    }

    #[test]
    fn three_fingers_and_late_ones_do_not_rest() {
        let mut fingers = Fingers::new([300.0, 170.0]);
        let (now, mut told) = (Instant::now(), Vec::new());
        down(&mut fingers, 0, 1, [0.5, 0.5], now, &mut told);
        down(&mut fingers, 1, 2, [0.6, 0.5], now + TOGETHER * 2, &mut told);
        assert_eq!(fingers.rest_at(false), None);
        down(&mut fingers, 1, 3, [0.6, 0.5], now, &mut told);
        down(&mut fingers, 2, 4, [0.7, 0.5], now, &mut told);
        assert_eq!(fingers.rest_at(false), None);
    }

    #[test]
    fn a_finger_on_the_line_of_the_last_one_is_not_lost() {
        let mut fingers = Fingers::new([300.0, 170.0]);
        let mut told = Vec::new();
        down(&mut fingers, 0, 1, [0.1, 0.2], Instant::now(), &mut told);
        fingers.track(-1, Instant::now(), false, &mut |t| told.push(t));
        fingers.track(2, Instant::now(), false, &mut |t| told.push(t));
        fingers.go(0, 0.6);
        fingers.frame(true, &mut |t| told.push(t));
        assert_eq!(told.last(), Some(&Told::Finger { id: 2, phase: Phase::Down, at: [0.6, 0.2] }));
    }

    #[test]
    fn a_taken_finger_is_told_from_its_beginning_to_its_end() {
        let mut fingers = Fingers::new([300.0, 170.0]);
        let mut told = Vec::new();
        down(&mut fingers, 0, 7, [0.1, 0.2], Instant::now(), &mut told);
        fingers.go(0, 0.3);
        fingers.frame(true, &mut |t| told.push(t));
        fingers.track(-1, Instant::now(), false, &mut |t| told.push(t));
        let phases: Vec<Phase> = told
            .iter()
            .filter_map(|t| match t {
                Told::Finger { id: 7, phase, .. } => Some(*phase),
                _ => None,
            })
            .collect();
        assert_eq!(phases, [Phase::Down, Phase::Move, Phase::Up]);
        assert!(fingers.idle());
    }
}
