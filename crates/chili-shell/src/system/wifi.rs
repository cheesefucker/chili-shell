//! Joins a wireless network and tells how it ended.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use anyhow::{Context, Result};
use futures_util::StreamExt;
use zbus::{Connection, MatchRule, MessageStream, ObjectPath, OwnedObjectPath, OwnedVariant, Variant, message::Type};

use super::{
    dbus::{all, get},
    status::{Guard, NM, NM_ROOT, access_points, saved},
};

/// The network asks for an address for 45 seconds, and the way there takes some too.
const PATIENCE: Duration = Duration::from_secs(70);

type Settings = HashMap<String, HashMap<String, OwnedVariant>>;

/// Why a network was not joined.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// The password is wrong, or there is none.
    Password,
    Gone,
    Address,
    Other,
}

/// How far the joining is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joining {
    Going,
    Joined,
    Refused(Refused),
}

/// An attempt to join a network; the task that does it writes here.
#[derive(Clone)]
pub struct Attempt {
    pub ssid: String,
    state: Arc<Mutex<Joining>>,
}

impl Attempt {
    pub fn state(&self) -> Joining {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Whether the network can have such a password at all.
pub fn plausible(guard: Guard, password: &str) -> bool {
    match guard {
        Guard::Psk => (8..=63).contains(&password.len()) || (password.len() == 64 && password.bytes().all(|b| b.is_ascii_hexdigit())),
        _ => !password.is_empty(),
    }
}

/// Joins the network in the background, with a new password if there is one.
pub fn join(runtime: &tokio::runtime::Handle, ssid: String, password: Option<String>) -> Attempt {
    let state = Arc::new(Mutex::new(Joining::Going));
    let attempt = Attempt { ssid: ssid.clone(), state: state.clone() };
    runtime.spawn(async move {
        let end = match tokio::time::timeout(PATIENCE, go(&ssid, password)).await {
            Ok(Ok(end)) => end,
            Ok(Err(error)) => {
                log::warn!("joining a network failed: {error:#}");
                Joining::Refused(Refused::Other)
            }
            Err(_) => Joining::Refused(Refused::Other),
        };
        log::info!("joining a network: {end:?}");
        *state.lock().unwrap_or_else(PoisonError::into_inner) = end;
    });
    attempt
}

async fn go(ssid: &str, password: Option<String>) -> Result<Joining> {
    let conn = Connection::system().await?;
    // The signals have a connection for themselves: unread ones would hold up the answers.
    let rule = MatchRule::builder().msg_type(Type::Signal).sender(NM).member("StateChanged").build()?;
    let mut signals = MessageStream::for_match_rule(rule, &Connection::system().await?, None).await?;

    // Everything is read anew: what the list shows can be gone by now.
    let Some((device, points)) = access_points(&conn).await? else {
        return Ok(Joining::Refused(Refused::Gone));
    };
    let Some(point) = points.into_iter().filter(|p| p.ssid == ssid).max_by_key(|p| p.strength) else {
        return Ok(Joining::Refused(Refused::Gone));
    };
    let known = saved(&conn, &device).await.into_iter().find(|(_, name)| name == ssid).map(|(path, _)| path);
    let device = ObjectPath::try_from(device.as_str())?;
    let (active, added): (OwnedObjectPath, Option<OwnedObjectPath>) = if let Some(known) = known {
        if let Some(password) = &password {
            change_password(&conn, &known, point.guard, password).await?;
        }
        let none = ObjectPath::try_from("/")?;
        let reply = conn
            .call_method(Some(NM), NM_ROOT, Some(NM), "ActivateConnection", &(ObjectPath::try_from(known.as_str())?, &device, none))
            .await?;
        (reply.body().deserialize()?, None)
    } else {
        let mut settings: HashMap<&str, HashMap<&str, Variant>> = HashMap::new();
        if let Some(password) = &password {
            let security = HashMap::from([("key-mgmt", Variant::from(key_management(point.guard))), ("psk", Variant::from(password.as_str()))]);
            settings.insert("802-11-wireless-security", security);
        }
        let reply = conn
            .call_method(Some(NM), NM_ROOT, Some(NM), "AddAndActivateConnection", &(settings, &device, ObjectPath::try_from(point.path.as_str())?))
            .await?;
        let (added, active): (OwnedObjectPath, OwnedObjectPath) = reply.body().deserialize()?;
        (active, Some(added))
    };

    let end = follow(&mut signals, device.as_str(), active.as_str(), password.is_some()).await?;
    // A new one with a wrong password would only fail again by itself.
    if end == Joining::Refused(Refused::Password)
        && let Some(added) = added
    {
        conn.call_method(Some(NM), added.as_str(), Some(CONNECTION), "Delete", &()).await?;
    }
    Ok(end)
}

const CONNECTION: &str = "org.freedesktop.NetworkManager.Settings.Connection";

fn key_management(guard: Guard) -> &'static str {
    if guard == Guard::Sae { "sae" } else { "wpa-psk" }
}

/// Writes another password into a saved connection, and leaves the rest of it as it is.
async fn change_password(conn: &Connection, connection: &str, guard: Guard, password: &str) -> Result<()> {
    let reply = conn.call_method(Some(NM), connection, Some(CONNECTION), "GetSettings", &()).await?;
    let mut settings: Settings = reply.body().deserialize()?;
    let security = settings.entry("802-11-wireless-security".into()).or_default();
    if !security.contains_key("key-mgmt") {
        security.insert("key-mgmt".into(), OwnedVariant::try_from(Variant::from(key_management(guard)))?);
    }
    security.insert("psk".into(), OwnedVariant::try_from(Variant::from(password))?);
    // Kept by the system, as nobody else is there to be asked for it.
    security.insert("psk-flags".into(), OwnedVariant::try_from(Variant::from(0u32))?);
    conn.call_method(Some(NM), connection, Some(CONNECTION), "Update", &(settings,)).await?;
    Ok(())
}

/// Waits until the active connection is up or over.
async fn follow(signals: &mut MessageStream, device: &str, active: &str, typed: bool) -> Result<Joining> {
    let mut why = 0;
    loop {
        let message = signals.next().await.context("the bus is gone")??;
        let header = message.header();
        let path = header.path().map(|p| p.as_str().to_owned()).unwrap_or_default();
        if path == device {
            let Ok((now, _, reason)) = message.body().deserialize::<(u32, u32, u32)>() else {
                continue;
            };
            // 120 is failed.
            if now == 120 {
                why = reason;
            }
        } else if path == active {
            let Ok((now, reason)) = message.body().deserialize::<(u32, u32)>() else {
                continue;
            };
            match now {
                2 => return Ok(Joining::Joined),
                4 => {
                    // The device can tell why a moment later.
                    if why == 0
                        && let Ok(Some(Ok(late))) = tokio::time::timeout(Duration::from_millis(300), signals.next()).await
                        && late.header().path().is_some_and(|p| p.as_str() == device)
                        && let Ok((120, _, reason)) = late.body().deserialize::<(u32, u32, u32)>()
                    {
                        why = reason;
                    }
                    return Ok(Joining::Refused(refusal(why, reason, typed)));
                }
                _ => {}
            }
        }
    }
}

/// What the reasons of the device and of the active connection mean.
fn refusal(device: u32, active: u32, typed: bool) -> Refused {
    match (device, active) {
        (7, _) | (_, 9 | 10) => Refused::Password,
        // The supplicant gave up: with a password that was just typed it is most likely that.
        (8..=11, _) if typed => Refused::Password,
        (5 | 15..=17, _) | (_, 5) => Refused::Address,
        (53, _) => Refused::Gone,
        _ => Refused::Other,
    }
}

/// The wireless device, if the service has one.
pub async fn device(conn: &Connection) -> Result<Option<String>> {
    let reply = conn.call_method(Some(NM), NM_ROOT, Some(NM), "GetDevices", &()).await?;
    let devices: Vec<OwnedObjectPath> = reply.body().deserialize()?;
    for device in devices {
        let Ok(d) = all(conn, NM, device.as_str(), "org.freedesktop.NetworkManager.Device").await else {
            continue;
        };
        if get::<u32>(&d, "DeviceType") == Some(2) {
            return Ok(Some(device.to_string()));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_that_cannot_be_right_is_not_tried() {
        assert!(!plausible(Guard::Psk, ""));
        assert!(!plausible(Guard::Psk, "1234567"));
        assert!(plausible(Guard::Psk, "12345678"));
        assert!(plausible(Guard::Psk, &"a".repeat(64)));
        assert!(!plausible(Guard::Psk, &"z".repeat(64)));
        assert!(plausible(Guard::Sae, "1"));
        assert!(!plausible(Guard::Sae, ""));
    }

    #[test]
    fn missing_secrets_ask_for_the_password_again() {
        assert_eq!(refusal(7, 0, false), Refused::Password);
        assert_eq!(refusal(0, 9, false), Refused::Password);
        assert_eq!(refusal(11, 3, true), Refused::Password);
        assert_eq!(refusal(11, 3, false), Refused::Other);
        assert_eq!(refusal(5, 3, true), Refused::Address);
        assert_eq!(refusal(53, 3, false), Refused::Gone);
    }
}
