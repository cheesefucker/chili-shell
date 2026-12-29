use std::{
    fs,
    io::{BufRead, BufReader, ErrorKind, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::Duration,
};

use anyhow::{Context, Result, bail};
use chili_ipc::{Event, Item, Request, SearchKind, State};
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    clipboard::{self, Clipboard},
    config::Config,
    defaults::Defaults,
    folders::Folders,
    hub::{Hub, line},
    link::Link,
    palette, programs,
    projects::Projects,
    search,
    stats::Monitor,
    typing::Typist,
    wallpaper,
};

const WRITE_TIMEOUT: Duration = Duration::from_millis(500);

pub fn bind(path: &Path) -> Result<UnixListener> {
    match UnixListener::bind(path) {
        Err(error) if error.kind() == ErrorKind::AddrInUse => {
            if UnixStream::connect(path).is_ok() {
                bail!("another chili-shell is listening on {}", path.display());
            }
            fs::remove_file(path)?;
            UnixListener::bind(path)
        }
        result => result,
    }
    .with_context(|| format!("cannot listen on {}", path.display()))
}

/// What requests act upon.
pub struct Services {
    pub hub: Arc<Hub>,
    pub typist: Option<Typist>,
    pub clipboard: Clipboard,
    /// The login screen has none.
    pub link: Option<Link>,
    pub projects: Projects,
    pub folders: Folders,
    pub backlight: UnboundedSender<u8>,
    pub monitor: Monitor,
    pub config_path: PathBuf,
}

pub fn run(listener: UnixListener, services: Arc<Services>) -> Result<()> {
    loop {
        let (stream, _) = listener.accept().context("cannot accept a connection")?;
        let services = services.clone();
        thread::spawn(move || {
            if let Err(error) = serve(stream, &services) {
                log::debug!("client: {error:#}");
            }
        });
    }
}

fn serve(stream: UnixStream, services: &Arc<Services>) -> Result<()> {
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    let mut writer = stream.try_clone()?;
    let mut subscribed = false;
    for request in BufReader::new(stream).lines() {
        let reply = match serde_json::from_str(&request?) {
            Ok(Request::Subscribe) => {
                services.hub.subscribe(writer.try_clone()?)?;
                subscribed = true;
                continue;
            }
            // A slow search must not hold up the keys typed meanwhile.
            Ok(Request::Search { kind, text }) => {
                let services = services.clone();
                let mut writer = writer.try_clone()?;
                thread::spawn(move || {
                    let items = services.search(kind, &text);
                    let event = Event::Results { kind, text, items };
                    if let Err(error) = services.hub.reply(&mut writer, &event) {
                        log::debug!("search: {error:#}");
                    }
                });
                continue;
            }
            Ok(Request::Stats) => {
                let event = Event::Stats(services.monitor.stats());
                services.hub.reply(&mut writer, &event)?;
                continue;
            }
            // Both end with what is chosen now.
            Ok(request @ (Request::Defaults | Request::Default { .. })) => {
                match defaults(request) {
                    Ok(event) => {
                        services.hub.reply(&mut writer, &event)?;
                        continue;
                    }
                    Err(error) => Err(error),
                }
            }
            Ok(request) => services.handle(request),
            Err(error) => Err(error.into()),
        };
        // Subscribers learn about the outcome from the events.
        match reply {
            Ok(_) if subscribed => {}
            Err(error) if subscribed => log::warn!("{error:#}"),
            Ok(state) => writer.write_all(&line(&Event::State(state))?)?,
            Err(error) => writer.write_all(&line(&Event::Error {
                message: format!("{error:#}"),
            })?)?,
        }
    }
    Ok(())
}

fn defaults(request: Request) -> Result<Event<Config>> {
    let mut defaults = Defaults::read()?;
    if let Request::Default { kind, program } = request {
        defaults.choose(&kind, program.as_deref())?;
        defaults = Defaults::read()?;
    }
    Ok(Event::Defaults {
        openers: defaults.openers(),
        programs: defaults.programs(),
    })
}

impl Services {
    /// Answers a request from the same process: slow answers come later from another thread.
    pub fn ask(
        self: &Arc<Self>,
        request: Request,
        answer: impl Fn(Event<Config>) + Send + Sync + 'static,
    ) {
        match request {
            Request::Subscribe => {}
            Request::Search { kind, text } => {
                let services = self.clone();
                thread::spawn(move || {
                    let items = services.search(kind, &text);
                    answer(Event::Results { kind, text, items });
                });
            }
            Request::Stats => {
                let services = self.clone();
                thread::spawn(move || answer(Event::Stats(services.monitor.stats())));
            }
            request @ (Request::Defaults | Request::Default { .. }) => {
                thread::spawn(move || match defaults(request) {
                    Ok(event) => answer(event),
                    Err(error) => answer(Event::Error {
                        message: format!("{error:#}"),
                    }),
                });
            }
            request => {
                if let Err(error) = self.handle(request) {
                    answer(Event::Error {
                        message: format!("{error:#}"),
                    });
                }
            }
        }
    }

    fn search(&self, kind: SearchKind, text: &str) -> Vec<Item> {
        match kind {
            SearchKind::Projects => self.projects.list(&self.hub.config().projects),
            SearchKind::Folders => self.folders.search(text),
            SearchKind::Clipboard => self.clipboard.list(),
            SearchKind::Emoji => search::emoji(text),
            SearchKind::Commands => search::commands(text),
            SearchKind::Wallpapers => wallpaper::list(&self.hub.config().wallpaper.dirs),
        }
    }

    fn handle(&self, request: Request) -> Result<State> {
        let hub = &self.hub;
        Ok(match request {
            Request::Status | Request::Subscribe => hub.state(),
            Request::Mode { mode } => hub.request_mode(mode),
            Request::Bar { bar } => hub.request_bar(bar),
            Request::Keyboard { keyboard } => hub.request_keyboard(keyboard),
            Request::Rotate { rotate } => hub.request_rotation(rotate),
            Request::Key(key) => {
                self.typist
                    .as_ref()
                    .context("the virtual keyboard is not available")?
                    .key(&key)?;
                hub.state()
            }
            Request::Panel { panel, action } => {
                hub.send(&Event::Panel { panel, action })?;
                hub.state()
            }
            Request::Pull {
                panel,
                amount,
                swipe,
                at,
            } => {
                hub.send(&Event::Pull {
                    panel,
                    amount,
                    swipe,
                    at,
                })?;
                hub.state()
            }
            Request::Drop {
                panel,
                speed,
                swipe,
                at,
            } => {
                hub.send(&Event::Drop {
                    panel,
                    speed,
                    swipe,
                    at,
                })?;
                hub.state()
            }
            Request::Clipboard { action, id } => {
                self.clipboard.act(action, &id)?;
                hub.state()
            }
            Request::Link { link } => {
                self.link.as_ref().context("there are no links here")?.ask(link)?;
                hub.state()
            }
            Request::Brightness { percent } => {
                self.backlight.send(percent)?;
                hub.state()
            }
            Request::Lock => {
                hub.send(&Event::Lock { locked: true })?;
                hub.state()
            }
            Request::Server { server } => hub.request_server(server),
            Request::Screenshot { area } => {
                hub.send(&Event::Screenshot { area })?;
                hub.state()
            }
            Request::Plan { from } => {
                hub.send(&Event::Plan { from })?;
                hub.state()
            }
            Request::Shown { shown } => hub.set_panel_shown(shown),
            Request::Panels { launcher, dashboard } => hub.set_panels(launcher, dashboard),
            Request::Locked { locked } => {
                if locked {
                    let config = hub.config();
                    thread::spawn(move || clipboard::forget(&config));
                }
                hub.set_locked(locked)
            }
            Request::Wallpaper { path } => {
                let state = hub.set_wallpaper(Some(wallpaper::set(path.as_ref())?));
                palette::refresh(hub);
                state
            }
            Request::Tube { colours } => {
                programs::recolour(hub, &colours)?;
                hub.state()
            }
            Request::Search { .. }
            | Request::Stats
            | Request::Defaults
            | Request::Default { .. } => {
                unreachable!("these are answered separately")
            }
            Request::Reload => {
                let state = hub.set_config(Config::load(&self.config_path)?);
                palette::refresh(hub);
                programs::refresh(hub, true);
                self.clipboard.record(hub.config().clipboard.history);
                state
            }
        })
    }
}
