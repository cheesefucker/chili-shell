mod backlight;
mod clipboard;
mod config;
mod ddc;
mod defaults;
mod folders;
mod hub;
mod hyprland;
mod keymap;
mod leds;
mod palette;
mod pen;
mod programs;
mod projects;
mod regions;
mod search;
mod sensors;
mod server;
mod session;
mod stats;
mod tablet;
mod typing;
mod wallpaper;
mod watch;

use std::{path::Path, sync::Arc, thread, time::Duration};

use anyhow::{Context, Result};
use env_logger::Env;
use tokio::sync::mpsc::{self, UnboundedReceiver};

use crate::{
    backlight::Backlight, clipboard::Clipboard, config::Config, ddc::Ddc, folders::Folders,
    hub::Hub, projects::Projects, server::Services, stats::Monitor, typing::Typist,
};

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

    hub.set_wallpaper(wallpaper::current());
    palette::refresh(&hub);
    tablet::spawn(&hub);
    pen::spawn(&hub);
    leds::spawn(&hub);
    thread::spawn({
        let hub = hub.clone();
        let path = config_path.clone();
        move || {
            if let Err(error) = watch::run(&path, &hub) {
                log::warn!("config is not watched, use `chili reload`: {error:#}");
            }
        }
    });

    let (backlight, brightness) = mpsc::unbounded_channel();
    thread::spawn({
        let hub = hub.clone();
        move || watch_system(hub, brightness)
    });
    let clipboard = Clipboard::default();
    clipboard.record(hub.config().clipboard.history);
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
            clipboard,
            projects: Projects::default(),
            folders: Folders::default(),
            backlight,
            monitor: Monitor::find(),
            config_path,
        },
    )
}

/// Runs everything that talks to D-Bus.
fn watch_system(hub: Arc<Hub>, brightness: UnboundedReceiver<u8>) {
    let run = async {
        let bus = zbus::Connection::system().await.context("no system bus")?;
        let state = hub.watch();
        let sensors = sensors::follow_accelerometer(bus.clone(), hub.clone(), state.clone());
        let rotation = sensors::apply_rotation(hub.clone(), state.clone());
        tokio::join!(
            report("rotation sensor", sensors),
            report("rotation", rotation),
            report("brightness", control_backlight(&hub, &bus, brightness)),
            report(
                "sleep",
                session::guard_sleep(bus.clone(), hub.clone(), state.clone())
            ),
            report(
                "session",
                session::follow_session(bus.clone(), hub.clone(), state)
            ),
        );
        anyhow::Ok(())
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

async fn report(name: &str, task: impl Future<Output = Result<()>>) {
    if let Err(error) = task.await {
        log::warn!("{name}: {error:#}");
    }
}

/// Buttons on a monitor do not tell anybody, so it is asked from time to time.
const DDC_POLL: Duration = Duration::from_secs(15);
/// A monitor may be turned on, or ddcutil installed, later.
const DDC_SEARCH: Duration = Duration::from_secs(60);

async fn control_backlight(
    hub: &Arc<Hub>,
    bus: &zbus::Connection,
    mut requests: UnboundedReceiver<u8>,
) -> Result<()> {
    let Some(backlight) = Backlight::find(Path::new("/sys/class/backlight")) else {
        return control_monitors(hub, requests).await;
    };
    backlight.follow(hub.clone());
    while let Some(percent) = latest(&mut requests).await {
        if let Err(error) = backlight.set(bus, percent).await {
            log::warn!("brightness: {error:#}");
        }
    }
    Ok(())
}

/// External monitors, for a computer without a backlight of its own.
async fn control_monitors(hub: &Arc<Hub>, mut requests: UnboundedReceiver<u8>) -> Result<()> {
    loop {
        let Some(ddc) = Ddc::find().await else {
            tokio::select! {
                _ = tokio::time::sleep(DDC_SEARCH) => {}
                request = requests.recv() => {
                    if request.is_none() {
                        return Ok(());
                    }
                }
            }
            continue;
        };
        log::info!("brightness of the monitors through DDC/CI");
        if follow_monitors(hub, &ddc, &mut requests).await {
            return Ok(());
        }
        hub.set_brightness(None);
    }
}

/// Returns true when nobody can ask any more, and false when the monitors are lost.
async fn follow_monitors(hub: &Arc<Hub>, ddc: &Ddc, requests: &mut UnboundedReceiver<u8>) -> bool {
    let mut poll = tokio::time::interval(DDC_POLL);
    loop {
        tokio::select! {
            _ = poll.tick() => match ddc.percent().await {
                Ok(percent) => hub.set_brightness(Some(percent)),
                Err(error) => {
                    log::warn!("brightness: {error:#}");
                    return false;
                }
            },
            percent = latest(requests) => {
                let Some(percent) = percent else {
                    return true;
                };
                hub.set_brightness(Some(percent));
                if let Err(error) = ddc.set(percent).await {
                    log::warn!("brightness: {error:#}");
                }
                poll.reset();
            }
        }
    }
}

/// Only the latest position of a dragged slider matters.
async fn latest(requests: &mut UnboundedReceiver<u8>) -> Option<u8> {
    let mut percent = requests.recv().await?;
    while let Ok(newer) = requests.try_recv() {
        percent = newer;
    }
    Some(percent)
}
