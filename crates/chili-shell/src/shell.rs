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
}

/// The state every part of the screen reads.
pub struct Shell {
    pub services: Arc<Services>,
    sender: Arc<Mutex<Sender<Message>>>,
    pub state: State,
    pub config: Config,
    pub theme: Theme,
    pub look: Look,
    pub hypr: Hypr,
    pub now: Local,
    pub system: System,
    /// The runtime of the services of the shell itself.
    pub runtime: tokio::runtime::Handle,
}

impl Shell {
    pub fn new(
        services: Arc<Services>,
        sender: Sender<Message>,
        runtime: tokio::runtime::Handle,
    ) -> Self {
        let config = services.hub.config();
        let state = services.hub.state();
        let mut theme = Theme::load();
        theme.read_scheme(state.scheme.as_deref());
        Self {
            services,
            sender: Arc::new(Mutex::new(sender)),
            state,
            config,
            theme,
            look: Look::new(rand_seconds()),
            hypr: Hypr::default(),
            now: time::now(),
            system: System::default(),
            runtime,
        }
    }

    /// Sends a request to the services; what they answer comes back as a message.
    pub fn ask(&self, request: Request) {
        let sender = self.sender.clone();
        self.services.ask(request, move |event| {
            if let Ok(sender) = sender.lock() {
                let _ = sender.send(Message::Event(Box::new(event)));
            }
        });
    }

    pub fn sender(&self) -> Arc<Mutex<Sender<Message>>> {
        self.sender.clone()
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

    pub fn tablet(&self) -> bool {
        self.state.mode == Mode::Tablet
    }

    pub fn thickness(&self) -> f32 {
        self.config.frame.thickness as f32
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
