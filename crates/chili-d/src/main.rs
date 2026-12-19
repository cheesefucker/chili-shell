mod config;
mod hub;
mod hyprland;
mod keymap;
mod sensors;
mod server;
mod tablet;
mod typing;
mod watch;

use std::{sync::Arc, thread};

use anyhow::{Context, Result};
use env_logger::Env;

use crate::{config::Config, hub::Hub, server::Services, typing::Typist};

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

    thread::spawn({
        let hub = hub.clone();
        move || watch_system(hub)
    });
    sensors::keep_rotation(hub.clone());
    let typist = Typist::start(&hub.config().keyboard.layouts, &hub)
        .inspect_err(|error| log::warn!("the on-screen keyboard cannot type: {error:#}"))
        .ok();

    log::info!("listening on {}", socket.display());
    server::run(
        listener,
        Services {
            hub,
            typist,
            config_path,
        },
    )
}

/// Runs everything that talks to D-Bus.
fn watch_system(hub: Arc<Hub>) {
    let run = async {
        let state = hub.watch();
        let sensors = async {
            let bus = zbus::Connection::system().await?;
            sensors::follow_accelerometer(bus, hub.clone(), state.clone()).await
        };
        let sensors = async {
            if let Err(error) = sensors.await {
                log::warn!("{error:#}");
            }
        };
        let rotation = sensors::apply_rotation(hub.clone(), state.clone());
        let (_, rotation) = tokio::join!(sensors, rotation);
        rotation
    };
    let result = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(anyhow::Error::from)
        .and_then(|runtime| runtime.block_on(run));
    if let Err(error) = result {
        log::error!("{error:#}");
    }
}
