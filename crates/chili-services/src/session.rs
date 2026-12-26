//! Locking on behalf of logind: `loginctl lock-session` and sleep.

use std::{sync::Arc, time::Duration};

use anyhow::Result;
use chili_ipc::Event;
use futures_util::StreamExt;
use tokio::{sync::watch::Receiver, time::timeout};
use zbus::{Connection, OwnedFd, OwnedObjectPath, proxy};

use crate::{clipboard, hub::Hub};

/// logind itself does not wait longer than five seconds.
const LOCK_TIMEOUT: Duration = Duration::from_secs(4);

#[proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
pub trait Manager {
    fn get_session(&self, id: &str) -> zbus::Result<OwnedObjectPath>;
    fn inhibit(&self, what: &str, who: &str, why: &str, mode: &str) -> zbus::Result<OwnedFd>;
    fn suspend(&self, interactive: bool) -> zbus::Result<()>;
    #[zbus(signal)]
    fn prepare_for_sleep(&self, start: bool) -> zbus::Result<()>;
    #[zbus(signal)]
    fn prepare_for_shutdown(&self, start: bool) -> zbus::Result<()>;
}

#[proxy(
    interface = "org.freedesktop.login1.Session",
    default_service = "org.freedesktop.login1"
)]
trait Session {
    #[zbus(property)]
    fn id(&self) -> zbus::Result<String>;
    fn set_locked_hint(&self, locked: bool) -> zbus::Result<()>;
    #[zbus(signal)]
    fn lock(&self) -> zbus::Result<()>;
    #[zbus(signal)]
    fn unlock(&self) -> zbus::Result<()>;
}

/// The sound of the lock is over after this, with the way to the speakers.
pub const LATCH: Duration = Duration::from_millis(450);

/// Locks the screen and waits until it is, but not for long.
pub async fn lock(hub: &Hub, state: &mut Receiver<chili_ipc::State>) {
    let before = state.borrow().locked;
    match hub.send(&Event::Lock { locked: true }) {
        Ok(()) => {
            let locked = state.wait_for(|state| state.locked);
            if timeout(LOCK_TIMEOUT, locked).await.is_err() {
                log::error!("the screen is not locked in time");
            } else if !before && hub.config().lock.sound > 0.0 {
                // Sleep would cut the sound, and its rest would come after waking.
                tokio::time::sleep(LATCH).await;
            }
        }
        Err(error) => log::error!("cannot lock: {error:#}"),
    }
}

/// Clears the history of the clipboard, and does not keep logind waiting for long.
async fn forget(hub: &Hub) {
    let config = hub.config();
    let forgets = tokio::task::spawn_blocking(move || clipboard::forget(&config));
    if timeout(LOCK_TIMEOUT, forgets).await.is_err() {
        log::error!("the history of the clipboard is not cleared in time");
    }
}

/// Clears the history of the clipboard before the computer is turned off.
pub async fn guard_shutdown(bus: Connection, hub: Arc<Hub>) -> Result<()> {
    let manager = ManagerProxy::new(&bus).await?;
    let mut shutdowns = manager.receive_prepare_for_shutdown().await?;
    let inhibitor = manager.inhibit("shutdown", "chili-shell", "Clear the clipboard", "delay").await?;
    while let Some(shutdown) = shutdowns.next().await {
        if shutdown.args()?.start {
            forget(&hub).await;
            break;
        }
    }
    // Letting go of the descriptor lets the computer turn off.
    drop(inhibitor);
    Ok(())
}

/// Locks the screen before the computer falls asleep.
pub async fn guard_sleep(
    bus: Connection,
    hub: Arc<Hub>,
    mut state: Receiver<chili_ipc::State>,
) -> Result<()> {
    let manager = ManagerProxy::new(&bus).await?;
    let mut sleeps = manager.receive_prepare_for_sleep().await?;
    let inhibit = || manager.inhibit("sleep", "chili-shell", "Lock the screen", "delay");
    let mut inhibitor = Some(inhibit().await?);
    while let Some(sleep) = sleeps.next().await {
        if !sleep.args()?.start {
            inhibitor = Some(inhibit().await?);
            continue;
        }
        let locks = async {
            if hub.config().lock.before_sleep {
                lock(&hub, &mut state).await;
            }
        };
        tokio::join!(locks, forget(&hub));
        // Letting go of the descriptor lets the computer sleep.
        inhibitor.take();
    }
    Ok(())
}

/// Obeys `loginctl lock-session` and `unlock-session`, and reports the state back.
pub async fn follow_session(
    bus: Connection,
    hub: Arc<Hub>,
    mut state: Receiver<chili_ipc::State>,
) -> Result<()> {
    // Signals come from the real path of the session, not from the alias.
    let id = SessionProxy::new(&bus, "/org/freedesktop/login1/session/auto")
        .await?
        .id()
        .await?;
    let path = ManagerProxy::new(&bus).await?.get_session(&id).await?;
    let session = SessionProxy::new(&bus, path).await?;
    let mut locks = session.receive_lock().await?;
    let mut unlocks = session.receive_unlock().await?;
    let mut locked = false;
    loop {
        let request = tokio::select! {
            Some(_) = locks.next() => Some(true),
            Some(_) = unlocks.next() => Some(false),
            change = state.changed() => {
                change?;
                None
            }
        };
        if let Some(locked) = request
            && let Err(error) = hub.send(&Event::Lock { locked })
        {
            log::error!("{error:#}");
        }
        let now = state.borrow_and_update().locked;
        if now != locked {
            locked = now;
            session.set_locked_hint(locked).await?;
        }
    }
}
