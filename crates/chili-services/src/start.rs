
use std::{path::Path, sync::Arc, time::Duration};

use anyhow::{Context, Result};
use tokio::sync::mpsc::{self, UnboundedReceiver};

use crate::{
    config, greeter, hand, leds, palette, power, sensors, session, tablet, wallpaper, watch,
    backlight::Backlight, clipboard::Clipboard, config::Config, ddc::Ddc, folders::Folders,
    hub::Hub, projects::Projects, server::Services, stats::Monitor, typing::Typist,
};

/// Starts everything that watches the system and returns what requests act upon.
pub fn start() -> Result<Services> {
    let config_path = config::path()?;
    let config = Config::load(&config_path).or_else(|error| {
        log::error!("{error:#}; using the defaults");
        Config::load("/dev/null".as_ref())
    })?;
    let hub = Arc::new(Hub::new(config));

    hub.set_wallpaper(wallpaper::current());
    palette::refresh(&hub);
    tablet::spawn(&hub);
    hand::spawn(&hub);
    leds::spawn(&hub);
    crate::keep::thread("config", {
        let hub = hub.clone();
        let path = config_path.clone();
        move || {
            if let Err(error) = watch::run(&path, &hub) {
                log::warn!("config is not watched, use `chili reload`: {error:#}");
            }
        }
    });

    greeter::spawn(&hub);

    let backlight = system(&hub);
    let clipboard = Clipboard::default();
    // Only the first start of a session has it: a shell that comes back keeps the history.
    if std::env::var_os("CHILI_FIRST").is_some() {
        crate::clipboard::forget(&hub.config());
    }
    clipboard.record(hub.config().clipboard.history);
    sensors::keep_rotation(hub.clone());
    let typist = Typist::start(&hub.config().keyboard.layouts, &hub)
        .inspect_err(|error| log::warn!("the on-screen keyboard cannot type: {error:#}"))
        .ok();

    let link = Some(crate::link::Link::spawn(&hub));
    Ok(Services {
            hub,
            link,
            typist,
            clipboard,
            projects: Projects::default(),
            folders: Folders::default(),
            backlight,
            monitor: Monitor::find(),
            config_path,
    })
}

/// The session has ended, see `bin/chili-shell`.
pub fn forget() -> Result<()> {
    crate::clipboard::forget(&Config::load(&config::path()?)?);
    Ok(())
}

/// Starts only what the login screen needs: nothing that acts for a user.
pub fn start_greeter() -> Result<Services> {
    let mut config = greeter::config();
    // It has no history to clear.
    config.clipboard.forget = false;
    let hub = Arc::new(Hub::new(config));
    greeter::look(&hub);
    tablet::spawn(&hub);
    leds::spawn(&hub);
    let backlight = system(&hub);
    sensors::keep_rotation(hub.clone());
    Ok(Services {
        hub,
        link: None,
        typist: None,
        clipboard: Clipboard::default(),
        projects: Projects::default(),
        folders: Folders::default(),
        backlight,
        monitor: Monitor::find(),
        config_path: greeter::home().join("chili-shell/config.toml"),
    })
}

/// Follows the system on a thread of its own, and returns what sets the brightness.
fn system(hub: &Arc<Hub>) -> mpsc::UnboundedSender<u8> {
    let (backlight, mut brightness) = mpsc::unbounded_channel();
    crate::keep::thread("system", {
        let hub = hub.clone();
        move || watch_system(hub.clone(), &mut brightness)
    });
    backlight
}

/// Runs everything that talks to D-Bus.
fn watch_system(hub: Arc<Hub>, brightness: &mut UnboundedReceiver<u8>) {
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
            report("shutdown", session::guard_shutdown(bus.clone(), hub.clone())),
            report(
                "session",
                session::follow_session(bus.clone(), hub.clone(), state.clone())
            ),
            report("power button", power::follow(bus.clone(), hub.clone(), state)),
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
    requests: &mut UnboundedReceiver<u8>,
) -> Result<()> {
    let Some(backlight) = Backlight::find(Path::new("/sys/class/backlight")) else {
        return control_monitors(hub, requests).await;
    };
    backlight.follow(hub.clone());
    while let Some(percent) = latest(requests).await {
        if let Err(error) = backlight.set(bus, percent).await {
            log::warn!("brightness: {error:#}");
        }
    }
    Ok(())
}

/// External monitors, for a computer without a backlight of its own.
async fn control_monitors(hub: &Arc<Hub>, requests: &mut UnboundedReceiver<u8>) -> Result<()> {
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
        if follow_monitors(hub, &ddc, requests).await {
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
