//! The power button of the computer. By itself logind turns the computer off with it; while the
//! shell runs it holds the button and does what the config says, as on a phone. If the shell
//! falls, logind has the button again.

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use anyhow::Result;
use chili_ipc::{Event, Panel, Visibility};
use evdev::{Device, EventSummary, KeyCode};
use futures_util::StreamExt;
use tokio::sync::{mpsc, watch::Receiver};
use zbus::Connection;

use crate::{
    config::PowerButton,
    hub::Hub,
    session::{self, ManagerProxy},
};

/// The press that wakes the computer, or lights the screen, comes as a common one around that time.
const WAKING: Duration = Duration::from_secs(2);
/// One button may be there as two devices.
const TWICE: Duration = Duration::from_millis(600);

/// Whether the screens are off because nobody is here, and since when it is so.
static DARK: Mutex<Option<(bool, Instant)>> = Mutex::new(None);

/// The shell turned the screens off, or on again.
pub fn screens(dark: bool) {
    *DARK.lock().unwrap_or_else(PoisonError::into_inner) = Some((dark, Instant::now()));
}

/// What decides whether a press asks for something, or only wakes.
#[derive(Default)]
struct Presses {
    asleep: bool,
    woke: Option<Instant>,
    last: Option<Instant>,
}

impl Presses {
    fn sleeps(&mut self, start: bool, now: Instant) {
        self.asleep = start;
        if !start {
            self.woke = Some(now);
        }
    }

    fn counts(&mut self, dark: Option<(bool, Instant)>, now: Instant) -> bool {
        let recent = |at: Option<Instant>, span: Duration| at.is_some_and(|at| now.saturating_duration_since(at) < span);
        let again = recent(self.last, TWICE);
        self.last = Some(now);
        let lights = dark.is_some_and(|(dark, since)| dark || recent(Some(since), WAKING));
        !again && !self.asleep && !recent(self.woke, WAKING) && !lights
    }
}

/// Follows every power button. Reading input devices needs the `input` group.
fn buttons(sender: &mpsc::UnboundedSender<()>) -> bool {
    let mut found = false;
    for (path, device) in evdev::enumerate() {
        if !device.supported_keys().is_some_and(|keys| keys.contains(KeyCode::KEY_POWER)) {
            continue;
        }
        found = true;
        let name = device.name().unwrap_or("unnamed").to_owned();
        log::info!("power button: {name} ({})", path.display());
        let sender = sender.clone();
        std::thread::spawn(move || {
            if let Err(error) = read(device, &sender) {
                log::warn!("power button {name}: {error}");
            }
        });
    }
    found
}

fn read(mut device: Device, sender: &mpsc::UnboundedSender<()>) -> std::io::Result<()> {
    loop {
        for event in device.fetch_events()? {
            if let EventSummary::Key(_, KeyCode::KEY_POWER, 1) = event.destructure()
                && sender.send(()).is_err()
            {
                return Ok(());
            }
        }
    }
}

pub async fn follow(bus: Connection, hub: Arc<Hub>, state: Receiver<chili_ipc::State>) -> Result<()> {
    let (sender, mut pressed) = mpsc::unbounded_channel();
    if !buttons(&sender) {
        log::warn!("no readable power button, logind keeps it");
        return Ok(());
    }
    let (changed, mut configs) = mpsc::unbounded_channel();
    hub.listen(Box::new(move |event| {
        if let Event::Config { config } = event {
            let _ = changed.send(config.power.button);
        }
    }));
    let manager = ManagerProxy::new(&bus).await?;
    let mut sleeps = manager.receive_prepare_for_sleep().await?;
    let mut presses = Presses::default();
    let mut button = PowerButton::System;
    let mut held = None;
    loop {
        tokio::select! {
            biased;
            Some(sleep) = sleeps.next() => presses.sleeps(sleep.args()?.start, Instant::now()),
            Some(wanted) = configs.recv() => {
                button = wanted;
                if button == PowerButton::System {
                    held = None;
                } else if held.is_none() {
                    held = Some(manager.inhibit("handle-power-key", "chili-shell", "The shell has the power button", "block").await?);
                }
            }
            Some(()) = pressed.recv() => {
                let dark = *DARK.lock().unwrap_or_else(PoisonError::into_inner);
                let counts = presses.counts(dark, Instant::now());
                log::info!("the power button is pressed, {}", if counts { "for something" } else { "only to wake" });
                if counts && let Err(error) = act(button, &manager, &hub, &state).await {
                    log::error!("the power button: {error:#}");
                    let _ = hub.send(&Event::Error { message: format!("The power button: {error}") });
                }
            }
        }
    }
}

async fn act(button: PowerButton, manager: &ManagerProxy<'_>, hub: &Hub, state: &Receiver<chili_ipc::State>) -> Result<()> {
    match button {
        PowerButton::Sleep => {
            session::lock(hub, &mut state.clone()).await;
            manager.suspend(false).await?;
        }
        PowerButton::Lock => session::lock(hub, &mut state.clone()).await,
        PowerButton::Menu if !state.borrow().locked => hub.send(&Event::Panel { panel: Panel::Power, action: Visibility::Toggle })?,
        PowerButton::Menu | PowerButton::System => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_press_that_wakes_does_not_send_to_sleep_again() {
        let start = Instant::now();
        let at = |seconds: f32| start + Duration::from_secs_f32(seconds);
        let mut presses = Presses::default();
        assert!(presses.counts(None, at(0.0)));
        // The same press from the other device.
        assert!(!presses.counts(None, at(0.1)));
        presses.sleeps(true, at(1.0));
        // It may come before logind tells that the computer woke, or right after.
        assert!(!presses.counts(None, at(10.0)));
        presses.sleeps(false, at(11.0));
        assert!(!presses.counts(None, at(12.0)));
        assert!(presses.counts(None, at(14.0)));
    }

    #[test]
    fn a_dark_screen_only_lights() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut presses = Presses::default();
        assert!(!presses.counts(Some((true, start)), at(60)));
        assert!(!presses.counts(Some((false, at(70))), at(71)));
        assert!(presses.counts(Some((false, at(70))), at(80)));
    }
}
