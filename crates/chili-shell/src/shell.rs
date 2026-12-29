use std::sync::{Arc, Mutex};

use calloop::channel::Sender;
use chili_ipc::{Event, Mode, Request, State};
use chili_services::{config::Config, server::Services};

use crate::{
    system::{
        hyprland::Hypr,
        status::System,
        time::{self, Local},
    },
    ui::{theme::Theme, tube::Look},
};

/// What reaches the UI thread from elsewhere.
pub enum Message {
    Event(Box<Event<Config>>),
    Hypr(Box<Hypr>),
    System(Box<System>),
    /// The programs were found again.
    Apps(Vec<crate::system::apps::Entry>),
    Icon(String, u32, Option<crate::system::icons::Picture>),
    Notes(crate::system::notifications::Told),
    Audio(crate::system::audio::Audio),
    /// PAM answered; the flag tells that it was the finger.
    Auth(crate::system::pam::Outcome, bool),
    Tray(crate::system::tray::Told),
    Players(Vec<crate::system::mpris::Player>),
    Polkit(crate::system::polkit::Told),
    Llama(serde_json::Value),
    /// The keyboard has guessed a word.
    Guess(crate::keyboard::Told),
    /// A pen or the fingers did something, and where the pointer was.
    Hand(chili_services::hand::Told, Option<[f32; 2]>),
    /// The right button is wanted at this point of a screen.
    Click(String, [f32; 2]),
    /// What a program drags to the edge was looked at.
    Gripped(u64, Box<chili_ipc::link::Load>),
    /// A file that was sent here is dragged out of its window.
    Haul(String),
    /// The button that held it is up, with the number of the drag.
    Up(u64),
    /// Time to measure the load again.
    Measure,
    /// A cover was read, by its address.
    Art(String, Option<crate::system::icons::Picture>),
    /// The wallpaper of a screen was read.
    Wallpaper(String, String, Option<crate::system::icons::Picture>),
    /// The wallpaper of a screen was taken apart.
    Layers(String, String, Box<crate::system::layers::Layers>),
    /// The look changes: another phosphor or an effect.
    Look(LookChange),
    /// Time to tell the other programs the colours, if nothing changed since this count.
    Inks(u32),
    /// The text of the clipboard for the notes, or for the sheet of the dashboard.
    Pasted(String),
    /// The master password of the secret notes was checked.
    Unlocked(crate::parts::memo::Unlocked),
    /// The weather of a city was read, or why it was not.
    Weather(String, Result<crate::system::weather::Report, String>),
    /// The rates of these pairs were read, or why they were not.
    Rates(String, Result<Vec<crate::system::rates::Quote>, String>),
    /// The calendars were read.
    Agenda(crate::system::agenda::Found),
    /// What the program of a widget wants to be seen.
    Picture(String, crate::system::widgets::Shown),
    /// The gate of the lock is open, and the lock may go.
    Opened,
    /// The shell ends; the script that started it starts it again.
    Quit,
    /// How far a picture with plans is.
    Vision(crate::system::vision::Told),
    /// A map was made, or could not be.
    Map(crate::system::map::Want, Option<crate::system::icons::Picture>),
    /// The place of this plan was looked for.
    Place(String, String, Option<[i32; 2]>),
    /// What the probe of health printed.
    Health(String),
    /// An installation ended: its code and its last lines.
    Mended(i32, Vec<String>),
}

#[derive(Debug, Clone, Copy)]
pub enum LookChange {
    /// The next phosphor.
    Next,
    #[allow(dead_code)] // for the tube choice of the settings, still to come
    Pick(usize),
    /// All the effects on or off.
    Effects,
    /// How strong one of them is, in percent.
    Strength(&'static str, u32),
}

/// The state every part of the screen reads.
pub struct Shell {
    pub services: Arc<Services>,
    /// The panel that was open when the keyboard was looked after last.
    panel_before: std::cell::RefCell<String>,
    /// The keyboard was there before a panel covered the program.
    pub keyboard_before: std::cell::Cell<bool>,
    /// What the pen does over the shell.
    pub pen: std::cell::Cell<crate::parts::pad::Touch>,
    /// How the keys of the screen stand.
    pub keys_form: std::cell::Cell<crate::keyboard::Form>,
    /// A finger pulls the keyboard out of a corner: on which screen, and how much of it is there.
    pub keyboard_pulled: std::cell::RefCell<Option<(String, f32)>>,
    sender: Arc<Mutex<Sender<Message>>>,
    pub state: State,
    pub config: Config,
    pub theme: Theme,
    pub look: Look,
    pub hypr: Hypr,
    pub now: Local,
    pub system: System,
    pub apps: std::cell::RefCell<crate::system::apps::Apps>,
    pub icons: std::cell::RefCell<crate::system::icons::Icons>,
    pub notes: std::cell::RefCell<crate::system::notifications::Notes>,
    /// What was written down on the dashboard.
    pub memos: std::cell::RefCell<crate::parts::memo::Memos>,
    /// The last pictures of the widgets of other programs, by the name of the widget.
    pub pictures: std::cell::RefCell<std::collections::HashMap<String, crate::system::widgets::Shown>>,
    pub weather: std::cell::RefCell<crate::system::kept::Kept<crate::system::weather::Report>>,
    pub rates: std::cell::RefCell<crate::system::kept::Kept<Vec<crate::system::rates::Quote>>>,
    /// The events of the calendars of the user.
    pub agenda: std::cell::RefCell<crate::system::agenda::Agenda>,
    /// The pictures that plans are read from.
    pub vision: std::cell::RefCell<crate::system::vision::Vision>,
    pub maps: std::cell::RefCell<crate::system::map::Maps>,
    /// The timers of the dashboard.
    pub timers: std::cell::RefCell<crate::system::timers::Timers>,
    pub audio: crate::system::audio::Audio,
    pub auth: std::cell::RefCell<crate::system::auth::Auth>,
    /// Who logs in and into what, when this is the login screen.
    pub greeter: Option<std::cell::RefCell<crate::system::greetd::Greeter>>,
    pub tray: Vec<crate::system::tray::TrayItem>,
    pub players: std::cell::RefCell<crate::system::mpris::Players>,
    pub music: tokio::sync::mpsc::UnboundedSender<crate::system::mpris::Ask>,
    /// Covers of tracks by their address; `None` while they are read or when they cannot be.
    pub load: std::cell::RefCell<crate::system::monitor::Load>,
    pub polkit: tokio::sync::mpsc::UnboundedSender<crate::system::polkit::Ask>,
    pub tools: std::cell::RefCell<crate::system::tools::Tools>,
    pub llama: std::cell::RefCell<crate::system::llama::Llama>,
    pub has_llama: bool,
    /// Keeps the computer from going idle.
    pub awake: std::cell::Cell<bool>,
    /// What the shell works with, for the settings.
    pub health: std::cell::RefCell<crate::settings::health::Health>,
    /// Short messages about changes in the system.
    pub briefs: std::cell::RefCell<crate::views::briefs::Briefs>,
    /// The files that others send here.
    pub parcels: std::cell::RefCell<crate::views::parcels::Parcels>,
    /// Pictures of windows.
    pub shots: std::cell::RefCell<crate::capture::Shots>,
    /// The other computers.
    pub links: chili_ipc::link::Links,
    /// Which programs open which kinds of things, and all the programs.
    pub openers: Vec<chili_ipc::Opener>,
    pub programs: Vec<chili_ipc::Application>,
    /// The polkit agent of the session is this shell.
    pub asks_passwords: bool,
    /// Keeps the timer of the load going while it is above zero.
    watching: std::sync::Arc<std::sync::atomic::AtomicU32>,
    /// How many want the peak of the output.
    pub listeners: std::cell::Cell<u32>,
    pub covers: std::cell::RefCell<std::collections::HashMap<String, Option<chili_gfx::TextureId>>>,
    pub trays: tokio::sync::mpsc::UnboundedSender<crate::system::tray::Ask>,
    /// The menu of the tray that is wanted, and the one that came.
    pub tray_menu: std::cell::RefCell<crate::views::traymenu::Wanted>,
    /// Asks of the sound server.
    pub sound: std::sync::mpsc::Sender<crate::system::audio::Ask>,
    /// What the services found, by kind, with the text they looked for.
    pub answers: std::collections::HashMap<chili_ipc::SearchKind, (String, Vec<chili_ipc::Item>)>,
    /// What is open. The views change it while they hold the shell only to read.
    pub panels: std::cell::RefCell<crate::panels::Panels>,
    /// The runtime of the services of the shell itself.
    pub runtime: tokio::runtime::Handle,
}

impl Shell {
    /// The screen the panels open on when nothing says where.
    pub fn focused_screen(&self) -> String {
        self.hypr
            .focused()
            .map(|m| m.name.clone())
            .unwrap_or_default()
    }

    /// Tells the services which panels are open, for the touchpad gestures.
    pub fn report_panels(&self) {
        let panels = self.panels.borrow();
        let launcher = matches!(panels.open.as_str(), "launcher" | "ring");
        let dashboard = panels.open == "board" || panels.parts.iter().any(|p| p == "topics");
        let open = panels.open.clone();
        // The search is there to type, unless there are keys already.
        let types = open == "launcher" && panels.tab == "all" && panels.typed.is_none();
        drop(panels);
        self.clear_keyboard(open, types);
        let panels = &self.state.panels;
        if panels.panel_launcher != launcher || panels.panel_dashboard != dashboard {
            self.ask(chili_ipc::Request::Panels {
                launcher: Some(launcher),
                dashboard: Some(dashboard),
            });
        }
    }

    /// On a tablet every panel puts the keyboard away. What only covers a program gives it back.
    fn clear_keyboard(&self, open: String, types: bool) {
        let before = self.panel_before.replace(open.clone());
        if !self.tablet() || before == open {
            return;
        }
        let covers = |name: &str| matches!(name, "shade" | "notes" | "board" | "settings");
        let returns = self.keyboard_before.take();
        if covers(&open) {
            self.keyboard_before.set(returns || before.is_empty() && self.state.keyboard_visible);
        }
        if open.is_empty() && returns || types && !covers(&before) {
            self.ask(chili_ipc::Request::Keyboard { keyboard: chili_ipc::Visibility::Show });
        } else {
            self.services.hub.leave_field();
        }
    }

    pub fn new(
        services: Arc<Services>,
        sender: Sender<Message>,
        runtime: tokio::runtime::Handle,
    ) -> Self {
        let config = services.hub.config();
        let state = services.hub.state();
        let mut theme = Theme::load();
        theme.read_scheme(state.scheme.as_deref());
        let sender = Arc::new(Mutex::new(sender));
        let post = {
            let sender = sender.clone();
            move |message| {
                if let Ok(sender) = sender.lock() {
                    let _ = sender.send(message);
                }
            }
        };
        let greets = crate::system::greetd::greets();
        // The programs are found away from the screen. The login screen has no use for them,
        // nor for what programs tell: whoever asks it speaks to nobody.
        if !greets {
            let post = post.clone();
            std::thread::spawn(move || post(Message::Apps(crate::system::apps::find())));
        }
        Self {
            services: services.clone(),
            panel_before: Default::default(),
            keyboard_before: Default::default(),
            keyboard_pulled: Default::default(),
            pen: Default::default(),
            keys_form: std::cell::Cell::new(crate::keyboard::Form::load()),
            sender,
            state,
            config,
            theme,
            look: Look::new(rand_seconds()),
            hypr: Hypr::default(),
            now: time::now(),
            system: System::default(),
            panels: std::cell::RefCell::new(crate::panels::Panels::new()),
            apps: std::cell::RefCell::new(crate::system::apps::Apps::new(Vec::new())),
            icons: std::cell::RefCell::new(crate::system::icons::Icons::new({
                let post = post.clone();
                crate::system::icons::Loader::spawn(move |name, px, picture| post(Message::Icon(name, px, picture)))
            })),
            answers: std::collections::HashMap::new(),
            memos: std::cell::RefCell::new(crate::parts::memo::Memos::load()),
            pictures: Default::default(),
            weather: std::cell::RefCell::new(crate::system::kept::Kept::new(crate::system::weather::FRESH)),
            rates: std::cell::RefCell::new(crate::system::kept::Kept::new(std::time::Duration::from_secs(5 * 60))),
            agenda: if greets { Default::default() } else {
                let post = post.clone();
                std::cell::RefCell::new(crate::system::agenda::Agenda::load(move |found| post(Message::Agenda(found))))
            },
            timers: if greets { Default::default() } else { std::cell::RefCell::new(crate::system::timers::Timers::load()) },
            audio: Default::default(),
            tray: Vec::new(),
            players: Default::default(),
            music: if greets { tokio::sync::mpsc::unbounded_channel().0 } else {
                let post = post.clone();
                crate::system::mpris::spawn(&runtime, move |all| post(Message::Players(all)))
            },
            covers: Default::default(),
            vision: Default::default(),
            maps: Default::default(),
            listeners: Default::default(),
            load: Default::default(),
            polkit: if greets { tokio::sync::mpsc::unbounded_channel().0 } else {
                let post = post.clone();
                crate::system::polkit::spawn(&runtime, move |told| post(Message::Polkit(told)))
            },
            asks_passwords: false,
            tools: Default::default(),
            llama: Default::default(),
            has_llama: crate::system::llama::found(),
            awake: Default::default(),
            health: Default::default(),
            briefs: Default::default(),
            parcels: Default::default(),
            shots: Default::default(),
            links: chili_ipc::link::Links::default(),
            openers: Vec::new(),
            programs: Vec::new(),
            watching: Default::default(),
            trays: if greets { tokio::sync::mpsc::unbounded_channel().0 } else {
                let post = post.clone();
                crate::system::tray::spawn(&runtime, move |told| post(Message::Tray(told)))
            },
            tray_menu: Default::default(),
            greeter: greets.then(|| std::cell::RefCell::new(crate::system::greetd::Greeter::new())),
            auth: std::cell::RefCell::new(crate::system::auth::Auth::new({
                let post = post.clone();
                move |outcome, finger| post(Message::Auth(outcome, finger))
            })),
            sound: if greets { std::sync::mpsc::channel().0 } else {
                let post = post.clone();
                crate::system::audio::spawn(move |audio| post(Message::Audio(audio)))
            },
            notes: std::cell::RefCell::new(crate::system::notifications::Notes::new({
                let post = post.clone();
                crate::system::notifications::spawn(&runtime, move |told| post(Message::Notes(told)))
            }, {
                let (post, services) = (post.clone(), services.clone());
                crate::system::mates::spawn(move |link| {
                    let post = post.clone();
                    services.ask(chili_ipc::Request::Link { link }, move |event| post(Message::Event(Box::new(event))));
                })
            })),
            runtime,
        }
    }

    /// Sends a request to the services; what they answer comes back as a message.
    /// A part begins or stops to look at the load, and at the programs if `tasks`.
    pub fn watch(&self, on: bool, tasks: bool) {
        use std::sync::atomic::Ordering;
        let mut load = self.load.borrow_mut();
        let step = |n: u32| if on { n + 1 } else { n.saturating_sub(1) };
        load.watchers = step(load.watchers);
        if tasks {
            load.task_watchers = step(load.task_watchers);
        }
        if load.watchers == 0 {
            load.rest();
        }
        let before = self.watching.swap(load.watchers, Ordering::SeqCst);
        if before == 0 && load.watchers > 0 {
            let watching = self.watching.clone();
            let post = self.post();
            std::thread::Builder::new()
                .name("chili-measure".into())
                .spawn(move || {
                    let mut first = true;
                    while watching.load(Ordering::SeqCst) > 0 {
                        post(Message::Measure);
                        std::thread::sleep(std::time::Duration::from_millis(if first { 250 } else { 1000 }));
                        first = false;
                    }
                })
                .ok();
        }
    }

    /// A part begins or stops to look at the language models.
    pub fn watch_llama(&self, on: bool) {
        let mut llama = self.llama.borrow_mut();
        llama.watchers = if on { llama.watchers + 1 } else { llama.watchers.saturating_sub(1) };
        let post = self.post();
        let want = llama.watchers > 0;
        llama.watch(want, move |value| post(Message::Llama(value)));
    }

    /// Somebody begins or stops to want the peak of the output.
    pub fn listen(&self, on: bool) {
        let before = self.listeners.get();
        let after = if on { before + 1 } else { before.saturating_sub(1) };
        self.listeners.set(after);
        if (before == 0) != (after == 0) {
            let _ = self.sound.send(crate::system::audio::Ask::Listen(after > 0));
        }
    }

    /// The texture of a cover; it is read on a thread the first time.
    pub fn art(&self, address: &str) -> Option<chili_gfx::TextureId> {
        if address.is_empty() {
            return None;
        }
        let mut covers = self.covers.borrow_mut();
        if let Some(slot) = covers.get(address) {
            return *slot;
        }
        covers.insert(address.to_owned(), None);
        let address = address.to_owned();
        let post = self.post();
        std::thread::spawn(move || {
            let picture = address
                .strip_prefix("file://")
                .map(|path| path.replace("%20", " "))
                .and_then(|path| crate::system::picture::cover(std::path::Path::new(&path), 290, 290));
            post(Message::Art(address, picture));
        });
        None
    }

    /// Checks the password that was typed: with PAM on the lock screen, with greetd on that of the login.
    pub fn enter(&self) {
        let mut auth = self.auth.borrow_mut();
        match &self.greeter {
            Some(greeter) => auth.submit(greeter.borrow().login()),
            None => auth.submit(|password| crate::system::pam::check("password", Some(password))),
        }
    }

    /// The other computers hear what is new in the notes.
    pub fn tell_notes(&mut self) {
        let notes = self.memos.get_mut().news();
        if !notes.is_empty() {
            self.ask(Request::Link { link: chili_ipc::link::LinkAsk::Notes { id: None, notes } });
        }
    }

    /// The other devices hear what is new in the plans, and which reminders were closed here.
    pub fn tell_plans(&mut self) {
        let (closed, done) = {
            let notes = self.notes.get_mut();
            (std::mem::take(&mut notes.closed), std::mem::take(&mut notes.done))
        };
        let agenda = self.agenda.get_mut();
        for id in done {
            agenda.plan(|plans| plans.done(&id, true));
        }
        if !closed.is_empty() {
            agenda.plans.seen(&closed);
        }
        agenda.follow();
        let plans = agenda.plans.news();
        if !plans.is_empty() {
            self.ask(Request::Link { link: chili_ipc::link::LinkAsk::Plans { id: None, plans } });
        }
        if !closed.is_empty() {
            self.ask(Request::Link { link: chili_ipc::link::LinkAsk::Seen { id: None, keys: closed } });
        }
    }

    pub fn ask(&self, request: Request) {
        let sender = self.sender.clone();
        self.services.ask(request, move |event| {
            if let Ok(sender) = sender.lock() {
                let _ = sender.send(Message::Event(Box::new(event)));
            }
        });
    }

    /// A function that sends a message to the UI thread from anywhere.
    pub fn post(&self) -> impl Fn(Message) + Send + Sync + Clone + 'static {
        let sender = self.sender.clone();
        move |message| {
            if let Ok(sender) = sender.lock() {
                let _ = sender.send(message);
            }
        }
    }

    /// Changes the look on the UI thread.
    pub fn change_look(&self, change: LookChange) {
        (self.post())(Message::Look(change));
    }

    pub fn tablet(&self) -> bool {
        self.state.mode == Mode::Tablet
    }

    /// The border of the screen. A tablet has none: its programs go from edge to edge.
    pub fn thickness(&self) -> f32 {
        if self.tablet() { 0.0 } else { self.config.frame.thickness as f32 }
    }

    /// What is kept free at the bottom.
    pub fn floor(&self) -> f32 {
        self.thickness()
    }

    /// A workspace of this screen without windows.
    pub fn deserted(&self, screen: &str) -> bool {
        self.hypr
            .monitor(screen)
            .is_some_and(|m| m.special.is_none() && self.hypr.windows_of(m.workspace).is_empty())
    }

    /// Where the bar ends on the screen. The windows keep their own gap from it, as wide as the
    /// one between the bar and the border.
    pub fn bar_edge(&self) -> f32 {
        self.thickness() + crate::ui::theme::BAR_REACH
    }

    pub fn rounding(&self) -> f32 {
        self.config.frame.rounding as f32
    }
}

fn rand_seconds() -> f32 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    (nanos % 60_000) as f32 / 1000.0
}
