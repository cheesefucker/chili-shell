mod config;
mod hub;
mod server;
mod tablet;
mod watch;

use std::{sync::Arc, thread};

use anyhow::{Context, Result};
use env_logger::Env;

use crate::{config::Config, hub::Hub};

fn main() -> Result<()> {
    env_logger::Builder::from_env(Env::default().default_filter_or("info")).init();

    let socket =
        chili_ipc::socket_path().context("neither CHILI_SOCKET nor XDG_RUNTIME_DIR is set")?;
    let listener = server::bind(&socket)?;

    let config_path = config::path()?;
    let config = Config::load(&config_path).or_else(|error| {
        log::error!("{error:#}; using the defaults");
        Config::load("/dev/null".as_ref())
    })?;
    let hub = Arc::new(Hub::new(config));

    tablet::spawn(&hub);
    thread::spawn({
        let hub = hub.clone();
        let path = config_path.clone();
        move || {
            if let Err(error) = watch::run(&path, &hub) {
                log::warn!("config is not watched, use `chili reload`: {error:#}");
            }
        }
    });

    log::info!("listening on {}", socket.display());
    server::run(listener, hub, config_path)
}
