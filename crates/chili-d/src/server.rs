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
use chili_ipc::{Event, Request, State};

use crate::{
    config::Config,
    hub::{Hub, line},
    typing::Typist,
};

const WRITE_TIMEOUT: Duration = Duration::from_millis(500);

pub fn bind(path: &Path) -> Result<UnixListener> {
    match UnixListener::bind(path) {
        Err(error) if error.kind() == ErrorKind::AddrInUse => {
            if UnixStream::connect(path).is_ok() {
                bail!("another chili-d is listening on {}", path.display());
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
    pub config_path: PathBuf,
}

pub fn run(listener: UnixListener, services: Services) -> Result<()> {
    let services = Arc::new(services);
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

fn serve(stream: UnixStream, services: &Services) -> Result<()> {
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

impl Services {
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
            Request::Reload => hub.set_config(Config::load(&self.config_path)?),
        })
    }
}
