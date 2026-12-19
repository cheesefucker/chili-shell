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

pub fn run(listener: UnixListener, hub: Arc<Hub>, config_path: PathBuf) -> Result<()> {
    loop {
        let (stream, _) = listener.accept().context("cannot accept a connection")?;
        let hub = hub.clone();
        let config_path = config_path.clone();
        thread::spawn(move || {
            if let Err(error) = serve(stream, &hub, &config_path) {
                log::debug!("client: {error:#}");
            }
        });
    }
}

fn serve(stream: UnixStream, hub: &Hub, config_path: &Path) -> Result<()> {
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    let mut writer = stream.try_clone()?;
    for request in BufReader::new(stream).lines() {
        let reply = match serde_json::from_str(&request?) {
            Ok(Request::Subscribe) => return hub.subscribe(writer),
            Ok(request) => handle(request, hub, config_path),
            Err(error) => Err(error.into()),
        };
        let event = match reply {
            Ok(state) => Event::State(state),
            Err(error) => Event::Error {
                message: format!("{error:#}"),
            },
        };
        writer.write_all(&line(&event)?)?;
    }
    Ok(())
}

fn handle(request: Request, hub: &Hub, config_path: &Path) -> Result<State> {
    Ok(match request {
        Request::Status | Request::Subscribe => hub.state(),
        Request::Mode { mode } => hub.request_mode(mode),
        Request::Bar { bar } => hub.request_bar(bar),
        Request::Reload => hub.set_config(Config::load(config_path)?),
    })
}
