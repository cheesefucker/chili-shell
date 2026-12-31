//! The other computers of the same person: a line to each of them that was paired. Every shell
//! holds a line of its own to the other one and speaks only there, and listens on the other's.

mod book;
mod clips;
mod files;
mod loads;
mod net;
mod pointer;
mod screen;
pub mod steer;
mod wire;

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet, VecDeque},
    net::{IpAddr, SocketAddr},
    path::PathBuf,
    process::Stdio,
    rc::Rc,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use chili_ipc::{
    Event,
    link::{Act, Away, Health, LinkAsk, LinkEvent, Links, Load, Machine, Note, Pairing, Parcel, RIM, Right, Rights, Screen, Side, Sound, Stage, Stream, Thing, Told, View, Watcher},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpSocket, TcpStream},
    process::Command,
    sync::{
        Notify,
        oneshot,
        mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    },
    task::{AbortHandle, JoinSet, LocalSet},
    time::{sleep, timeout},
};

use self::{
    book::Friend,
    clips::Clip,
    net::{Node, Survey},
    steer::{Copies, Fit, Out, Shape},
    wire::{Answer, Hello, PORT, VERSION, Word},
};
use crate::{hub::Hub, hyprland::Shown, stats::Monitor};

pub use self::{
    files::{decode, measure, pick},
    loads::cache as shelf,
};

const REACH: Duration = Duration::from_secs(6);
const GREET: Duration = Duration::from_secs(5);
const PING: Duration = Duration::from_secs(15);
/// Without a word for so long the other one is gone.
const SILENCE: Duration = Duration::from_secs(50);
const RETRY: Duration = Duration::from_secs(5);
const RETRY_MOST: Duration = Duration::from_secs(120);
/// A file that was agreed to begins to come within this time.
const BEGINS: Duration = Duration::from_secs(20);
/// So many files wait to be saved at most.
const PARCELS: usize = 200;
const PAIRING: Duration = Duration::from_secs(120);
/// The clipboard as it is when the watching begins is not a copy.
const BEFORE: Duration = Duration::from_millis(700);
/// While the hands are away both sides say so often that they are there.
const BEAT: Duration = Duration::from_millis(250);
/// And without that for so long the hands come back: until then no mouse works at all.
const NO_BEAT: Duration = Duration::from_secs(2);
/// The way of a mouse is told so often, and what it did in between is added up.
const PACE: Duration = Duration::from_millis(4);
/// The radio of a computer falls asleep after a tenth of a second without a word, and then the next
/// one waits for up to two tenths. While the hands are away, or may go soon, something is said so often.
const AWAKE: Duration = Duration::from_millis(80);
/// They may go so long after the mouse was moved.
const SOON: Duration = Duration::from_secs(2);
/// The first beat after the hands went over a line that was open already.
const FIRST_BEAT: Duration = Duration::from_millis(900);
/// The open lines are looked after so often.
const STAND_BY: Duration = Duration::from_secs(10);
/// In place of the part of an edge: the hands can not come now, and they have been let go.
const BUSY: f32 = f32::INFINITY;
const DONE: f32 = f32::NEG_INFINITY;
/// The mouse of the other computer comes over here by itself, so the hands only go home.
const OWN: f32 = -1.0;
/// The old window of a screen is still there while the new one opens.
const OVERLAP: Duration = Duration::from_millis(700);
/// The screens are lit this long after the server mode has ended.
const LIGHTS: Duration = Duration::from_millis(1500);
/// Who sees this screen again so soon has only changed how.
const ANEW: Duration = Duration::from_secs(3);
/// No piece of a video is so large.
const PIECE: usize = 32 * 1024 * 1024;
/// The first byte of a piece of the sound. Those of the video have a zero.
const SOUND: u8 = 1;
/// A sound says so often that it is still there, and without that for so long it is asked for again.
const HUM: Duration = Duration::from_secs(1);
const NO_HUM: Duration = Duration::from_secs(4);
/// So often in a row.
const AGAIN: u32 = 5;
/// Who was asked to play the sound of this computer may take it within this time.
const GRANT: Duration = Duration::from_secs(20);
const OCCUPIED: &str = "It is busy with another one";
/// The own mouse is told of so often while it moves, and has moved the pointer if it was so lately.
const TICK: Duration = Duration::from_millis(40);
const LATELY: Duration = Duration::from_millis(200);
/// The way to a computer is the shortest of so many: a radio that sleeps makes the others long.
const PINGS: usize = 6;
/// The hands bring what was told of within this time, or not at all.
const BRINGS: Duration = Duration::from_secs(5);
/// The other one says within this time whether it takes a load.
const TAKES: Duration = Duration::from_millis(1500);
/// The compositor sees a new device a little later.
const NEW_DEVICE: Duration = Duration::from_millis(350);
/// Where the hands are not allowed the edge is only an edge for a while.
const EDGE_RESTS: Duration = Duration::from_secs(15);
/// After any other failure it can be tried again soon.
const EDGE_WAITS: Duration = Duration::from_secs(1);
/// Devices that have come or gone are looked for so often.
const LOOKS: Duration = Duration::from_secs(1);
/// So many keys may come in one word.
const KEYS: usize = 4096;
/// Connections of those who are not known yet.
const STRANGERS: usize = 8;

/// The other computer does not want it, and will not a moment later.
#[derive(Debug)]
struct Unwanted(String);

impl std::fmt::Display for Unwanted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Unwanted {}

enum In {
    Ask(LinkAsk),
    Enabled(bool),
    Locked(bool),
}

/// Takes what the shell and the command line ask for.
pub struct Link {
    asks: UnboundedSender<In>,
}

impl Link {
    pub fn spawn(hub: &Arc<Hub>) -> Self {
        let (asks, mut asked) = unbounded_channel();
        let heard = asks.clone();
        hub.listen(Box::new(move |event| {
            let _ = match event {
                Event::Config { config } => heard.send(In::Enabled(config.link.enabled)),
                Event::State(state) => heard.send(In::Locked(state.locked)),
                _ => Ok(()),
            };
        }));
        let hub = hub.clone();
        crate::keep::thread("link", move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
            match runtime {
                Ok(runtime) => LocalSet::new().block_on(&runtime, run(hub.clone(), &mut asked)),
                Err(error) => log::error!("no links: {error}"),
            }
        });
        Self { asks }
    }

    pub fn ask(&self, ask: LinkAsk) -> Result<()> {
        self.asks.send(In::Ask(ask)).map_err(|_| anyhow!("the links are not running"))
    }
}

async fn run(hub: Arc<Hub>, asked: &mut UnboundedReceiver<In>) {
    let friends = book::load().unwrap_or_else(|error| {
        log::error!("the paired computers are not known: {error:#}");
        Vec::new()
    });
    let core = Rc::new(Core::new(hub, friends));
    core.locked.set(core.hub.state().locked);
    if core.hub.config().link.enabled {
        core.start();
    }
    while let Some(input) = asked.recv().await {
        match input {
            In::Enabled(on) if on != core.enabled.get() => {
                if on {
                    core.start();
                } else {
                    core.stop();
                }
            }
            In::Enabled(_) => {}
            In::Locked(locked) => core.set_locked(locked),
            In::Ask(ask) => {
                if let Err(error) = core.ask(ask) {
                    core.say("Devices", &format!("{error:#}"), true);
                }
            }
        }
    }
}

/// The line to a paired computer.
struct Lane {
    words: UnboundedSender<Word>,
    /// It may have come back, so it is tried at once.
    wake: Rc<Notify>,
    task: AbortHandle,
    online: bool,
    health: Option<Health>,
    trouble: String,
    /// The last ways to it and back, in milliseconds.
    pings: VecDeque<u16>,
}

struct Talk {
    view: Pairing,
    decide: UnboundedSender<bool>,
}

/// The hands of this computer are on another one.
struct Trip {
    number: u64,
    view: Away,
    task: AbortHandle,
    /// The devices, once they are taken. The trip ends by itself when they are let go.
    hold: Option<steer::Hold>,
}

/// The screen of another computer is seen here, or that of this one there.
struct Sight {
    number: u64,
    id: String,
    there: bool,
    /// That of this computer that has the rim.
    screen: String,
    /// The one that is filmed, and how much is left out of it.
    filmed: Option<(Shown, i32)>,
    task: Option<AbortHandle>,
    /// Ends it from here.
    stop: Rc<Notify>,
    /// Begins it anew, in another way.
    again: Rc<Notify>,
}

/// The sound of another computer is heard here, or that of this one there.
struct Ear {
    number: u64,
    id: String,
    there: bool,
    task: Option<AbortHandle>,
    stop: Rc<Notify>,
}

impl Ear {
    fn end(&self) {
        self.stop.notify_one();
        if let Some(task) = &self.task {
            task.abort();
        }
    }

    fn view(&self) -> View {
        View { id: self.id.clone(), there: self.there }
    }
}

/// How another computer wants to see a screen of this one.
#[derive(Clone, Copy)]
struct Asked {
    size: [u32; 2],
    rate: u32,
    how: Stream,
    /// It draws the pointer itself.
    pointer: bool,
    /// It can show the video of the own program.
    own: bool,
}

/// The window of the last video. It stays until that of the next one is there.
type Window = (tokio::process::Child, tokio::process::ChildStdin);

/// An open line to a computer that has made its devices already, so that the hands are there at once.
struct Ready {
    stream: TcpStream,
    shapes: Vec<Shape>,
}

/// The hands of another computer are here.
struct Guest {
    id: String,
    /// Sends them back, at this part of the edge.
    back: UnboundedSender<f32>,
    /// The screen it draws on.
    screen: Option<String>,
    /// When it has moved something here.
    moved: Option<Instant>,
    load: Hung,
}

/// What hangs on the pointer of a guest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hung {
    Nothing,
    Held,
    /// The button was let go, and the shell lets it fall when its files are here.
    Falls,
}

/// The hands of a computer are about to bring this.
struct Coming {
    from: String,
    load: Load,
    at: Instant,
}

/// It was given to another computer, and may come back.
struct Given {
    to: String,
    load: Load,
    task: Option<AbortHandle>,
}

/// The files of a load from another computer.
struct Arriving {
    from: String,
    files: Vec<Thing>,
    dir: PathBuf,
    done: bool,
    /// No program has taken them.
    keep: bool,
}

/// While the pen draws on another computer, the shell leaves the touchscreen alone.
struct Lent;

impl Lent {
    fn new() -> Self {
        crate::hand::lend(true);
        Self
    }
}

impl Drop for Lent {
    fn drop(&mut self) {
        crate::hand::lend(false);
    }
}

/// While the pen of another computer draws here, this one is a tablet.
struct Drawn(Arc<Hub>);

impl Drawn {
    fn new(hub: &Arc<Hub>) -> Self {
        hub.set_drawn(true);
        Self(hub.clone())
    }
}

impl Drop for Drawn {
    fn drop(&mut self) {
        self.0.set_drawn(false);
    }
}

impl Ready {
    /// The other end is still there, as far as it is known here. It is told the same.
    fn lives(&self) -> bool {
        let quiet = matches!(self.stream.try_read(&mut [0; 64]), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock);
        quiet && self.stream.try_write(&[0; steer::HEAD]).is_ok_and(|n| n == steer::HEAD)
    }
}

impl Sight {
    fn end(&self) {
        self.stop.notify_one();
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}

struct Offer {
    to: String,
    path: PathBuf,
    name: String,
}

/// A file that is sent here.
struct Arrival {
    from: String,
    told: Parcel,
    things: Vec<Thing>,
    dir: PathBuf,
    /// Its bytes have begun to come.
    begun: bool,
    /// It is not wanted any more.
    stop: Rc<Notify>,
}

struct Core {
    hub: Arc<Hub>,
    monitor: Monitor,
    enabled: Cell<bool>,
    locked: Cell<bool>,
    trouble: RefCell<String>,
    survey: RefCell<Option<Survey>>,
    surveyed: Cell<Option<Instant>>,
    friends: RefCell<Vec<Friend>>,
    lanes: RefCell<HashMap<String, Lane>>,
    pairing: RefCell<Option<Talk>>,
    strangers: Cell<usize>,
    /// Those who look at this computer now.
    lookers: RefCell<HashSet<String>>,
    offers: RefCell<HashMap<String, Offer>>,
    parcels: RefCell<HashMap<String, Arrival>>,
    coming: RefCell<Option<Coming>>,
    given: RefCell<HashMap<String, Given>>,
    arriving: RefCell<HashMap<String, Arriving>>,
    /// The load the other one was asked about.
    asked: RefCell<Option<(String, oneshot::Sender<Option<String>>)>>,
    /// What went through the clipboard last, so that it does not come back.
    mark: Cell<[u8; 32]>,
    /// It came while the screen was locked.
    later: RefCell<Option<Clip>>,
    watchers: RefCell<Vec<AbortHandle>>,
    trip: RefCell<Option<Trip>>,
    guest: RefCell<Option<Guest>>,
    /// The devices that were made for others, by the computer and whether for its pen.
    copies: RefCell<HashMap<(String, bool), Copies>>,
    ready: RefCell<HashMap<String, Ready>>,
    /// Listens for the mouse while there are such lines.
    moved: RefCell<Option<std::os::unix::net::UnixStream>>,
    /// When the own mouse was moved.
    touched: Arc<Mutex<Option<Instant>>>,
    /// Something has changed for the open lines.
    stand: Notify,
    trips: Cell<u64>,
    /// What is seen here, and who sees this one.
    view: RefCell<Option<Sight>>,
    watcher: RefCell<Option<Sight>>,
    sights: Cell<u64>,
    /// Whose sound is heard here, and who hears that of this one.
    hears: RefCell<Option<Ear>>,
    casts: RefCell<Option<Ear>>,
    /// It was asked to play the sound of this one, and may have it even if it may not ask by itself.
    granted: RefCell<Option<(String, Instant)>>,
    stream: Cell<Stream>,
    /// The screen without a monitor. It stays for a moment, as the video may only begin anew.
    extra: RefCell<Option<screen::Virtual>>,
    /// When this one was seen last.
    unseen: Cell<Option<Instant>>,
    /// The last trip is over, but the other computer has not said so yet.
    closing: Cell<bool>,
    /// Listens for the mouse of this computer, after the hands of another one have gone.
    quiet: RefCell<Option<std::os::unix::net::UnixStream>>,
    /// No hands went over the edge.
    /// The edge is only an edge until then.
    refused: Cell<Option<Instant>>,
    tasks: RefCell<JoinSet<()>>,
    told: RefCell<Links>,
}

/// Counts a stranger while it is here.
struct Stranger(Rc<Core>);

impl Drop for Stranger {
    fn drop(&mut self) {
        self.0.strangers.set(self.0.strangers.get() - 1);
    }
}

impl Core {
    fn new(hub: Arc<Hub>, friends: Vec<Friend>) -> Self {
        Self {
            hub,
            monitor: Monitor::find(),
            enabled: Cell::new(false),
            locked: Cell::new(false),
            trouble: RefCell::default(),
            survey: RefCell::default(),
            surveyed: Cell::default(),
            friends: RefCell::new(friends),
            lanes: RefCell::default(),
            pairing: RefCell::default(),
            strangers: Cell::default(),
            lookers: RefCell::default(),
            offers: RefCell::default(),
            parcels: RefCell::default(),
            mark: Cell::default(),
            later: RefCell::default(),
            watchers: RefCell::default(),
            trip: RefCell::default(),
            guest: RefCell::default(),
            copies: RefCell::default(),
            ready: RefCell::default(),
            moved: RefCell::default(),
            touched: Arc::default(),
            stand: Notify::new(),
            trips: Cell::default(),
            view: RefCell::default(),
            watcher: RefCell::default(),
            sights: Cell::default(),
            hears: RefCell::default(),
            casts: RefCell::default(),
            granted: RefCell::default(),
            stream: Cell::new(book::stream()),
            extra: RefCell::default(),
            unseen: Cell::default(),
            closing: Cell::default(),
            quiet: RefCell::default(),
            refused: Cell::default(),
            coming: RefCell::default(),
            given: RefCell::default(),
            arriving: RefCell::default(),
            asked: RefCell::default(),
            tasks: RefCell::default(),
            told: RefCell::default(),
        }
    }

    fn spawn(&self, task: impl Future<Output = ()> + 'static) -> AbortHandle {
        let mut tasks = self.tasks.borrow_mut();
        while tasks.try_join_next().is_some() {}
        tasks.spawn_local(task)
    }

    fn start(self: &Rc<Self>) {
        self.enabled.set(true);
        // The first measure tells only where to count from.
        self.monitor.stats();
        let core = self.clone();
        self.spawn(async move {
            loop {
                if let Err(error) = core.listen().await {
                    log::info!("no links: {error:#}");
                    *core.trouble.borrow_mut() = format!("{error:#}");
                    core.publish();
                }
                sleep(Duration::from_secs(10)).await;
            }
        });
        let core = self.clone();
        self.spawn(async move { core.stand_by().await });
        std::thread::spawn(loads::sweep);
        screen::restore();
        let ids: Vec<String> = self.friends.borrow().iter().map(|f| f.id.clone()).collect();
        for id in ids {
            self.hold(&id);
        }
        self.publish();
    }

    fn stop(self: &Rc<Self>) {
        self.enabled.set(false);
        self.tasks.borrow_mut().abort_all();
        self.lanes.borrow_mut().clear();
        self.pairing.take();
        self.lookers.borrow_mut().clear();
        self.offers.borrow_mut().clear();
        self.drop_parcels(|_| true);
        self.coming.take();
        self.given.borrow_mut().clear();
        self.arriving.borrow_mut().clear();
        self.asked.take();
        self.watchers.borrow_mut().clear();
        self.trip.take();
        self.view.take();
        self.watcher.take();
        self.hears.take();
        self.casts.take();
        self.granted.take();
        self.guest.take();
        self.quiet.take();
        self.closing.set(false);
        self.moved.take();
        self.ready.borrow_mut().clear();
        self.copies.borrow_mut().clear();
        self.later.take();
        self.trouble.borrow_mut().clear();
        self.publish();
    }

    fn send(&self, event: LinkEvent) {
        let _ = self.hub.send(&Event::Link(event));
    }

    fn say(&self, title: &str, detail: &str, wrong: bool) {
        self.send(LinkEvent::Said { title: title.into(), detail: detail.into(), wrong });
    }

    /// Tells the shell how the links are, if anything is different.
    fn publish(self: &Rc<Self>) {
        self.tend_clipboard();
        let links = self.links();
        if *self.told.borrow() != links {
            *self.told.borrow_mut() = links.clone();
            self.send(LinkEvent::Links { links });
        }
    }

    fn links(&self) -> Links {
        let survey = self.survey.borrow();
        let nodes = survey.as_ref().map_or(&[][..], |s| &s.others);
        let friends = self.friends.borrow();
        let lanes = self.lanes.borrow();
        let mut machines: Vec<Machine> = friends
            .iter()
            .map(|f| {
                let node = nodes.iter().find(|n| n.id == f.id);
                let lane = lanes.get(&f.id);
                Machine {
                    id: f.id.clone(),
                    name: node.map_or(&f.name, |n| &n.name).clone(),
                    phone: f.phone,
                    near: node.is_some_and(|n| n.near),
                    paired: true,
                    online: lane.is_some_and(|l| l.online),
                    rights: f.rights,
                    muted: f.muted,
                    health: lane.and_then(|l| l.health.clone()),
                    side: f.side,
                    open: self.is_open(&f.id),
                    ping: lane.filter(|l| l.online).and_then(|l| l.pings.iter().min().copied()),
                    trouble: lane.map(|l| l.trouble.clone()).unwrap_or_default(),
                }
            })
            .collect();
        let mut rest: Vec<&Node> = nodes.iter().filter(|n| !friends.iter().any(|f| f.id == n.id)).collect();
        rest.sort_by_key(|n| (!n.near, n.name.clone()));
        machines.extend(rest.into_iter().map(|n| Machine { id: n.id.clone(), name: n.name.clone(), phone: n.phone, near: n.near, ..Machine::default() }));
        Links {
            enabled: self.enabled.get(),
            trouble: self.trouble.borrow().clone(),
            machines: if self.enabled.get() { machines } else { Vec::new() },
            pairing: self.pairing.borrow().as_ref().map(|t| t.view.clone()),
            away: self.trip.borrow().as_ref().map(|t| t.view.clone()),
            guest: self.guest.borrow().as_ref().map(|g| g.id.clone()),
            quiet: self.quiet.borrow().is_some(),
            view: self.view.borrow().as_ref().map(|v| View { id: v.id.clone(), there: v.there }),
            watcher: self.watcher.borrow().as_ref().filter(|w| w.there).map(|w| Watcher { id: w.id.clone(), screen: w.screen.clone() }),
            stream: self.stream.get(),
            hears: self.hears.borrow().as_ref().map(Ear::view),
            casts: self.casts.borrow().as_ref().map(Ear::view),
            drawn: self.guest.borrow().as_ref().and_then(|g| g.screen.clone()),
        }
    }

    /// The hands can go over to it or come from it, or are there.
    fn is_open(&self, id: &str) -> bool {
        if self.streams() {
            return false;
        }
        let there = self.trip.borrow().as_ref().is_some_and(|t| t.view.id == id) || self.guest.borrow().as_ref().is_some_and(|g| g.id == id);
        there || self.closing.get() || self.ready.borrow().contains_key(id)
    }

    /// A screen is seen on another computer, and the hands go there and back only by the keys.
    fn streams(&self) -> bool {
        self.view.borrow().is_some() || self.watcher.borrow().is_some()
    }

    fn friend(&self, id: &str) -> Option<Friend> {
        self.friends.borrow().iter().find(|f| f.id == id).cloned()
    }

    fn may(&self, id: &str, right: Right) -> bool {
        self.friends.borrow().iter().any(|f| f.id == id && f.rights.has(right))
    }

    fn name(&self, id: &str) -> String {
        let survey = self.survey.borrow();
        let node = survey.iter().flat_map(|s| &s.others).find(|n| n.id == id).map(|n| n.name.clone());
        node.or_else(|| self.friend(id).map(|f| f.name)).unwrap_or_default()
    }

    /// The computers and phones that are there and see the notifications of this one.
    fn sharers(&self) -> Vec<String> {
        self.those(None, Right::Notices)
    }

    /// Those that are there and have this right, or only the one that is meant.
    fn those(&self, id: Option<&str>, right: Right) -> Vec<String> {
        let lanes = self.lanes.borrow();
        lanes.iter().filter(|(to, l)| l.online && id.is_none_or(|id| id == *to) && self.may(to, right)).map(|(to, _)| to.clone()).collect()
    }

    /// Speaks to a computer that is there.
    fn word(&self, id: &str, word: Word) -> Result<()> {
        let lanes = self.lanes.borrow();
        let lane = lanes.get(id).filter(|l| l.online).with_context(|| format!("{} is not there", self.name(id)))?;
        lane.words.send(word).map_err(|_| anyhow!("{} is not there", self.name(id)))
    }

    async fn look_around(self: &Rc<Self>) -> Result<()> {
        let survey = net::survey().await;
        self.surveyed.set(Some(Instant::now()));
        match survey {
            Ok(survey) => {
                *self.survey.borrow_mut() = Some(survey);
                self.trouble.borrow_mut().clear();
                self.publish();
                Ok(())
            }
            Err(error) => {
                *self.trouble.borrow_mut() = format!("{error:#}");
                self.publish();
                Err(error)
            }
        }
    }

    async fn node(self: &Rc<Self>, wanted: impl Fn(&Node) -> bool, fresh: bool) -> Result<Option<Node>> {
        let find = || self.survey.borrow().as_ref().and_then(|s| s.others.iter().find(|n| wanted(n)).cloned());
        let old = self.surveyed.get().is_none_or(|at| at.elapsed() > RETRY);
        if old && (fresh || find().is_none()) {
            self.look_around().await?;
        }
        Ok(find())
    }

    // Those who call.

    async fn listen(self: &Rc<Self>) -> Result<()> {
        self.look_around().await?;
        let me = self.me()?;
        // Only the network of Tailscale reaches this address.
        let socket = socket(me)?;
        socket.set_reuseaddr(true)?;
        socket.bind(SocketAddr::new(me, PORT))?;
        let listener = socket.listen(16)?;
        log::info!("other computers can call at port {PORT}");
        loop {
            let (stream, from) = listener.accept().await?;
            if self.strangers.get() >= STRANGERS {
                continue;
            }
            self.strangers.set(self.strangers.get() + 1);
            let stranger = Stranger(self.clone());
            let core = self.clone();
            self.spawn(async move {
                if let Err(error) = core.answer(stream, from.ip(), stranger).await {
                    log::debug!("a computer that called: {error:#}");
                }
            });
        }
    }

    fn me(&self) -> Result<IpAddr> {
        self.survey.borrow().as_ref().map(|s| s.me.address).context("there is no network")
    }

    async fn answer(self: &Rc<Self>, mut stream: TcpStream, from: IpAddr, stranger: Stranger) -> Result<()> {
        let node = self.node(|n| n.address == from, false).await?.with_context(|| format!("{from} is not known"))?;
        stream.set_nodelay(true)?;
        let hello: Hello = timeout(GREET, wire::read(&mut stream, wire::HELLO)).await??;
        let (version, token) = match &hello {
            Hello::Link { version, token } | Hello::File { version, token, .. } | Hello::Load { version, token, .. } | Hello::Hands { version, token, .. } | Hello::Wait { version, token, .. } | Hello::Screen { version, token, .. } | Hello::Pointer { version, token } | Hello::Hear { version, token } => (*version, Some(token)),
            Hello::Pair { version, .. } => (*version, None),
        };
        if version != VERSION {
            return refuse(&mut stream, "Another version of chili-shell").await;
        }
        if let Some(token) = token
            && !self.friend(&node.id).is_some_and(|f| f.knows(token))
        {
            return refuse(&mut stream, "Not paired").await;
        }
        match hello {
            Hello::Pair { part, .. } => {
                ensure!(part.len() == 64, "a wrong secret");
                if self.locked.get() || self.pairing.borrow().is_some() {
                    return refuse(&mut stream, "It is locked or busy").await;
                }
                let own = book::random()?;
                wire::write(&mut stream, &Answer::Part { part: own.clone() }).await?;
                let (code, token) = book::meet(&part, &own);
                self.agree(stream, node, code, token, true).await
            }
            Hello::Link { .. } => {
                drop(stranger);
                wire::write(&mut stream, &Answer::Welcome).await?;
                if let Some(lane) = self.lanes.borrow().get(&node.id) {
                    lane.wake.notify_one();
                }
                loop {
                    match timeout(SILENCE, wire::read(&mut stream, wire::LONG)).await?? {
                        Word::Ping => timeout(GREET, wire::write(&mut stream, &Word::Pong)).await??,
                        // It may have been forgotten since it has called.
                        word if self.friend(&node.id).is_some() => {
                            if let Err(error) = self.heard(&node.id, word).await {
                                log::info!("{}: {error:#}", node.name);
                            }
                        }
                        _ => return Ok(()),
                    }
                }
            }
            Hello::File { id, .. } => {
                drop(stranger);
                self.take(&node, &id, stream).await
            }
            Hello::Load { id, .. } => {
                drop(stranger);
                self.fetch(&node, &id, stream).await
            }
            Hello::Hands { shapes, tablet, part, .. } => {
                drop(stranger);
                self.host(&node, stream, &shapes, tablet, part, false).await
            }
            Hello::Wait { shapes, .. } => {
                drop(stranger);
                self.host(&node, stream, &shapes, false, None, true).await
            }
            Hello::Hear { .. } => {
                drop(stranger);
                self.sound(&node, stream).await
            }
            Hello::Pointer { .. } => {
                drop(stranger);
                self.point(&node, stream).await
            }
            Hello::Screen { size, rate, stream: how, pointer, own, .. } => {
                drop(stranger);
                self.show(&node, stream, Asked { size, rate, how, pointer, own }).await
            }
        }
    }

    async fn heard(self: &Rc<Self>, id: &str, word: Word) -> Result<()> {
        let needs = match &word {
            Word::Look => Some(Right::Look),
            Word::Clip { .. } => Some(Right::Clipboard),
            Word::Notes { .. } => Some(Right::Notes),
            Word::Plans { .. } | Word::Seen { .. } | Word::Read { .. } | Word::Found { .. } => Some(Right::Plans),
            Word::Open { .. } => Some(Right::Links),
            Word::Offer { .. } => Some(Right::Files),
            Word::Act { .. } | Word::Play => Some(Right::Control),
            Word::Notice { .. } | Word::Living { .. } | Word::Deed { .. } => Some(Right::Notices),
            Word::Keys { .. } => Some(Right::Hands),
            _ => None,
        };
        if let Some(right) = needs {
            ensure!(self.may(id, right), "{right:?} is not allowed");
        }
        match word {
            Word::Ping | Word::Pong | Word::Unknown => {}
            Word::Place { side } => self.place(id, side.map(Side::opposite))?,
            Word::Look => {
                self.lookers.borrow_mut().insert(id.to_owned());
                self.send(LinkEvent::Asked);
            }
            Word::Health { health } => {
                if let Some(lane) = self.lanes.borrow_mut().get_mut(id) {
                    lane.health = Some(health);
                }
                self.publish();
            }
            Word::Clip { picture, data } => {
                let clip = Clip::decode(picture, &data)?;
                self.mark.set(clip.mark());
                if self.locked.get() {
                    *self.later.borrow_mut() = Some(clip);
                } else {
                    clip.put().await?;
                }
            }
            Word::Notes { notes } => self.send(LinkEvent::Notes { notes }),
            Word::Plans { plans } => self.send(LinkEvent::Plans { plans }),
            Word::Seen { keys } => self.send(LinkEvent::Seen { keys }),
            Word::Read { number, data } => self.send(LinkEvent::Read { id: id.to_owned(), number, data }),
            Word::Found { found } => self.send(LinkEvent::Found { id: id.to_owned(), found }),
            Word::Notice { .. } if self.friend(id).is_some_and(|f| f.muted) => {}
            Word::Notice { notice } => self.send(LinkEvent::Notice { id: id.to_owned(), name: self.name(id), notice }),
            Word::Play => {
                if self.hears.borrow().as_ref().is_none_or(|e| e.id != id) {
                    self.listen_to(id)?;
                }
            }
            Word::Living { living } => self.send(LinkEvent::Living { id: id.to_owned(), living }),
            Word::Deed { mark, done } => self.send(LinkEvent::Deed { mark, done }),
            Word::Open { url } => {
                ensure!(is_link(&url), "it is not a link");
                ensure!(!self.locked.get(), "a link came while the screen is locked");
                let mut child = Command::new("xdg-open").arg(&url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
                self.spawn(async move {
                    let _ = child.wait().await;
                });
                self.say(&format!("From {}", self.name(id)), &url, false);
            }
            Word::Offer { id: offer, name, size } => {
                ensure!(offer.len() == 64, "a wrong offer");
                self.offered(id, offer, &name, size)?;
            }
            Word::Take { id: offer } => {
                let known = self.offers.borrow().get(&offer).is_some_and(|o| o.to == id);
                ensure!(known, "nothing like that was offered");
                let given = self.offers.borrow_mut().remove(&offer);
                if let Some(given) = given {
                    let core = self.clone();
                    self.spawn(async move {
                        let name = core.name(&given.to);
                        match core.give(&offer, &given).await {
                            Ok(()) => core.say(&format!("{name} has it"), &given.name, false),
                            Err(error) => core.say(&format!("Not sent to {name}"), &format!("{error:#}"), true),
                        }
                    });
                }
            }
            Word::Carry { load } => {
                let number = load.id.clone();
                let trouble = self.awaits(id, load).err().map(|error| format!("{error:#}"));
                self.word(id, Word::Carried { id: number, trouble })?;
            }
            Word::Carried { id: number, trouble } => {
                if let Some((_, tell)) = self.asked.borrow_mut().take_if(|(of, _)| *of == number) {
                    let _ = tell.send(trouble);
                }
            }
            Word::Left { id: number } => {
                if self.coming.borrow_mut().take_if(|c| c.from == id && c.load.id == number).is_some() {
                    self.arriving.borrow_mut().remove(&number);
                }
            }
            Word::Act { act } => self.act(act)?,
            Word::Keys { keys } => {
                ensure!(keys.len() <= KEYS, "too much is typed at once");
                self.send(LinkEvent::Keys { keys });
            }
            Word::Bye => {
                let name = self.name(id);
                self.forget(id)?;
                self.say("Devices", &format!("{name} has forgotten this computer"), false);
            }
        }
        Ok(())
    }

    fn act(&self, act: Act) -> Result<()> {
        match act {
            Act::Lock => self.hub.send(&Event::Lock { locked: true }),
            Act::Sleep => {
                let mut child = Command::new("systemctl").arg("suspend").stdin(Stdio::null()).spawn()?;
                self.spawn(async move {
                    let _ = child.wait().await;
                });
                Ok(())
            }
            Act::Serve | Act::Light => {
                let server = if act == Act::Serve { chili_ipc::Switch::On } else { chili_ipc::Switch::Off };
                self.hub.request_server(server);
                Ok(())
            }
            Act::Play | Act::Next | Act::Previous => {
                self.send(LinkEvent::Player { act });
                Ok(())
            }
        }
    }

    // The lines to the others.

    fn hold(self: &Rc<Self>, id: &str) {
        let (words, spoken) = unbounded_channel();
        let wake = Rc::new(Notify::new());
        let core = self.clone();
        let task = self.spawn({
            let (id, wake) = (id.to_owned(), wake.clone());
            async move { core.keep(&id, spoken, &wake).await }
        });
        let lane = Lane { words, wake, task, online: false, health: None, trouble: String::new(), pings: VecDeque::new() };
        if let Some(old) = self.lanes.borrow_mut().insert(id.to_owned(), lane) {
            old.task.abort();
        }
    }

    fn set_online(self: &Rc<Self>, id: &str, online: bool) {
        if let Some(lane) = self.lanes.borrow_mut().get_mut(id) {
            lane.online = online;
            lane.health = None;
            lane.pings.clear();
            if online {
                lane.trouble.clear();
            }
        }
        if !online {
            self.ready.borrow_mut().remove(id);
        }
        self.stand.notify_one();
        self.publish();
    }

    async fn keep(self: &Rc<Self>, id: &str, mut spoken: UnboundedReceiver<Word>, wake: &Notify) {
        let mut pause = RETRY;
        while let Some(friend) = self.friend(id) {
            let since = Instant::now();
            if let Err(error) = self.speak(&friend, &mut spoken).await {
                log::debug!("{}: {error:#}", friend.name);
                if let Some(lane) = self.lanes.borrow_mut().get_mut(id) {
                    lane.trouble = format!("{error:#}");
                }
                self.publish();
            }
            let was = self.lanes.borrow().get(id).is_some_and(|l| l.online);
            if was {
                self.set_online(id, false);
                pause = RETRY;
            }
            tokio::select! {
                () = sleep(pause) => pause = (pause * 2).min(RETRY_MOST),
                () = wake.notified() => {
                    // It calls, so it is there; but not in circles.
                    sleep(Duration::from_secs(1).saturating_sub(since.elapsed())).await;
                    pause = RETRY;
                }
            }
        }
    }

    async fn reach(self: &Rc<Self>, id: &str, hello: &Hello, fresh: bool) -> Result<TcpStream> {
        let node = self.node(|n| n.id == id, fresh).await?.context("it is not in the network")?;
        let me = self.me()?;
        let socket = socket(me)?;
        socket.bind(SocketAddr::new(me, 0))?;
        // Tailscale calls those turned off that its server has lost, and they may answer all the same.
        let mut stream = timeout(REACH, socket.connect(SocketAddr::new(node.address, PORT)))
            .await
            .context(if node.near { "it does not answer" } else { "it is turned off" })?
            .context("chili-shell does not answer there")?;
        stream.set_nodelay(true)?;
        wire::write(&mut stream, hello).await?;
        Ok(stream)
    }

    async fn speak(self: &Rc<Self>, friend: &Friend, spoken: &mut UnboundedReceiver<Word>) -> Result<()> {
        let mut stream = self.reach(&friend.id, &Hello::Link { version: VERSION, token: friend.token.clone() }, true).await?;
        welcomed(&mut stream).await?;
        // What was said to nobody is late now.
        while spoken.try_recv().is_ok() {}
        self.set_online(&friend.id, true);
        log::info!("{} is there", friend.name);
        let (mut reads, mut writes) = stream.split();
        let last = Cell::new(Instant::now());
        let asked = RefCell::new(VecDeque::new());
        let pongs = async {
            loop {
                let _: Word = wire::read(&mut reads, wire::SHORT).await?;
                last.set(Instant::now());
                let since: Option<Instant> = asked.borrow_mut().pop_front();
                if let (Some(since), Some(lane)) = (since, self.lanes.borrow_mut().get_mut(&friend.id)) {
                    lane.pings.push_back(since.elapsed().as_millis().clamp(1, 9999) as u16);
                    lane.pings.drain(..lane.pings.len().saturating_sub(PINGS));
                }
                self.publish();
            }
            #[allow(unreachable_code)]
            anyhow::Ok(())
        };
        tokio::pin!(pongs);
        let mut ping = tokio::time::interval(PING);
        loop {
            tokio::select! {
                end = &mut pongs => return end,
                word = spoken.recv() => {
                    let word = word.context("it is over")?;
                    timeout(SILENCE, wire::write(&mut writes, &word)).await??;
                    // Whoever looks at it wants to know how far it is as well.
                    if matches!(word, Word::Look) {
                        asked.borrow_mut().push_back(Instant::now());
                        timeout(GREET, wire::write(&mut writes, &Word::Ping)).await??;
                    }
                }
                _ = ping.tick() => {
                    ensure!(last.get().elapsed() < SILENCE, "it is silent");
                    asked.borrow_mut().push_back(Instant::now());
                    timeout(GREET, wire::write(&mut writes, &Word::Ping)).await??;
                }
            }
        }
    }

    // Getting to know each other.

    fn pair(self: &Rc<Self>, id: &str) -> Result<()> {
        if self.pairing.borrow().is_some() {
            return Ok(());
        }
        let survey = self.survey.borrow();
        let node = survey.iter().flat_map(|s| &s.others).find(|n| n.id == id).cloned().context("it is not in the network")?;
        drop(survey);
        let (decide, _) = unbounded_channel();
        let view = Pairing { id: node.id.clone(), name: node.name.clone(), code: String::new(), theirs: false, agreed: false };
        *self.pairing.borrow_mut() = Some(Talk { view, decide });
        self.publish();
        let core = self.clone();
        self.spawn(async move {
            let name = node.name.clone();
            if let Err(error) = core.call(node).await {
                core.say(&format!("Not paired with {name}"), &format!("{error:#}"), true);
            }
            core.pairing.take();
            core.publish();
        });
        Ok(())
    }

    async fn call(self: &Rc<Self>, node: Node) -> Result<()> {
        let own = book::random()?;
        let mut stream = self.reach(&node.id, &Hello::Pair { version: VERSION, part: own.clone() }, true).await?;
        let part = match timeout(GREET, wire::read(&mut stream, wire::SHORT)).await.context("it does not answer")?? {
            Answer::Part { part } if part.len() == 64 => part,
            Answer::Refused { why } => bail!(why),
            _ => bail!("it says something else"),
        };
        let (code, token) = book::meet(&own, &part);
        self.agree(stream, node, code, token, false).await
    }

    /// Both show the code, and both have to agree.
    async fn agree(self: &Rc<Self>, mut stream: TcpStream, node: Node, code: String, token: String, theirs: bool) -> Result<()> {
        let (decide, mut decided) = unbounded_channel();
        let view = Pairing { id: node.id.clone(), name: node.name.clone(), code, theirs, agreed: false };
        *self.pairing.borrow_mut() = Some(Talk { view, decide });
        self.publish();
        if theirs {
            self.send(LinkEvent::Knock);
        }
        let result = timeout(PAIRING, self.both(&mut stream, &mut decided)).await;
        self.pairing.take();
        self.publish();
        let agreed = match result {
            Ok(agreed) => agreed?,
            Err(_) => bail!("nobody has agreed in time"),
        };
        let _ = stream.shutdown().await;
        if !agreed {
            return Ok(());
        }
        {
            let mut friends = self.friends.borrow_mut();
            let old = friends.iter().find(|f| f.id == node.id);
            let (rights, muted, side) = old.map_or_else(|| (Rights::default(), false, None), |f| (f.rights, f.muted, f.side));
            friends.retain(|f| f.id != node.id);
            friends.push(Friend { id: node.id.clone(), name: node.name.clone(), phone: node.phone, token, rights, muted, side });
            book::save(&friends)?;
        }
        self.hold(&node.id);
        self.publish();
        self.say("Paired", &node.name, false);
        Ok(())
    }

    async fn both(self: &Rc<Self>, stream: &mut TcpStream, decided: &mut UnboundedReceiver<bool>) -> Result<bool> {
        let (mut reads, mut writes) = stream.split();
        let answer = wire::read::<Answer>(&mut reads, wire::SHORT);
        tokio::pin!(answer);
        let (mut mine, mut theirs) = (false, false);
        while !(mine && theirs) {
            tokio::select! {
                yes = decided.recv(), if !mine => {
                    if yes != Some(true) {
                        wire::write(&mut writes, &Answer::Refused { why: "The other side said no".into() }).await?;
                        return Ok(false);
                    }
                    wire::write(&mut writes, &Answer::Agreed).await?;
                    mine = true;
                    if let Some(talk) = self.pairing.borrow_mut().as_mut() {
                        talk.view.agreed = true;
                    }
                    self.publish();
                }
                said = &mut answer, if !theirs => match said? {
                    Answer::Agreed => theirs = true,
                    Answer::Refused { why } => bail!(why),
                    _ => bail!("it says something else"),
                },
            }
        }
        Ok(true)
    }

    fn forget(self: &Rc<Self>, id: &str) -> Result<()> {
        {
            let mut friends = self.friends.borrow_mut();
            friends.retain(|f| f.id != id);
            book::save(&friends)?;
        }
        if let Some(lane) = self.lanes.borrow_mut().remove(id) {
            lane.task.abort();
        }
        self.trip.borrow_mut().take_if(|t| t.view.id == id).inspect(|t| t.task.abort());
        self.ready.borrow_mut().remove(id);
        self.view.borrow_mut().take_if(|v| v.id == id).inspect(Sight::end);
        self.watcher.borrow_mut().take_if(|w| w.id == id).inspect(Sight::end);
        self.hears.borrow_mut().take_if(|e| e.id == id).inspect(Ear::end);
        self.casts.borrow().iter().filter(|c| c.id == id).for_each(Ear::end);
        self.guest.borrow_mut().take_if(|g| g.id == id);
        self.copies.borrow_mut().retain(|(of, _), _| of != id);
        self.offers.borrow_mut().retain(|_, o| o.to != id);
        self.drop_parcels(|p| p.from == id);
        self.publish();
        Ok(())
    }

    // The clipboard.

    fn tend_clipboard(self: &Rc<Self>) {
        let wanted = self.lanes.borrow().iter().any(|(id, lane)| lane.online && self.may(id, Right::Clipboard));
        let mut watchers = self.watchers.borrow_mut();
        if !wanted {
            for watcher in watchers.drain(..) {
                watcher.abort();
            }
        } else if watchers.is_empty() {
            watchers.extend([false, true].map(|picture| {
                let core = self.clone();
                self.spawn(async move {
                    loop {
                        let since = Instant::now();
                        let end = clips::watch(picture, |clip| {
                            if since.elapsed() > BEFORE {
                                core.copied(&clip);
                            }
                        });
                        if let Err(error) = end.await {
                            log::warn!("the clipboard is not shared: {error:#}");
                        }
                        sleep(RETRY_MOST).await;
                    }
                })
            }));
        }
    }

    fn copied(&self, clip: &Clip) {
        if self.locked.get() || self.mark.replace(clip.mark()) == clip.mark() {
            return;
        }
        let ids: Vec<String> = self.lanes.borrow().keys().filter(|id| self.may(id, Right::Clipboard)).cloned().collect();
        for id in ids {
            let _ = self.word(&id, Word::Clip { picture: clip.picture, data: clip.encode() });
        }
    }

    fn set_locked(self: &Rc<Self>, locked: bool) {
        self.locked.set(locked);
        if locked {
            self.come_home();
        }
        if !locked && let Some(clip) = self.later.take() {
            self.spawn(async move {
                if let Err(error) = clip.put().await {
                    log::warn!("{error:#}");
                }
            });
        }
    }

    // The hands.

    fn place(self: &Rc<Self>, id: &str, side: Option<Side>) -> Result<()> {
        {
            let mut friends = self.friends.borrow_mut();
            // There is room for one at every edge.
            for friend in friends.iter_mut().filter(|f| f.id != id && side.is_some() && f.side == side) {
                friend.side = None;
            }
            friends.iter_mut().find(|f| f.id == id).context("it is not paired")?.side = side;
            book::save(&friends)?;
        }
        self.refused.take();
        self.stand.notify_one();
        self.publish();
        Ok(())
    }

    fn come_home(self: &Rc<Self>) {
        if self.end_trip() {
            self.publish();
        }
    }

    /// Whether there was one.
    fn end_trip(&self) -> bool {
        let Some(trip) = self.trip.take() else { return false };
        // With the devices the rest ends by itself, and leaves the line open.
        if trip.hold.is_none() {
            trip.task.abort();
        }
        true
    }

    /// The pointer was last moved by the mouse of this computer, and not by the guest.
    fn moved_by_own(&self) -> bool {
        let own = self.touched.lock().ok().and_then(|at| *at).filter(|at| at.elapsed() < LATELY);
        let guest = self.guest.borrow().as_ref().and_then(|g| g.moved);
        own.is_some_and(|own| guest.is_none_or(|guest| own > guest))
    }

    fn set_out(self: &Rc<Self>, id: &str, tablet: bool, part: Option<f32>, load: Option<String>) -> Result<()> {
        ensure!(!self.locked.get(), "the screen is locked");
        ensure!(self.guest.borrow().is_none(), "another computer works here now");
        ensure!(self.lanes.borrow().get(id).is_some_and(|l| l.online), "{} is not there", self.name(id));
        let view = Away { id: id.to_owned(), name: self.name(id), tablet, there: false, part: None, held: false };
        let number = self.trips.get() + 1;
        self.trips.set(number);
        let core = self.clone();
        let (id, name) = (id.to_owned(), view.name.clone());
        let task = self.spawn(async move {
            if let Err(error) = core.steer(&id, number, tablet, part, load.as_deref()).await {
                if let Some(load) = load {
                    let _ = core.word(&id, Word::Left { id: load });
                }
                let rests = if error.is::<Unwanted>() { EDGE_RESTS } else { EDGE_WAITS };
                log::info!("the hands do not get to {name}: {error:#}");
                core.refused.set(Some(Instant::now() + rests));
                core.say(&format!("Not on {name}"), &format!("{error:#}"), true);
            }
            core.trip.borrow_mut().take_if(|t| t.number == number);
            core.publish();
            core.stand.notify_one();
        });
        self.quiet.take();
        *self.trip.borrow_mut() = Some(Trip { number, view, task, hold: None });
        self.publish();
        Ok(())
    }

    /// Keeps a line open to each computer that stands at an edge, with the devices made there.
    async fn stand_by(self: &Rc<Self>) {
        let mut seen = (None, false);
        let mut shapes: Vec<Shape> = Vec::new();
        loop {
            let wanted: Vec<Friend> = {
                let lanes = self.lanes.borrow();
                self.friends.borrow().iter().filter(|f| f.side.is_some() && lanes.get(&f.id).is_some_and(|l| l.online)).cloned().collect()
            };
            let now = steer::changed();
            if !wanted.is_empty() {
                if now != seen || shapes.is_empty() {
                    seen = now;
                    shapes = steer::sources(false).map(|all| all.into_iter().map(|s| s.shape).collect()).unwrap_or_default();
                }
            }
            self.ready.borrow_mut().retain(|id, ready| wanted.iter().any(|f| f.id == *id) && ready.shapes == shapes && ready.lives());
            for friend in wanted {
                let busy = self.closing.get() || self.trip.borrow().as_ref().is_some_and(|t| t.view.id == friend.id && !t.view.tablet);
                if busy || shapes.is_empty() || self.ready.borrow().contains_key(&friend.id) {
                    continue;
                }
                match self.prepare(&friend, &shapes).await {
                    Ok(stream) => {
                        log::debug!("{} waits for the hands", friend.name);
                        self.ready.borrow_mut().insert(friend.id, Ready { stream, shapes: shapes.clone() });
                    }
                    Err(error) => log::debug!("{} does not wait for the hands: {error:#}", friend.name),
                }
            }
            if self.ready.borrow().is_empty() {
                self.moved.take();
            } else if self.moved.borrow().is_none() {
                self.stay_awake();
            }
            self.publish();
            // A mouse without a wire comes and goes, and the line has to be made anew before it is needed.
            let changes = async {
                loop {
                    sleep(LOOKS).await;
                    if steer::changed() != now {
                        break;
                    }
                }
            };
            tokio::select! {
                _ = timeout(STAND_BY, self.stand.notified()) => {}
                () = changes => {}
            }
        }
    }

    /// Keeps the radios on the way awake while the mouse is moved.
    fn stay_awake(self: &Rc<Self>) {
        let (told, mut tells) = unbounded_channel();
        let touched = self.touched.clone();
        match steer::while_touched(TICK, move || {
            if let Ok(mut touched) = touched.lock() {
                *touched = Some(Instant::now());
            }
            let _ = told.send(());
        }) {
            Ok(stop) => {
                *self.moved.borrow_mut() = Some(stop);
                let core = self.clone();
                self.spawn(async move {
                    while tells.recv().await.is_some() {
                        let mut since = Instant::now();
                        while since.elapsed() < SOON {
                            for ready in core.ready.borrow().values() {
                                let _ = ready.stream.try_write(&[0; steer::HEAD]);
                            }
                            sleep(AWAKE).await;
                            while tells.try_recv().is_ok() {
                                since = Instant::now();
                            }
                        }
                    }
                });
            }
            Err(error) => log::warn!("the mouse is not heard: {error:#}"),
        }
    }

    async fn prepare(self: &Rc<Self>, friend: &Friend, shapes: &[Shape]) -> Result<TcpStream> {
        let hello = Hello::Wait { version: VERSION, token: friend.token.clone(), shapes: shapes.to_vec() };
        let mut stream = self.reach(&friend.id, &hello, false).await?;
        match timeout(GREET, wire::read(&mut stream, wire::SHORT)).await?? {
            Answer::Ready { .. } => Ok(stream),
            Answer::Refused { why } => bail!(why),
            _ => bail!("it says something else"),
        }
    }

    /// The hands are there until they come back, over the edge or because somebody wants so.
    async fn steer(self: &Rc<Self>, id: &str, number: u64, tablet: bool, part: Option<f32>, load: Option<&str>) -> Result<()> {
        let since = Instant::now();
        let friend = self.friend(id).context("it is not paired any more")?;
        // The line of the last trip is free in a moment.
        while self.closing.get() && since.elapsed() < FIRST_BEAT {
            sleep(Duration::from_millis(3)).await;
        }
        let _lent = tablet.then(Lent::new);
        let sources = steer::sources(tablet)?;
        if let Some(load) = load.filter(|_| !steer::drags(&sources)) {
            // It was let go already, or hangs on a finger or a pen that stays here.
            return self.word(id, Word::Left { id: load.to_owned() });
        }
        let shapes: Vec<Shape> = sources.iter().map(|s| s.shape.clone()).collect();
        let ready = if tablet { None } else { self.ready.borrow_mut().remove(id) };
        let ready = ready.filter(|r| r.shapes == shapes && r.lives());
        let kept = ready.is_some();
        let mut aspect = 1.0;
        let mut stream = match ready {
            Some(mut ready) => {
                timeout(FIRST_BEAT, ready.stream.write_all(&steer::go(part))).await.context("the connection is stuck")??;
                ready.stream
            }
            None => {
                let hello = Hello::Hands { version: VERSION, token: friend.token, shapes: shapes.clone(), tablet, part };
                let mut stream = self.reach(id, &hello, false).await?;
                let answer = timeout(GREET, wire::read(&mut stream, wire::SHORT)).await.context("it does not answer")?;
                aspect = match answer.context("it does not know how, update chili-shell there")? {
                    Answer::Ready { aspect } => aspect,
                    Answer::Refused { why } if why == OCCUPIED => bail!(why),
                    Answer::Refused { why } => return Err(Unwanted(why).into()),
                    _ => bail!("it says something else"),
                };
                stream
            }
        };
        let glass = sources.iter().find_map(steer::Source::glass);
        let hub = self.hub.clone();
        // The screen may be turned on the way.
        let fit = glass.filter(|_| tablet && aspect.is_finite() && aspect > 0.0).map(|glass| move || Fit::new(glass, aspect, hub.state().transform));
        let view = |change: &dyn Fn(&mut Away)| {
            if let Some(trip) = self.trip.borrow_mut().as_mut().filter(|t| t.number == number) {
                change(&mut trip.view);
            }
            self.publish();
        };
        let first = fit.as_ref().map(|fit| fit().part);
        let (told, mut tells) = unbounded_channel();
        let hold = steer::hold(sources, fit, load.is_some(), move |out| {
            let _ = told.send(out);
        })?;
        if let Some(trip) = self.trip.borrow_mut().as_mut().filter(|t| t.number == number) {
            trip.hold = Some(hold);
        }
        view(&|away| {
            away.part = first;
            away.there = true;
        });
        log::info!("the hands are on {} after {:?}, the line was {}", friend.name, since.elapsed(), if kept { "open" } else { "made" });
        if part.is_none() {
            self.say(&format!("On {}", friend.name), "Ctrl+Alt+Esc comes back", false);
        }
        let end = {
            let (mut reads, mut writes) = stream.split();
            let mut sending = std::pin::pin!(async {
                let mut told = Instant::now();
                let mut home = false;
                while !home {
                    let mut next = timeout(AWAKE, tells.recv()).await.map(|out| out.unwrap_or(Out::Home)).ok();
                    let mut words: Vec<Vec<u8>> = Vec::new();
                    if next.is_none() {
                        words.push(vec![0; steer::HEAD]);
                    }
                    // What has gathered while the line was slow goes at once, and not one after the other.
                    while let Some(out) = next {
                        match out {
                            Out::Batch(bytes) => {
                                if !words.last_mut().is_some_and(|last| steer::join(last, &bytes)) {
                                    words.push(bytes);
                                }
                            }
                            Out::Part(part) => view(&|away| away.part = Some(part)),
                            Out::Held(held) => view(&|away| away.held = held),
                            Out::Home => {
                                home = true;
                                break;
                            }
                        }
                        next = tells.try_recv().ok();
                        let only_a_way = words.len() == 1 && steer::join(&mut words[0].clone(), &words[0]);
                        if next.is_none() && only_a_way && told.elapsed() < PACE {
                            sleep(PACE.saturating_sub(told.elapsed())).await;
                            next = tells.try_recv().ok();
                        }
                    }
                    if !words.is_empty() {
                        told = Instant::now();
                        timeout(NO_BEAT, writes.write_all(&words.concat())).await.context("the connection is stuck")??;
                    }
                }
                anyhow::Ok(None)
            });
            let hearing = async {
                let mut patience = if kept { FIRST_BEAT } else { NO_BEAT };
                loop {
                    let part = timeout(patience, reads.read_f32()).await.context("the connection is lost")?.map_err(|_| anyhow!("it has let the hands go"))?;
                    patience = NO_BEAT;
                    ensure!(part != BUSY, "it is busy with another one, or does not allow it any more");
                    if part == OWN {
                        return anyhow::Ok(None);
                    }
                    // A beat has no place.
                    if part.is_finite() {
                        return anyhow::Ok(Some(part.clamp(0.0, 1.0)));
                    }
                }
            };
            let end = tokio::select! {
                end = &mut sending => end,
                end = hearing => end,
            };
            // Here they are back, whatever the other one still has to say.
            self.closing.set(kept && end.is_ok());
            let brings = if matches!(end, Ok(Some(_))) { self.brought(id) } else { None };
            let trip = self.trip.borrow_mut().take_if(|t| t.number == number);
            if let (Some(hold), true) = (trip.as_ref().and_then(|t| t.hold.as_ref()), brings.is_some()) {
                hold.brings();
            }
            if trip.is_some() {
                drop(trip);
                self.publish();
            }
            if let (Ok(Some(part)), Some(side)) = (&end, self.friend(id).and_then(|f| f.side)) {
                let hangs = brings.is_some();
                self.send(LinkEvent::Enter { side, part: *part, load: brings });
                if hangs {
                    let core = self.clone();
                    self.spawn(async move {
                        let _ = tokio::task::spawn_blocking(steer::until_let_go).await;
                        core.send(LinkEvent::Drop { here: true });
                    });
                }
                // What was being told is told to its end.
                let _ = timeout(FIRST_BEAT, &mut sending).await;
            }
            end
        };
        let end = end.map(|_| ());
        if self.closing.get() {
            let closed = async {
                stream.write_all(&steer::end()).await?;
                while stream.read_f32().await? != DONE {}
                anyhow::Ok(())
            };
            if let Ok(Ok(())) = timeout(FIRST_BEAT, closed).await
                && self.friend(id).is_some_and(|f| f.side.is_some())
            {
                self.ready.borrow_mut().insert(id.to_owned(), Ready { stream, shapes });
            }
            self.closing.set(false);
        }
        end
    }

    /// The hands of another computer come here, now or later.
    async fn host(self: &Rc<Self>, node: &Node, mut stream: TcpStream, shapes: &[Shape], tablet: bool, part: Option<f32>, waits: bool) -> Result<()> {
        if !self.may(&node.id, Right::Hands) {
            return refuse(&mut stream, "Allow its mouse and keys there first, in the settings on the page Devices").await;
        }
        let (tell, mut told) = unbounded_channel();
        let busy = || self.guest.borrow().is_some() || self.trip.borrow().is_some();
        let take = || {
            self.quiet.take();
            *self.guest.borrow_mut() = Some(Guest { id: node.id.clone(), back: tell.clone(), screen: None, moved: None, load: Hung::Nothing });
        };
        let here = Cell::new(false);
        if !waits {
            if busy() {
                return refuse(&mut stream, OCCUPIED).await;
            }
            take();
            here.set(true);
        }
        let worked = Cell::new(false);
        // They are here from now on, for the shell as well.
        let greet = |part: Option<f32>| {
            worked.set(true);
            self.publish();
            if let (Some(part), Some(side)) = (part, self.friend(&node.id).and_then(|f| f.side)) {
                let load = self.brought(&node.id);
                if let Some(guest) = self.guest.borrow_mut().as_mut().filter(|_| load.is_some()) {
                    guest.load = Hung::Held;
                }
                self.send(LinkEvent::Enter { side, part: part.clamp(0.0, 1.0), load });
            } else {
                self.say(&format!("From {}", node.name), if tablet { "Its pen draws here" } else { "Its mouse and keys work here" }, false);
            }
        };
        let leave = |copies: &mut Copies| {
            copies.let_go();
            let guest = if here.replace(false) { self.guest.borrow_mut().take_if(|g| g.id == node.id) } else { None };
            if guest.as_ref().is_some_and(|g| g.load == Hung::Held) {
                self.send(LinkEvent::Drop { here: false });
            }
            if guest.is_some() && worked.get() && !tablet {
                self.rest();
            }
            self.publish();
        };
        let key = (node.id.clone(), tablet);
        let mut copies = self.copies.borrow_mut().remove(&key).filter(|c| c.are(shapes));
        let result = async {
            if copies.is_none() {
                match Copies::new(shapes) {
                    Ok(new) => copies = Some(new),
                    Err(error) => {
                        log::warn!("no devices for {}: {error:#}", node.name);
                        return refuse(&mut stream, &format!("{error:#}")).await;
                    }
                }
                sleep(NEW_DEVICE).await;
            }
            let copies = copies.as_mut().context("no devices")?;
            let glasses = copies.glasses();
            let mut aspect = 1.0;
            if tablet {
                let (wide, screen) = tokio::task::spawn_blocking(move || crate::hyprland::draw_on_focused(&glasses)).await??;
                aspect = wide;
                if let Some(guest) = self.guest.borrow_mut().as_mut() {
                    guest.screen = Some(screen);
                }
            }
            wire::write(&mut stream, &Answer::Ready { aspect }).await?;
            let _drawn = tablet.then(|| Drawn::new(&self.hub));
            if !waits {
                greet(part);
            }
            let (mut reads, mut writes) = stream.split();
            let playing = async {
                let mut bytes = Vec::new();
                loop {
                    let mut head = [0; steer::HEAD];
                    let patience = if here.get() { NO_BEAT } else { SILENCE };
                    timeout(patience, reads.read_exact(&mut head)).await.context("the connection is lost")??;
                    bytes.resize(steer::rest_of(head), 0);
                    timeout(NO_BEAT, reads.read_exact(&mut bytes)).await.context("the connection is lost")??;
                    // It may have been forbidden in the meantime.
                    ensure!(self.may(&node.id, Right::Hands), "it is not allowed any more");
                    match head[0] {
                        // Those who come over from where the own hands are bring them back.
                        steer::GO if busy() && !self.trip.borrow().as_ref().is_some_and(|t| t.view.id == node.id && !t.view.tablet) => {
                            let _ = tell.send(BUSY);
                        }
                        steer::GO => {
                            self.end_trip();
                            take();
                            here.set(true);
                            let _ = tell.send(f32::NAN);
                            greet(steer::part_of(&bytes));
                        }
                        steer::END => {
                            leave(copies);
                            let _ = tell.send(DONE);
                        }
                        device if here.get() && !bytes.is_empty() => {
                            // They may be on their way home already, and the own mouse on its way there.
                            let mut guest = self.guest.borrow_mut();
                            if let Some(guest) = guest.as_mut().filter(|g| g.id == node.id) {
                                if steer::moves(&bytes) {
                                    guest.moved = Some(Instant::now());
                                }
                                if guest.load == Hung::Nothing {
                                    copies.play(device, &bytes)?;
                                } else {
                                    let (rest, let_go) = steer::carried(&bytes, guest.load == Hung::Falls);
                                    copies.play(device, &rest)?;
                                    if let_go && guest.load == Hung::Held {
                                        guest.load = Hung::Falls;
                                        self.send(LinkEvent::Drop { here: true });
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            };
            let telling = async {
                loop {
                    let part = match timeout(BEAT, told.recv()).await {
                        Ok(part) => part.context("the hands were sent back")?,
                        Err(_) if here.get() => f32::NAN,
                        Err(_) => continue,
                    };
                    timeout(NO_BEAT, writes.write_f32(part)).await??;
                }
            };
            tokio::select! {
                end = playing => end,
                end = telling => end,
            }
        }
        .await;
        if let Some(mut copies) = copies {
            leave(&mut copies);
            // They stay for the next time, if there may be one.
            if self.may(&node.id, Right::Hands) {
                self.copies.borrow_mut().insert(key, copies);
            }
        } else if here.get() {
            self.guest.borrow_mut().take_if(|g| g.id == node.id);
            self.publish();
        }
        result
    }

    /// The pointer that the hands have left is of no use until somebody touches the mouse here.
    fn rest(self: &Rc<Self>) {
        let (told, mut tells) = unbounded_channel();
        match steer::when_touched(move || {
            let _ = told.send(());
        }) {
            Ok(stop) => {
                *self.quiet.borrow_mut() = Some(stop);
                let core = self.clone();
                self.spawn(async move {
                    // Another one may listen already, and then nobody tells.
                    if tells.recv().await.is_some() && core.quiet.take().is_some() {
                        core.publish();
                    }
                });
            }
            Err(error) => log::warn!("the mouse is not heard: {error:#}"),
        }
    }

    // The screen.

    fn view(self: &Rc<Self>, id: &str) -> Result<()> {
        ensure!(!self.locked.get(), "the screen is locked");
        ensure!(self.lanes.borrow().get(id).is_some_and(|l| l.online), "{} is not there", self.name(id));
        ensure!(!self.friend(id).is_some_and(|f| f.phone), "a phone does not show its screen");
        ensure!(self.watcher.borrow().as_ref().is_none_or(|w| w.id != id), "it sees this one now, and would see itself");
        screen::can_view()?;
        // It comes with the screen.
        self.hears.borrow_mut().take_if(|e| e.id == id).iter().for_each(Ear::end);
        let number = self.sights.get() + 1;
        self.sights.set(number);
        let core = self.clone();
        let (to, name) = (id.to_owned(), self.name(id));
        let task = self.spawn(async move {
            let mut last = None;
            let mut first = true;
            // The pointer could not be drawn here.
            let plain = Cell::new(false);
            loop {
                match core.watch(&to, number, &name, first, &mut last, &plain).await {
                    Ok(true) => first = false,
                    Ok(false) => break,
                    Err(error) => {
                        core.say(&format!("No screen of {name}"), &format!("{error:#}"), true);
                        break;
                    }
                }
            }
            if core.view.borrow_mut().take_if(|v| v.number == number).is_some() {
                core.leave_view(&to);
            }
        });
        *self.view.borrow_mut() = Some(Sight { number, id: id.to_owned(), there: false, screen: String::new(), filmed: None, task: Some(task), stop: Rc::default(), again: Rc::default() });
        self.publish();
        Ok(())
    }

    /// The sound of another computer is heard here from now on.
    fn listen_to(self: &Rc<Self>, id: &str) -> Result<()> {
        ensure!(self.lanes.borrow().get(id).is_some_and(|l| l.online), "{} is not there", self.name(id));
        ensure!(!self.friend(id).is_some_and(|f| f.phone), "a phone does not give its sound");
        ensure!(self.view.borrow().as_ref().is_none_or(|v| v.id != id), "its sound comes with its screen");
        ensure!(self.casts.borrow().as_ref().is_none_or(|c| c.id != id), "it hears this one now, and would hear itself");
        let number = self.sights.get() + 1;
        self.sights.set(number);
        let core = self.clone();
        let (to, name) = (id.to_owned(), self.name(id));
        let task = self.spawn(async move {
            let mut left = AGAIN;
            loop {
                let there = Cell::new(false);
                match core.hear(&to, number, &there).await {
                    Ok(()) => break,
                    // The network has gone for a moment.
                    Err(error) if there.get() || left < AGAIN && left > 0 && !error.is::<Unwanted>() => {
                        log::info!("the sound of {name} is asked for again: {error:#}");
                        left = if there.get() { AGAIN - 1 } else { left - 1 };
                        sleep(HUM).await;
                    }
                    Err(error) => {
                        core.say(&format!("No sound of {name}"), &format!("{error:#}"), true);
                        break;
                    }
                }
            }
            core.hears.borrow_mut().take_if(|e| e.number == number);
            core.publish();
        });
        let old = self.hears.borrow_mut().replace(Ear { number, id: id.to_owned(), there: false, task: Some(task), stop: Rc::default() });
        old.iter().for_each(Ear::end);
        self.publish();
        Ok(())
    }

    /// Plays it until the other computer has enough.
    async fn hear(self: &Rc<Self>, id: &str, number: u64, there: &Cell<bool>) -> Result<()> {
        ensure!(tokio::task::spawn_blocking(screen::own).await?, Unwanted("chili-view does not run here: is ffmpeg there?".into()));
        let friend = self.friend(id).context("it is not paired any more")?;
        let mut stream = self.reach(id, &Hello::Hear { version: VERSION, token: friend.token }, false).await?;
        let answer = timeout(screen::BEGINS, wire::read(&mut stream, wire::SHORT)).await.context("it does not answer")?;
        match answer.map_err(|_| Unwanted("it does not know how, update chili-shell there".into()))? {
            Answer::Welcome => {}
            Answer::Refused { why } => bail!(Unwanted(why)),
            _ => bail!("it says something else"),
        }
        let mut player = screen::play().spawn()?;
        let mut input = player.stdin.take().context("the player does not listen")?;
        there.set(true);
        if let Some(ear) = self.hears.borrow_mut().as_mut().filter(|e| e.number == number) {
            ear.there = true;
        }
        self.publish();
        loop {
            let piece = match timeout(NO_HUM, piece(&mut stream)).await.context("nothing comes")? {
                Ok(piece) => piece,
                // It has hung up.
                Err(error) if error.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == std::io::ErrorKind::UnexpectedEof) => return Ok(()),
                Err(error) => return Err(error),
            };
            if piece[0] == SOUND {
                input.write_all(&piece[1..]).await.context("the sound is not played")?;
            }
        }
    }

    /// Another computer plays the sound of this one, which is silent meanwhile.
    async fn sound(self: &Rc<Self>, node: &Node, mut stream: TcpStream) -> Result<()> {
        let asked = self.granted.borrow().as_ref().is_some_and(|(id, at)| *id == node.id && at.elapsed() < GRANT);
        // The last line may be dead, and nobody has seen it here.
        let granted = asked || self.casts.borrow().as_ref().is_some_and(|c| c.id == node.id);
        if !granted && !self.may(&node.id, Right::Screen) {
            return refuse(&mut stream, "Allow it to see and hear the screen there first, in the settings on the page Devices").await;
        }
        if self.hears.borrow().as_ref().is_some_and(|e| e.id == node.id) || self.watcher.borrow().as_ref().is_some_and(|w| w.id == node.id) {
            return refuse(&mut stream, "It would hear itself, or hears it with the screen").await;
        }
        // It asks again after the network was gone.
        self.silence(&node.id).await;
        if self.casts.borrow().is_some() {
            return refuse(&mut stream, "Another one hears it now").await;
        }
        let number = self.sights.get() + 1;
        self.sights.set(number);
        let stop = Rc::new(Notify::new());
        *self.casts.borrow_mut() = Some(Ear { number, id: node.id.clone(), there: false, task: None, stop: stop.clone() });
        let end = tokio::select! {
            end = self.pour(node, &mut stream, number) => end,
            () = stop.notified() => {
                self.granted.take();
                Ok(())
            }
        };
        if end.is_err() && granted {
            // It may come back.
            *self.granted.borrow_mut() = Some((node.id.clone(), Instant::now()));
        }
        self.casts.borrow_mut().take_if(|e| e.number == number);
        self.publish();
        end
    }

    async fn pour(self: &Rc<Self>, node: &Node, stream: &mut TcpStream, number: u64) -> Result<()> {
        let elsewhere = match tokio::task::spawn_blocking(|| screen::Elsewhere::new(true)).await? {
            Ok(elsewhere) => elsewhere,
            Err(error) => return refuse(stream, &format!("{error:#}")).await,
        };
        let mut ear = screen::listen(Some(screen::Elsewhere::SINK)).spawn()?;
        let mut sound = ear.stdout.take().context("nothing is heard")?;
        wire::write(stream, &Answer::Welcome).await?;
        screen::hurry(stream);
        if let Some(ear) = self.casts.borrow_mut().as_mut().filter(|e| e.number == number) {
            ear.there = true;
        }
        self.publish();
        self.say(&node.name, "It plays the sound of this computer", false);
        let (mut reads, mut writes) = stream.split();
        let pouring = async {
            let mut bytes = vec![0; 1920];
            loop {
                let got = match timeout(HUM, sound.read(&mut bytes)).await {
                    Ok(Ok(0)) => bail!("nothing is heard any more"),
                    Ok(got) => got?,
                    Err(_) => 0,
                };
                let whole = [&(got as u32 + 1).to_be_bytes()[..], &[SOUND], &bytes[..got]].concat();
                timeout(screen::STUCK, writes.write_all(&whole)).await.context("the connection is stuck")??;
            }
        };
        let mut nothing = [0; 1];
        let end = tokio::select! {
            end = pouring => end,
            // It says nothing more, and only goes.
            end = reads.read(&mut nothing) => end.map(|_| ()).map_err(Into::into),
        };
        drop(elsewhere);
        end
    }

    /// This computer hears nothing of that one any more, and waits until it is so.
    async fn silence(&self, id: &str) {
        let is = || self.casts.borrow().as_ref().is_some_and(|c| c.id == id);
        if is() {
            self.casts.borrow().iter().for_each(Ear::end);
            let since = Instant::now();
            while is() && since.elapsed() < GREET {
                sleep(Duration::from_millis(10)).await;
            }
        }
    }

    /// Asks another computer to play the sound of this one.
    fn cast(self: &Rc<Self>, id: &str) -> Result<()> {
        ensure!(self.hears.borrow().as_ref().is_none_or(|e| e.id != id), "its sound is heard here now");
        ensure!(self.watcher.borrow().as_ref().is_none_or(|w| w.id != id), "it hears this one with the screen");
        ensure!(!self.friend(id).is_some_and(|f| f.phone), "a phone does not play it");
        self.word(id, Word::Play)?;
        *self.granted.borrow_mut() = Some((id.to_owned(), Instant::now()));
        let (core, id) = (self.clone(), id.to_owned());
        self.spawn(async move {
            sleep(REACH).await;
            // It only hears the word, and does not answer it.
            if core.granted.borrow().as_ref().is_some_and(|(to, at)| *to == id && at.elapsed() >= REACH) && core.casts.borrow().is_none() {
                core.granted.take();
                core.say(&format!("{} does not play it", core.name(&id)), "Allow this one to control it there, and see that both have this version", true);
            }
        });
        Ok(())
    }

    /// The hands do not stay on a computer that is not seen any more.
    fn leave_view(self: &Rc<Self>, id: &str) {
        if self.trip.borrow().as_ref().is_some_and(|t| t.view.id == id && !t.view.tablet) {
            self.end_trip();
        }
        self.publish();
    }

    /// Shows the screen of another computer until its window is closed, or until it is wanted in
    /// another way: then the answer is yes.
    async fn watch(self: &Rc<Self>, id: &str, number: u64, name: &str, first: bool, last: &mut Option<Window>, plain: &Cell<bool>) -> Result<bool> {
        let friend = self.friend(id).context("it is not paired any more")?;
        let again = self.view.borrow().as_ref().filter(|v| v.number == number).map(|v| v.again.clone()).context("it is closed")?;
        let size = tokio::task::spawn_blocking(crate::hyprland::focused).await??.size;
        let how = self.stream.get();
        let ping = self.lanes.borrow().get(id).and_then(|l| l.pings.iter().min().copied());
        // Without it the pointer is a part of the video, as it is with an older one.
        let own = !plain.get() && tokio::task::spawn_blocking(screen::own).await?;
        let mut point = if own || plain.get() {
            None
        } else {
            self.pointer_of(id, friend.token.clone()).await.inspect_err(|error| log::info!("the pointer comes with the video: {error:#}")).ok()
        };
        let hello = Hello::Screen { version: VERSION, token: friend.token.clone(), size, rate: screen::rate(size, ping, how.quality), stream: how, pointer: point.is_some(), own };
        let mut stream = self.reach(id, &hello, false).await?;
        let answer = timeout(screen::BEGINS, wire::read(&mut stream, wire::SHORT)).await.context("it does not answer")?;
        let pieces = match answer.context("it does not know how, update chili-shell there")? {
            Answer::Welcome => false,
            Answer::Pieces => true,
            Answer::Refused { why } => bail!(why),
            _ => bail!("it says something else"),
        };
        if pieces {
            match self.pointer_of(id, friend.token).await {
                Ok(told) => point = Some(told),
                Err(error) => {
                    // This video has no pointer in it, and the other one has.
                    log::info!("the pointer comes with the video: {error:#}");
                    plain.set(true);
                    return Ok(true);
                }
            }
        }
        let script = screen::script()?;
        let mut window = if pieces { screen::show(name, how).spawn()? } else { screen::picture(name, &script, how).spawn().context("mpv")? };
        let mut input = window.stdin.take().context("the window does not listen")?;
        if let Some(old) = last.take() {
            self.spawn(async move {
                sleep(OVERLAP).await;
                drop(old);
            });
        }
        if let Some(view) = self.view.borrow_mut().as_mut().filter(|v| v.number == number) {
            view.there = true;
        }
        self.publish();
        if first
            && self.trip.borrow().is_none()
            && let Err(error) = self.set_out(id, false, None, None)
        {
            log::info!("the screen of {name} is only seen: {error:#}");
        }
        let sound = how.sound != Sound::There;
        let pointing = async {
            match point {
                Some(point) => {
                    let end = pointed(point).await;
                    log::info!("the pointer comes with the video from now on: {end:?}");
                }
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            _ = window.wait() => return Ok(false),
            () = again.notified() => {}
            () = pointing => plain.set(true),
            // When the window is closed first, it is no trouble that nobody reads.
            end = async { if pieces { share(&mut stream, &mut input, sound).await } else { split(&mut stream, &mut input, sound.then_some(&*script)).await } } => match timeout(Duration::from_millis(500), window.wait()).await {
                Ok(_) => return Ok(false),
                Err(_) => {
                    end?;
                    bail!("it does not show it any more")
                }
            },
        }
        *last = Some((window, input));
        Ok(true)
    }

    /// Another computer sees the screen of this one until one of them has enough.
    /// Tells another computer where the pointer is and how it looks.
    async fn point(self: &Rc<Self>, node: &Node, mut stream: TcpStream) -> Result<()> {
        if !self.may(&node.id, Right::Screen) {
            return refuse(&mut stream, "It may not see the screen").await;
        }
        let filmed = self.watcher.borrow().as_ref().filter(|w| w.id == node.id).and_then(|w| w.filmed.clone());
        let (shown, rim) = match filmed {
            Some(filmed) => filmed,
            None => (tokio::task::spawn_blocking(crate::hyprland::focused).await??, RIM as i32),
        };
        let (mut hears, tells) = tokio::net::UnixStream::pair()?;
        let tells = tells.into_std()?;
        tells.set_nonblocking(false)?;
        std::thread::Builder::new().name("chili-pointer".into()).spawn(move || {
            if let Err(error) = pointer::tell(&shown, rim, tells) {
                log::info!("the pointer is not told any more: {error:#}");
            }
        })?;
        let mut bytes = vec![0; 16 * 1024];
        // Whether it can be told is known only now.
        let got = match timeout(GREET / 2, hears.read(&mut bytes)).await {
            Ok(Ok(got)) if got > 0 => got,
            _ => return refuse(&mut stream, "The pointer can not be told there").await,
        };
        wire::write(&mut stream, &Answer::Welcome).await?;
        let (mut reads, mut writes) = stream.split();
        writes.write_all(&bytes[..got]).await?;
        let mut nothing = [0; 1];
        let allowed = async {
            while self.may(&node.id, Right::Screen) {
                sleep(Duration::from_millis(500)).await;
            }
        };
        tokio::select! {
            end = tokio::io::copy(&mut hears, &mut writes) => end.map(|_| ()).map_err(Into::into),
            _ = reads.read(&mut nothing) => Ok(()),
            () = allowed => Ok(()),
        }
    }

    /// Asks for the pointer of its screen, if it can tell it.
    async fn pointer_of(self: &Rc<Self>, id: &str, token: String) -> Result<TcpStream> {
        let mut stream = self.reach(id, &Hello::Pointer { version: VERSION, token }, false).await?;
        welcomed(&mut stream).await?;
        Ok(stream)
    }

    async fn show(self: &Rc<Self>, node: &Node, mut stream: TcpStream, asked: Asked) -> Result<()> {
        if !self.may(&node.id, Right::Screen) {
            return refuse(&mut stream, "Allow it to see the screen there first, in the settings on the page Devices").await;
        }
        // It wants to see it in another way, and the last video may not have ended yet.
        let old = self.watcher.borrow().as_ref().filter(|w| w.id == node.id).map(|w| w.stop.clone());
        if let Some(old) = old {
            old.notify_one();
            let since = Instant::now();
            while self.watcher.borrow().is_some() && since.elapsed() < GREET {
                sleep(Duration::from_millis(10)).await;
            }
        }
        if self.watcher.borrow().is_some() {
            return refuse(&mut stream, "Another one sees it now").await;
        }
        if self.view.borrow().as_ref().is_some_and(|v| v.id == node.id) {
            return refuse(&mut stream, "It sees this one now, and would see itself").await;
        }
        if let Err(error) = screen::can_show() {
            return refuse(&mut stream, &format!("{error:#}")).await;
        }
        if self.hub.state().server {
            // Screens that are off can not be filmed, and take a moment to light up.
            self.hub.request_server(chili_ipc::Switch::Off);
            sleep(LIGHTS).await;
        }
        self.silence(&node.id).await;
        let number = self.sights.get() + 1;
        self.sights.set(number);
        let stop = Rc::new(Notify::new());
        *self.watcher.borrow_mut() = Some(Sight { number, id: node.id.clone(), there: false, screen: String::new(), filmed: None, task: None, stop: stop.clone(), again: Rc::default() });
        let result = tokio::select! {
            end = self.film(node, stream, asked) => end,
            () = stop.notified() => Ok(()),
        };
        if self.watcher.borrow_mut().take_if(|w| w.number == number).is_some_and(|w| w.there) {
            self.unseen.set(Some(Instant::now()));
            let (core, name) = (self.clone(), node.name.clone());
            self.spawn(async move {
                // It may only begin anew.
                sleep(ANEW).await;
                if core.watcher.borrow().is_none() && core.unseen.get().is_some_and(|at| at.elapsed() >= ANEW) {
                    core.say(&name, "It does not see this screen any more", false);
                }
            });
        }
        self.publish();
        let core = self.clone();
        self.spawn(async move {
            sleep(ANEW).await;
            if core.watcher.borrow().is_none() {
                core.extra.take();
            }
        });
        result
    }

    /// The screen without a monitor: the one that is there, or a new one.
    async fn extra(&self, size: [u32; 2], frames: u32, alone: bool) -> Result<Shown> {
        if let Some(old) = self.extra.borrow().as_ref() {
            return Ok(old.shown.clone());
        }
        let new = tokio::task::spawn_blocking(move || screen::Virtual::new(size, frames, alone)).await??;
        let shown = new.shown.clone();
        *self.extra.borrow_mut() = Some(new);
        Ok(shown)
    }

    /// Sends the pieces of a video that this program makes, and of the sound.
    async fn film_own(self: &Rc<Self>, node: &Node, stream: &mut TcpStream, asked: &Asked) -> Result<()> {
        let Asked { size, rate, how, .. } = *asked;
        // One that is not wanted any more goes first: the monitors may be off because of it.
        let old = self.extra.borrow_mut().take_if(|old| how.screen == Screen::Same || !old.is(size, how.frames, how.screen == Screen::Only));
        if let Some(old) = old {
            tokio::task::spawn_blocking(|| old.end()).await?;
        }
        let monitor = async || tokio::task::spawn_blocking(screen::monitor).await?;
        let (filmed, rim, rimmed) = match how.screen {
            Screen::Same => {
                let here = monitor().await?;
                (here.clone(), RIM as i32, here.name)
            }
            Screen::Second => {
                // The monitor may be unplugged.
                let here = monitor().await.map(|here| here.name).unwrap_or_default();
                (self.extra(size, how.frames, false).await?, 0, here)
            }
            Screen::Only => (self.extra(size, how.frames, true).await?, 0, String::new()),
        };
        let mut camera = screen::film(&filmed, rim, size, rate, how).spawn()?;
        let mut video = camera.stdout.take().context("the camera says nothing")?;
        // Whether the card can do it is known only now.
        let first = timeout(screen::BEGINS / 2, piece(&mut video)).await.context("the screen can not be filmed")??;
        if let Some(watcher) = self.watcher.borrow_mut().as_mut() {
            (watcher.there, watcher.screen, watcher.filmed) = (true, rimmed, Some((filmed, rim)));
        }
        wire::write(stream, &Answer::Pieces).await?;
        screen::hurry(stream);
        self.seen_by(node);
        let elsewhere = if how.sound == Sound::Here {
            tokio::task::spawn_blocking(|| screen::Elsewhere::new(false)).await?.inspect_err(|error| log::warn!("{error:#}")).ok()
        } else {
            None
        };
        let mut ear = (how.sound != Sound::There).then(|| screen::listen(elsewhere.as_ref().map(|_| screen::Elsewhere::SINK)).spawn()).transpose().unwrap_or_default();
        let sound = ear.as_mut().and_then(|e| e.stdout.take());
        // Not more than one of each waits here.
        let (gives, mut given) = tokio::sync::mpsc::channel::<Vec<u8>>(1);
        let _ = gives.try_send(first);
        let filming = async {
            loop {
                gives.send(piece(&mut video).await.context("the screen is not filmed any more")?).await?;
            }
            #[allow(unreachable_code)]
            anyhow::Ok(())
        };
        let hearing = async {
            if let Some(mut sound) = sound {
                let mut bytes = vec![0; 1920];
                while let Ok(got @ 1..) = sound.read(&mut bytes).await {
                    if gives.send([&[SOUND], &bytes[..got]].concat()).await.is_err() {
                        break;
                    }
                }
            }
            std::future::pending::<()>().await;
        };
        let (mut reads, mut writes) = stream.split();
        let sending = async {
            while let Some(piece) = given.recv().await {
                let whole = [&(piece.len() as u32).to_be_bytes()[..], &piece].concat();
                timeout(screen::STUCK, writes.write_all(&whole)).await.context("the connection is stuck")??;
            }
            anyhow::Ok(())
        };
        let mut nothing = [0; 1];
        tokio::select! {
            end = filming => end,
            end = sending => end,
            () = hearing => Ok(()),
            // It says nothing more, and only goes.
            _ = reads.read(&mut nothing) => Ok(()),
        }
    }

    fn seen_by(self: &Rc<Self>, node: &Node) {
        self.publish();
        if self.unseen.take().is_none_or(|at| at.elapsed() >= ANEW) {
            self.say(&node.name, "It sees this screen", false);
        }
    }

    async fn film(self: &Rc<Self>, node: &Node, mut stream: TcpStream, asked: Asked) -> Result<()> {
        if asked.own && tokio::task::spawn_blocking(screen::own).await? {
            let end = self.film_own(node, &mut stream, &asked).await;
            let began = self.watcher.borrow().as_ref().is_some_and(|w| w.there);
            match end {
                Err(error) if !began && asked.how.screen == Screen::Same => log::warn!("it is filmed in the old way: {error:#}"),
                Err(error) if !began => return refuse(&mut stream, &format!("No other screen can be made there: {error:#}")).await,
                end => return end,
            }
        }
        if asked.how.screen != Screen::Same {
            return refuse(&mut stream, "Only chili-view shows another screen, and it does not run on both: is ffmpeg there?").await;
        }
        let Asked { size, rate, how, pointer: apart, .. } = asked;
        let shown = tokio::task::spawn_blocking(crate::hyprland::focused).await??;
        let _apart = if apart { tokio::task::spawn_blocking(screen::Apart::new).await?? } else { None };
        let mut recorder = screen::record(shown.place, size, rate, how, !apart).spawn()?;
        let mut video = recorder.stdout.take().context("the recorder says nothing")?;
        let mut bytes = vec![0; 64 * 1024];
        // Whether the card can do it is known only now.
        let first = timeout(screen::BEGINS - Duration::from_secs(2), video.read(&mut bytes)).await;
        let mut got = match first {
            Ok(Ok(got)) if got > 0 => got,
            _ => return refuse(&mut stream, "The screen can not be recorded there").await,
        };
        wire::write(&mut stream, &Answer::Welcome).await?;
        screen::hurry(&stream);
        if let Some(watcher) = self.watcher.borrow_mut().as_mut() {
            watcher.there = true;
            watcher.screen = shown.name;
        }
        self.seen_by(node);
        let _hush = if how.sound == Sound::Here { tokio::task::spawn_blocking(screen::Hush::new).await? } else { None };
        let (mut reads, mut writes) = stream.split();
        let sending = async {
            while got > 0 {
                timeout(screen::STUCK, writes.write_all(&bytes[..got])).await.context("the connection is stuck")??;
                got = video.read(&mut bytes).await?;
            }
            anyhow::Ok(())
        };
        let mut nothing = [0; 1];
        tokio::select! {
            end = sending => end,
            // It says nothing more, and only goes.
            _ = reads.read(&mut nothing) => Ok(()),
        }
    }

    // Files.

    fn offer(&self, to: &str, path: PathBuf) -> Result<()> {
        let about = std::fs::metadata(&path).with_context(|| path.display().to_string())?;
        ensure!(about.is_file(), "only files can be sent");
        let name = path.file_name().context("it has no name")?.to_string_lossy().into_owned();
        let id = book::random()?;
        self.word(to, Word::Offer { id: id.clone(), name: name.clone(), size: about.len() })?;
        self.say(&format!("Offered to {}", self.name(to)), &name, false);
        self.offers.borrow_mut().insert(id, Offer { to: to.into(), path, name });
        Ok(())
    }

    /// The shell asks what is to be done with it.
    fn offered(&self, from: &str, id: String, name: &str, size: u64) -> Result<()> {
        let name = files::plain(name);
        let things = vec![Thing { name: name.clone(), size, folder: false }];
        loads::fits(&Load { id: id.clone(), files: things.clone(), ..Load::default() })?;
        let dir = loads::place(&id)?;
        {
            let mut parcels = self.parcels.borrow_mut();
            ensure!(!parcels.contains_key(&id), "it was offered already");
            ensure!(parcels.len() < PARCELS, "too many files are offered");
            let path = dir.join(&name).to_string_lossy().into_owned();
            let told = Parcel { id: id.clone(), from: self.name(from), name, size, path, to: None, stage: Stage::Offered };
            parcels.insert(id.clone(), Arrival { from: from.to_owned(), told, things, dir, begun: false, stop: Rc::default() });
        }
        self.tell_parcel(&id, |_| {});
        Ok(())
    }

    /// Changes what is known of a file, and tells it to the shell.
    fn tell_parcel(&self, id: &str, change: impl FnOnce(&mut Arrival)) {
        let told = self.parcels.borrow_mut().get_mut(id).map(|parcel| {
            change(parcel);
            parcel.told.clone()
        });
        if let Some(parcel) = told {
            self.send(LinkEvent::Parcel { parcel });
        }
    }

    fn drop_parcels(&self, which: impl Fn(&Arrival) -> bool) {
        let mut gone = Vec::new();
        self.parcels.borrow_mut().retain(|id, parcel| {
            let goes = which(parcel);
            if goes {
                parcel.stop.notify_one();
                gone.push(id.clone());
            }
            !goes
        });
        for id in gone {
            self.send(LinkEvent::Forgotten { id });
        }
    }

    /// It is wanted, and is saved in this folder or waits for one.
    fn want(self: &Rc<Self>, id: &str, to: Option<PathBuf>) -> Result<()> {
        let stage = {
            let mut parcels = self.parcels.borrow_mut();
            let parcel = parcels.get_mut(id).context("it is not offered any more")?;
            if let Some(to) = to {
                parcel.told.to = Some(to.to_string_lossy().into_owned());
            }
            parcel.told.stage.clone()
        };
        let (core, id) = (self.clone(), id.to_owned());
        match stage {
            Stage::Offered | Stage::Failed { .. } => {
                self.tell_parcel(&id, |p| {
                    p.begun = false;
                    p.told.stage = Stage::Coming { part: 0.0 };
                });
                self.spawn(async move { core.call_for(&id).await });
            }
            Stage::Coming { .. } => self.tell_parcel(&id, |_| {}),
            Stage::Here => {
                self.spawn(async move { core.put_away(&id).await });
            }
            Stage::Saved => {}
        }
        Ok(())
    }

    /// Tells the other one that its file may come, and waits for the first of it.
    async fn call_for(&self, id: &str) {
        let Some(from) = self.parcels.borrow().get(id).map(|p| p.from.clone()) else { return };
        let since = Instant::now();
        // The line to a phone may be made just now.
        while let Err(error) = self.word(&from, Word::Take { id: id.to_owned() }) {
            if since.elapsed() > REACH + RETRY {
                self.fail(id, &format!("{error:#}"));
                return;
            }
            if let Some(lane) = self.lanes.borrow().get(&from) {
                lane.wake.notify_one();
            }
            sleep(Duration::from_millis(500)).await;
        }
        sleep(BEGINS).await;
        let silent = self.parcels.borrow().get(id).is_some_and(|p| !p.begun && matches!(p.told.stage, Stage::Coming { .. }));
        if silent {
            self.fail(id, &format!("{} does not send it", self.name(&from)));
        }
    }

    fn fail(&self, id: &str, why: &str) {
        log::warn!("an offered file: {why}");
        self.tell_parcel(id, |p| p.told.stage = Stage::Failed { why: why.to_owned() });
    }

    /// Moves a file that is here to the folder that was chosen.
    async fn put_away(&self, id: &str) {
        let Some((dir, to)) = self.parcels.borrow().get(id).and_then(|p| Some((p.dir.clone(), PathBuf::from(p.told.to.clone()?)))) else { return };
        match loads::keep(&dir, &to).await {
            Ok(names) => self.tell_parcel(id, |p| {
                if let Some(path) = names.first() {
                    p.told.path = path.to_string_lossy().into_owned();
                }
                p.told.stage = Stage::Saved;
            }),
            Err(error) => {
                // It is still here, and another folder may do.
                self.say("Not saved", &format!("{error:#}"), true);
                self.tell_parcel(id, |p| {
                    p.told.to = None;
                    p.told.stage = Stage::Here;
                });
            }
        }
    }

    /// Asks for the folder if it is to be chosen, and saves them there.
    async fn save(self: &Rc<Self>, ids: &[String], choose: bool) -> Result<()> {
        let to = if choose {
            let Some(to) = files::pick("Save to", true).await? else { return Ok(()) };
            to
        } else {
            files::downloads().await?
        };
        for id in ids {
            self.want(id, Some(to.clone()))?;
        }
        Ok(())
    }

    fn refuse_parcel(&self, id: &str) {
        let Some(parcel) = self.parcels.borrow_mut().remove(id) else { return };
        parcel.stop.notify_one();
        if parcel.told.stage == Stage::Here {
            self.spawn(async move {
                let _ = tokio::fs::remove_dir_all(&parcel.dir).await;
            });
        }
        self.send(LinkEvent::Forgotten { id: id.to_owned() });
    }

    /// Sends the bytes of a file that was taken.
    async fn give(self: &Rc<Self>, id: &str, offer: &Offer) -> Result<()> {
        let friend = self.friend(&offer.to).context("it is not paired any more")?;
        let mut file = tokio::fs::File::open(&offer.path).await?;
        let mut stream = self.reach(&offer.to, &Hello::File { version: VERSION, token: friend.token, id: id.into() }, true).await?;
        welcomed(&mut stream).await?;
        tokio::io::copy(&mut file, &mut stream).await?;
        stream.shutdown().await?;
        match timeout(SILENCE, wire::read(&mut stream, wire::SHORT)).await?? {
            Answer::Got => Ok(()),
            _ => bail!("it was not saved"),
        }
    }

    async fn take(&self, node: &Node, id: &str, mut stream: TcpStream) -> Result<()> {
        let known = self.parcels.borrow_mut().get_mut(id).filter(|p| p.from == node.id && !p.begun && matches!(p.told.stage, Stage::Coming { .. })).map(|p| {
            p.begun = true;
            (p.things.clone(), p.dir.clone(), p.stop.clone())
        });
        let Some((things, dir, stop)) = known else {
            return refuse(&mut stream, "Nobody waits for it").await;
        };
        let told = Cell::new(Instant::now());
        let tell = |part: f32| {
            if told.get().elapsed() > Duration::from_millis(60) {
                told.set(Instant::now());
                self.tell_parcel(id, |p| p.told.stage = Stage::Coming { part: part.min(0.999) });
            }
        };
        let comes = async {
            wire::write(&mut stream, &Answer::Welcome).await?;
            loads::take(&things, &dir, &mut stream, tell).await
        };
        let came = tokio::select! {
            came = comes => came,
            () = stop.notified() => {
                let _ = tokio::fs::remove_dir_all(&dir).await;
                return refuse(&mut stream, "It is not wanted any more").await;
            }
        };
        if let Err(error) = came {
            let _ = tokio::fs::remove_dir_all(&dir).await;
            self.fail(id, &format!("{error:#}"));
            return refuse(&mut stream, "It was not saved").await;
        }
        // It is here, whether the other one still hears that or not.
        let heard = wire::write(&mut stream, &Answer::Got).await;
        if self.parcels.borrow().get(id).is_some_and(|p| p.told.to.is_some()) {
            self.put_away(id).await;
        } else {
            self.tell_parcel(id, |p| p.told.stage = Stage::Here);
        }
        heard
    }

    // What the pointer carries.

    /// Another computer is about to bring this.
    fn awaits(&self, from: &str, mut load: Load) -> Result<()> {
        ensure!(!self.locked.get(), "the screen is locked there");
        // Its hands come here, or the own ones come back from there.
        let home = self.trip.borrow().as_ref().is_some_and(|t| t.view.id == from);
        ensure!(home || self.may(from, Right::Hands), "its mouse is not allowed there");
        loads::fits(&load)?;
        if let Some(own) = self.given.borrow_mut().get_mut(&load.id).filter(|g| g.to == from) {
            // It comes back, and is here all the time.
            if let Some(task) = own.task.take() {
                task.abort();
            }
            load = own.load.clone();
        } else {
            load.paths = Vec::new();
            if !load.files.is_empty() {
                ensure!(self.may(from, Right::Files), "its files are not allowed there");
                let dir = loads::place(&load.id)?;
                load.paths = loads::tops(&dir, &load.files);
                let mut arriving = self.arriving.borrow_mut();
                arriving.retain(|_, a| !a.done);
                arriving.insert(load.id.clone(), Arriving { from: from.to_owned(), files: load.files.clone(), dir, done: false, keep: false });
            }
        }
        *self.coming.borrow_mut() = Some(Coming { from: from.to_owned(), load, at: Instant::now() });
        Ok(())
    }

    /// What the hands of this computer have brought with them.
    fn brought(&self, from: &str) -> Option<Load> {
        self.coming.take().filter(|c| c.from == from && c.at.elapsed() < BRINGS).map(|c| c.load)
    }

    /// Goes over the edge with a load, if the other one takes it.
    async fn carry(self: &Rc<Self>, id: &str, part: f32, mut load: Load) -> Result<()> {
        let back = self.arriving.borrow().get(&load.id).is_some_and(|a| a.from == id) || !load.id.is_empty() && load.files.is_empty();
        let mut files = Vec::new();
        let told = if back {
            Load { id: load.id.clone(), title: load.title.clone(), link: load.link.clone(), text: load.text.clone(), html: load.html.clone(), ..Load::default() }
        } else {
            let paths = std::mem::take(&mut load.paths);
            let looked = paths.clone();
            files = tokio::task::spawn_blocking(move || loads::survey(&looked)).await??;
            load.id = book::random()?;
            load.files = files.iter().map(|(thing, _)| thing.clone()).collect();
            let told = load.clone();
            load.paths = paths;
            let mut given = self.given.borrow_mut();
            given.retain(|_, g| g.task.as_ref().is_some_and(|t| !t.is_finished()));
            given.insert(load.id.clone(), Given { to: id.to_owned(), load: load.clone(), task: None });
            told
        };
        let (tell, answer) = oneshot::channel();
        *self.asked.borrow_mut() = Some((load.id.clone(), tell));
        self.word(id, Word::Carry { load: told })?;
        let answer = timeout(TAKES, answer).await;
        if let Some(trouble) = answer.ok().and_then(Result::ok).context("it does not know how, update chili-shell there")? {
            bail!(trouble);
        }
        if !self.go_over(id, part, Some(load.id.clone()))? {
            return self.word(id, Word::Left { id: load.id });
        }
        if !files.is_empty() {
            let (core, to, number) = (self.clone(), id.to_owned(), load.id.clone());
            let task = self.spawn(async move {
                if let Err(error) = core.bring(&to, &number, &files).await {
                    // The other one tells it to who waits for them.
                    log::info!("the files do not get to {}: {error:#}", core.name(&to));
                }
            });
            if let Some(given) = self.given.borrow_mut().get_mut(&load.id) {
                given.task = Some(task);
            }
        }
        Ok(())
    }

    /// Sends the files of a load.
    async fn bring(self: &Rc<Self>, to: &str, id: &str, files: &[(Thing, PathBuf)]) -> Result<()> {
        let friend = self.friend(to).context("it is not paired any more")?;
        let mut stream = self.reach(to, &Hello::Load { version: VERSION, token: friend.token, id: id.into() }, false).await?;
        welcomed(&mut stream).await?;
        loads::give(files, &mut stream).await?;
        match timeout(SILENCE, wire::read(&mut stream, wire::SHORT)).await?? {
            Answer::Got => Ok(()),
            _ => bail!("they were not saved"),
        }
    }

    /// The files of a load come.
    async fn fetch(self: &Rc<Self>, node: &Node, id: &str, mut stream: TcpStream) -> Result<()> {
        let known = self.arriving.borrow().get(id).filter(|a| a.from == node.id && !a.done).map(|a| (a.files.clone(), a.dir.clone()));
        let Some((files, dir)) = known.filter(|(_, dir)| !dir.exists()) else {
            return refuse(&mut stream, "Nobody waits for it").await;
        };
        wire::write(&mut stream, &Answer::Welcome).await?;
        let told = Cell::new(Instant::now());
        let tell = |part: f32| {
            if told.get().elapsed() > Duration::from_millis(60) {
                told.set(Instant::now());
                self.send(LinkEvent::Loaded { id: id.to_owned(), part: part.min(0.999) });
            }
        };
        if let Err(error) = loads::take(&files, &dir, &mut stream, tell).await {
            let _ = tokio::fs::remove_dir_all(&dir).await;
            let keep = self.arriving.borrow_mut().remove(id).is_some_and(|a| a.keep);
            self.send(LinkEvent::Lost { id: id.to_owned() });
            if keep {
                self.say("The files did not come", &format!("{error:#}"), true);
            }
            return Err(error);
        }
        let keep = self.arriving.borrow_mut().get_mut(id).is_some_and(|a| {
            a.done = true;
            a.keep
        });
        self.send(LinkEvent::Loaded { id: id.to_owned(), part: 1.0 });
        wire::write(&mut stream, &Answer::Got).await?;
        if keep {
            self.keep_files(node.name.clone(), &dir).await?;
        }
        Ok(())
    }

    async fn keep_files(self: &Rc<Self>, from: String, dir: &std::path::Path) -> Result<()> {
        let to = files::downloads().await?;
        let names = loads::keep(dir, &to).await?;
        let names: Vec<String> = names.iter().filter_map(|n| Some(n.file_name()?.to_string_lossy().into_owned())).collect();
        let shown = match &names[..] {
            [] => return Ok(()),
            [one] => one.clone(),
            [one, rest @ ..] => format!("{one} and {} more", rest.len()),
        };
        self.spawn(async move {
            if let Ok(Some(_)) = files::ask(&format!("Saved from {from}"), &shown, &[("folder", "Folder")]).await
                && let Ok(mut child) = Command::new("xdg-open").arg(to).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
            {
                let _ = child.wait().await;
            }
        });
        Ok(())
    }

    // What is asked here.

    fn ask(self: &Rc<Self>, ask: LinkAsk) -> Result<()> {
        // Those who come later hear all of it anyway.
        let news = matches!(ask, LinkAsk::Notes { .. } | LinkAsk::Plans { .. } | LinkAsk::Seen { .. });
        if news && !self.enabled.get() {
            return Ok(());
        }
        ensure!(self.enabled.get(), "the links are turned off in the settings");
        match ask {
            LinkAsk::Find => {
                if self.surveyed.get().is_none_or(|at| at.elapsed() > Duration::from_secs(3)) {
                    let core = self.clone();
                    self.spawn(async move {
                        let _ = core.look_around().await;
                    });
                }
            }
            LinkAsk::Pair { id } => self.pair(&id)?,
            LinkAsk::Agree { yes } => {
                if let Some(talk) = self.pairing.borrow().as_ref() {
                    let _ = talk.decide.send(yes);
                }
            }
            LinkAsk::Forget { id } => {
                let _ = self.word(&id, Word::Bye);
                let core = self.clone();
                self.spawn(async move {
                    // The word has to go out first.
                    sleep(Duration::from_millis(300)).await;
                    if let Err(error) = core.forget(&id) {
                        log::error!("{error:#}");
                    }
                });
            }
            LinkAsk::Allow { id, right, on } => {
                if right == Right::Notices && !on && self.sharers().contains(&id) {
                    // Those of this computer do not stay there.
                    self.word(&id, Word::Living { living: Vec::new() })?;
                }
                {
                    let mut friends = self.friends.borrow_mut();
                    friends.iter_mut().find(|f| f.id == id).context("it is not paired")?.rights.set(right, on);
                    book::save(&friends)?;
                }
                if right == Right::Screen && !on {
                    self.watcher.borrow().iter().filter(|w| w.id == id).for_each(Sight::end);
                    self.casts.borrow().iter().filter(|c| c.id == id).for_each(Ear::end);
                }
                self.publish();
            }
            LinkAsk::Mute { id, on } => {
                {
                    let mut friends = self.friends.borrow_mut();
                    friends.iter_mut().find(|f| f.id == id).context("it is not paired")?.muted = on;
                    book::save(&friends)?;
                }
                if on {
                    // Those that are here already go too. They stay there.
                    self.send(LinkEvent::Living { id, living: Vec::new() });
                }
                self.publish();
            }
            LinkAsk::Look { id } => {
                // Whoever looks sees anyway that nobody is there.
                let _ = self.word(&id, Word::Look);
            }
            LinkAsk::Act { id, act } => self.word(&id, Word::Act { act })?,
            LinkAsk::Send { id, what } => {
                let to = self.only(id, false)?;
                if is_link(&what) {
                    self.word(&to, Word::Open { url: what.clone() })?;
                    self.say(&format!("Opened on {}", self.name(&to)), &what, false);
                } else {
                    ensure!(what.starts_with('/'), "it is neither a link nor a file");
                    self.offer(&to, what.into())?;
                }
            }
            LinkAsk::Pick { id } => {
                let core = self.clone();
                self.spawn(async move {
                    let title = format!("Send to {}", core.name(&id));
                    let sent = match files::pick(&title, false).await {
                        Ok(Some(path)) => core.offer(&id, path),
                        Ok(None) => Ok(()),
                        Err(error) => Err(error),
                    };
                    if let Err(error) = sent {
                        core.say("Not sent", &format!("{error:#}"), true);
                    }
                });
            }
            LinkAsk::Take { id, to } => self.want(&id, to.map(PathBuf::from))?,
            LinkAsk::Save { ids, choose } => {
                let core = self.clone();
                self.spawn(async move {
                    if let Err(error) = core.save(&ids, choose).await {
                        core.say("Not saved", &format!("{error:#}"), true);
                    }
                    // The dialog is over, also when nothing was chosen.
                    for id in ids {
                        core.tell_parcel(&id, |_| {});
                    }
                });
            }
            LinkAsk::Refuse { id } => self.refuse_parcel(&id),
            LinkAsk::Release { id } => {
                self.parcels.borrow_mut().remove(&id);
                self.send(LinkEvent::Forgotten { id });
            }
            LinkAsk::Tell { told } => self.tell(told),
            LinkAsk::Notice { notice } => {
                for to in self.sharers() {
                    self.word(&to, Word::Notice { notice: notice.clone() })?;
                }
            }
            LinkAsk::Living { id, living } => {
                for to in self.sharers().into_iter().filter(|to| id.as_ref().is_none_or(|id| id == to)) {
                    self.word(&to, Word::Living { living: living.clone() })?;
                }
            }
            LinkAsk::Deed { id, mark, done } => self.word(&id, Word::Deed { mark, done })?,
            LinkAsk::Notes { id, notes } => {
                for to in self.those(id.as_deref(), Right::Notes) {
                    for notes in handfuls(&notes) {
                        self.word(&to, Word::Notes { notes })?;
                    }
                }
            }
            LinkAsk::Plans { id, plans } => {
                for to in self.those(id.as_deref(), Right::Plans) {
                    for plans in handfuls(&plans) {
                        self.word(&to, Word::Plans { plans })?;
                    }
                }
            }
            LinkAsk::Seen { id, keys } => {
                for to in self.those(id.as_deref(), Right::Plans) {
                    self.word(&to, Word::Seen { keys: keys.clone() })?;
                }
            }
            LinkAsk::Read { id, number, data } => self.word(&id, Word::Read { number, data })?,
            LinkAsk::Found { id, found } => self.word(&id, Word::Found { found })?,
            LinkAsk::Place { id, side } => {
                self.word(&id, Word::Place { side })?;
                self.place(&id, side)?;
            }
            LinkAsk::Steer { id, tablet } => {
                if self.trip.borrow().is_some() {
                    self.come_home();
                } else {
                    let id = self.only(id, true)?;
                    self.set_out(&id, tablet, None, None)?;
                }
            }
            LinkAsk::View { id } => {
                if let Some(view) = self.view.take() {
                    view.end();
                    self.leave_view(&view.id);
                } else {
                    let id = self.only(id, true)?;
                    self.view(&id)?;
                }
            }
            LinkAsk::Stream { frames, quality, sound, screen } => {
                let old = self.stream.get();
                let new = Stream { frames: frames.unwrap_or(old.frames).clamp(10, 240), quality: quality.unwrap_or(old.quality), sound: sound.unwrap_or(old.sound), screen: screen.unwrap_or(old.screen) };
                if new != old {
                    self.stream.set(new);
                    if let Some(view) = self.view.borrow().as_ref() {
                        view.again.notify_one();
                    }
                    self.publish();
                    book::save_stream(new)?;
                }
            }
            LinkAsk::Listen { id } => {
                if let Some(ear) = self.hears.take() {
                    ear.end();
                    self.publish();
                } else {
                    self.listen_to(&self.only(id, true)?)?;
                }
            }
            LinkAsk::Cast { id } => {
                if self.casts.borrow().is_some() {
                    self.casts.borrow().iter().for_each(Ear::end);
                } else {
                    self.cast(&self.only(id, true)?)?;
                }
            }
            LinkAsk::Hide => self.watcher.borrow().iter().for_each(Sight::end),
            LinkAsk::Edge { id, part, load } => {
                let part = if part.is_finite() { part.clamp(0.0, 1.0) } else { 0.5 };
                if let Some(load) = load {
                    if self.asked.borrow().is_some() {
                        return Ok(());
                    }
                    let core = self.clone();
                    self.spawn(async move {
                        let result = core.carry(&id, part, load).await;
                        core.asked.take();
                        if let Err(error) = result {
                            core.say(&format!("Not to {}", core.name(&id)), &format!("{error:#}"), true);
                        }
                    });
                } else {
                    self.go_over(&id, part, None)?;
                }
            }
            LinkAsk::Dropped => {
                if let Some(guest) = self.guest.borrow_mut().as_mut() {
                    guest.load = Hung::Nothing;
                }
            }
            LinkAsk::Keep { id } => {
                let mut arriving = self.arriving.borrow_mut();
                if let Some(files) = arriving.get_mut(&id) {
                    files.keep = true;
                    if files.done {
                        let (core, from, dir) = (self.clone(), self.name(&files.from), files.dir.clone());
                        self.spawn(async move {
                            if let Err(error) = core.keep_files(from, &dir).await {
                                core.say("The files are not saved", &format!("{error:#}"), true);
                            }
                        });
                    }
                }
            }
            LinkAsk::Home => self.come_home(),
        }
        Ok(())
    }

    /// The pointer goes over the edge to this computer, or back to it. Returns whether it does.
    fn go_over(self: &Rc<Self>, id: &str, part: f32, load: Option<String>) -> Result<bool> {
        if self.streams() {
            return Ok(false);
        }
        let here = self.guest.borrow().as_ref().filter(|g| g.id == id).map(|g| g.back.clone());
        let rests = self.refused.get().is_some_and(|until| Instant::now() < until);
        if let Some(back) = here {
            let drawn = self.guest.borrow().as_ref().is_some_and(|g| g.screen.is_some());
            let goes = !drawn && !self.locked.get() && self.ready.borrow().contains_key(id) && self.moved_by_own();
            if goes {
                // The hand is on this mouse: the others go home, and it goes over instead of them.
                if self.guest.take().is_some_and(|g| g.load == Hung::Held) {
                    self.send(LinkEvent::Drop { here: false });
                }
                let _ = back.send(OWN);
                self.set_out(id, false, Some(part), load)?;
            } else {
                let _ = back.send(part);
            }
            Ok(true)
        } else if !rests && !self.locked.get() && self.trip.borrow().is_none() && self.guest.borrow().is_none() {
            self.set_out(id, false, Some(part), load)?;
            Ok(true)
        } else {
            log::info!("the edge is only an edge now: rests {rests}, locked {}, away {}, a guest {}", self.locked.get(), self.trip.borrow().is_some(), self.guest.borrow().is_some());
            Ok(false)
        }
    }

    /// The one that is meant when none is named: a computer, or a phone if there is no other one.
    fn only(&self, id: Option<String>, hands: bool) -> Result<String> {
        let lanes = self.lanes.borrow();
        let friends = self.friends.borrow();
        match id {
            // The command line knows only the name.
            Some(wanted) => {
                friends.iter().find(|f| f.id == wanted || f.name == wanted).map(|f| f.id.clone()).with_context(|| format!("{wanted} is not paired"))
            }
            None => {
                let online: Vec<&Friend> = friends.iter().filter(|f| lanes.get(&f.id).is_some_and(|l| l.online)).collect();
                let of = |phone: bool| online.iter().filter(|f| f.phone == phone).map(|f| f.id.clone()).collect::<Vec<_>>();
                let mut meant = of(false);
                if meant.is_empty() && !hands {
                    meant = of(true);
                }
                match (meant.pop(), meant.is_empty()) {
                    (Some(id), true) => Ok(id),
                    (None, _) => bail!("no other computer is there"),
                    _ => bail!("there are some of them, name one"),
                }
            }
        }
    }

    fn tell(&self, told: Told) {
        let stats = self.monitor.stats();
        let uptime = std::fs::read_to_string("/proc/uptime").ok();
        let part = |used: u64, total: u64| (used * 100).checked_div(total).unwrap_or(0).min(100) as u8;
        let health = Health {
            cpu: stats.cpu.percent,
            temperature: stats.cpu.temperature,
            gpu: stats.gpu.map(|g| g.percent),
            memory: part(stats.memory.used, stats.memory.total),
            uptime: uptime.and_then(|u| u.split('.').next()?.parse().ok()).unwrap_or(0),
            locked: self.locked.get(),
            server: self.hub.state().server,
            told,
        };
        for id in self.lookers.take() {
            let _ = self.word(&id, Word::Health { health: health.clone() });
        }
    }
}

/// As many notes at once as fit in one word. One that is too long for that stays here. No notes at
/// all are a word too: it asks for the notes of the other one.
fn handfuls(notes: &[Note]) -> Vec<Vec<Note>> {
    const MOST: usize = 4 * 1024 * 1024;
    if notes.is_empty() {
        return vec![Vec::new()];
    }
    let mut all: Vec<Vec<Note>> = Vec::new();
    let mut room = 0;
    for note in notes.iter().filter(|n| n.text.len() <= MOST) {
        let size = note.text.len() + 256;
        match all.last_mut() {
            Some(last) if size <= room => last.push(note.clone()),
            _ => {
                all.push(vec![note.clone()]);
                room = MOST + 256;
            }
        }
        room -= size;
    }
    all
}

fn socket(address: IpAddr) -> Result<TcpSocket> {
    Ok(if address.is_ipv4() { TcpSocket::new_v4()? } else { TcpSocket::new_v6()? })
}

async fn refuse(stream: &mut TcpStream, why: &str) -> Result<()> {
    timeout(GREET, wire::write(stream, &Answer::Refused { why: why.into() })).await??;
    let _ = stream.shutdown().await;
    Ok(())
}

/// Draws the pointer that is told, until one of them has enough.
async fn pointed(mut stream: TcpStream) -> Result<()> {
    let (hears, mut tells) = tokio::net::UnixStream::pair()?;
    let hears = hears.into_std()?;
    let (done, over) = tokio::sync::oneshot::channel();
    std::thread::Builder::new().name("chili-pointer".into()).spawn(move || {
        let _ = done.send(pointer::draw(hears));
    })?;
    tokio::select! {
        end = tokio::io::copy(&mut stream, &mut tells) => {
            end?;
            bail!("nothing more is told")
        }
        end = over => end?,
    }
}

/// The next piece of a video or of the sound, without its length.
async fn piece(from: &mut (impl AsyncReadExt + Unpin)) -> Result<Vec<u8>> {
    let long = from.read_u32().await? as usize;
    ensure!((1..=PIECE).contains(&long), "a piece of {long} bytes");
    let mut bytes = vec![0; long];
    from.read_exact(&mut bytes).await?;
    Ok(bytes)
}

/// Gives the pieces of the video to the window, and those of the sound to where it is heard.
async fn share(stream: &mut TcpStream, window: &mut (impl AsyncWriteExt + Unpin), heard: bool) -> Result<()> {
    let mut player = heard.then(|| screen::play().spawn()).transpose()?;
    let mut input = player.as_mut().and_then(|p| p.stdin.take());
    let (gives, mut given) = unbounded_channel::<Vec<u8>>();
    let sounding = async {
        while let Some(bytes) = given.recv().await {
            // Without it there is still the picture.
            if let Some(to) = &mut input
                && to.write_all(&bytes[1..]).await.is_err()
            {
                input = None;
            }
        }
        std::future::pending::<()>().await;
    };
    let seeing = async {
        loop {
            let piece = piece(stream).await?;
            if piece[0] == SOUND {
                let _ = gives.send(piece);
            } else {
                window.write_all(&[&(piece.len() as u32 - 1).to_be_bytes()[..], &piece[1..]].concat()).await?;
            }
        }
        #[allow(unreachable_code)]
        anyhow::Ok(())
    };
    tokio::select! {
        end = seeing => end,
        () = sounding => Ok(()),
    }
}

/// Gives the video to the window and to the player of the sound. The one never waits for the other.
async fn split(stream: &mut TcpStream, window: &mut (impl AsyncWriteExt + Unpin), script: Option<&std::path::Path>) -> Result<()> {
    let Some(script) = script else {
        tokio::io::copy(stream, window).await?;
        return Ok(());
    };
    let mut player = screen::sound(script).spawn().context("mpv")?;
    let mut input = player.stdin.take().context("mpv does not listen")?;
    let (gives, mut given) = unbounded_channel::<Rc<[u8]>>();
    let sounding = async {
        while let Some(bytes) = given.recv().await {
            // Without it there is still the picture.
            if input.write_all(&bytes).await.is_err() {
                break;
            }
        }
        drop(given);
        std::future::pending::<()>().await;
    };
    let seeing = async {
        let mut bytes = vec![0; 64 * 1024];
        loop {
            let got = stream.read(&mut bytes).await?;
            if got == 0 {
                return anyhow::Ok(());
            }
            let _ = gives.send(bytes[..got].into());
            window.write_all(&bytes[..got]).await?;
        }
    };
    tokio::select! {
        end = seeing => end,
        () = sounding => Ok(()),
    }
}

async fn welcomed(stream: &mut TcpStream) -> Result<()> {
    match timeout(GREET, wire::read(stream, wire::SHORT)).await.context("it does not answer")?? {
        Answer::Welcome => Ok(()),
        Answer::Refused { why } => bail!(why),
        _ => bail!("it says something else"),
    }
}

/// Only what a browser opens: a program of another kind could do more with it.
fn is_link(text: &str) -> bool {
    let rest = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://"));
    rest.is_some_and(|r| !r.is_empty()) && text.len() < 4096 && !text.chars().any(|c| c.is_whitespace() || c.is_control())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_notes_go_in_some_handfuls() {
        let note = |size: usize| Note { text: "a".repeat(size), ..Note::default() };
        let mega = 1024 * 1024;
        let sizes = |notes: &[Note]| handfuls(notes).iter().map(Vec::len).collect::<Vec<_>>();
        assert_eq!(sizes(&[]), [0]);
        assert_eq!(sizes(&[note(5), note(6)]), [2]);
        assert_eq!(sizes(&[note(3 * mega), note(3 * mega), note(9 * mega), note(5)]), [1, 2]);
    }

    #[test]
    fn only_pages_are_links() {
        assert!(is_link("https://a.b/c?d#e") && is_link("http://a"));
        for wrong in ["file:///etc/passwd", "https://", "https://a b", "-x", "javascript:1", "/home", "https://a\n"] {
            assert!(!is_link(wrong), "{wrong}");
        }
    }
}
