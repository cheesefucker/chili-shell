//! The players of the session through MPRIS.

use std::{collections::BTreeMap, time::Instant};

use futures_util::StreamExt;
use tokio::sync::mpsc;
use zbus::{Connection, MatchRule, MessageStream, message::Type, OwnedVariant as OwnedValue, Variant as Value};

use super::dbus;

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Player {
    pub bus: String,
    pub identity: String,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art: String,
    /// Seconds; 0 when unknown.
    pub length: f64,
    /// Seconds, at the moment `at`.
    pub position: f64,
    pub at: Option<Instant>,
    pub can_control: bool,
    pub can_next: bool,
    pub can_previous: bool,
    pub can_play: bool,
    pub can_seek: bool,
    pub can_raise: bool,
    pub shuffle: Option<bool>,
    /// "None", "Track" or "Playlist", when it can loop.
    pub looping: Option<String>,
    pub track: String,
}

impl Player {
    /// Where it is now.
    pub fn now(&self) -> f64 {
        let moved = if self.playing { self.at.map_or(0.0, |at| at.elapsed().as_secs_f64()) } else { 0.0 };
        let now = self.position + moved;
        if self.length > 0.0 { now.min(self.length) } else { now }
    }
}

#[derive(Debug, Clone)]
pub enum Ask {
    Toggle(String),
    Next(String),
    Previous(String),
    /// Seconds from the start.
    SetPosition(String, f64),
    Shuffle(String, bool),
    Loop(String, String),
    Raise(String),
}

fn text_list(value: Option<&OwnedValue>) -> String {
    let Some(value) = value else { return String::new() };
    if let Ok(list) = Vec::<String>::try_from(value.try_clone().unwrap_or_else(|_| Value::from("").try_to_owned().unwrap())) {
        return list.join(", ");
    }
    value.try_clone().ok().and_then(|v| String::try_from(v).ok()).unwrap_or_default()
}

async fn read(conn: &Connection, bus: &str) -> Option<Player> {
    let base = dbus::all(conn, bus, PATH, "org.mpris.MediaPlayer2").await.ok()?;
    let props = dbus::all(conn, bus, PATH, PLAYER).await.ok()?;
    let meta: std::collections::HashMap<String, OwnedValue> = dbus::get(&props, "Metadata").unwrap_or_default();
    let length = meta
        .get("mpris:length")
        .and_then(|v| {
            let v = v.try_clone().ok()?;
            i64::try_from(v.try_clone().ok()?).ok().or_else(|| u64::try_from(v).ok().map(|u| u as i64))
        })
        .unwrap_or(0) as f64
        / 1e6;
    let position = dbus::get::<i64>(&props, "Position").unwrap_or(0) as f64 / 1e6;
    let track = meta
        .get("mpris:trackid")
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| zbus::OwnedObjectPath::try_from(v).ok().map(|p| p.to_string()))
        .unwrap_or_default();
    Some(Player {
        bus: bus.to_owned(),
        identity: dbus::text(&base, "Identity"),
        can_raise: dbus::get::<bool>(&base, "CanRaise").unwrap_or(false),
        playing: dbus::text(&props, "PlaybackStatus") == "Playing",
        title: text_list(meta.get("xesam:title")),
        artist: text_list(meta.get("xesam:artist")),
        album: text_list(meta.get("xesam:album")),
        art: text_list(meta.get("mpris:artUrl")),
        length,
        position,
        at: Some(Instant::now()),
        can_control: dbus::get::<bool>(&props, "CanControl").unwrap_or(true),
        can_next: dbus::get::<bool>(&props, "CanGoNext").unwrap_or(false),
        can_previous: dbus::get::<bool>(&props, "CanGoPrevious").unwrap_or(false),
        can_play: dbus::get::<bool>(&props, "CanPlay").unwrap_or(false) || dbus::get::<bool>(&props, "CanPause").unwrap_or(false),
        can_seek: dbus::get::<bool>(&props, "CanSeek").unwrap_or(false),
        shuffle: dbus::get::<bool>(&props, "Shuffle"),
        looping: dbus::get::<String>(&props, "LoopStatus"),
        track,
    })
}

async fn names(conn: &Connection) -> Vec<String> {
    let Ok(proxy) = zbus::fdo::DBusProxy::new(conn).await else { return Vec::new() };
    proxy
        .list_names()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|n| n.to_string())
        .filter(|n| n.starts_with(PREFIX))
        .collect()
}

/// Follows the players; the sender takes what the hand does.
pub fn spawn(runtime: &tokio::runtime::Handle, tell: impl Fn(Vec<Player>) + Send + Sync + 'static) -> mpsc::UnboundedSender<Ask> {
    let (send, asks) = mpsc::unbounded_channel::<Ask>();
    let asks = std::sync::Arc::new(tokio::sync::Mutex::new(asks));
    let tell = std::sync::Arc::new(tell);
    chili_services::keep::task(runtime, "players", move || {
        let (tell, asks) = (tell.clone(), asks.clone());
        async move {
            let mut asks = asks.lock_owned().await;
            if let Err(error) = run(&*tell, &mut asks).await {
                log::warn!("no players: {error}");
            }
        }
    });
    send
}

async fn run(tell: &(impl Fn(Vec<Player>) + Send + Sync), asks: &mut mpsc::UnboundedReceiver<Ask>) -> zbus::Result<()> {
    let conn = Connection::session().await?;
    let mut players: BTreeMap<String, Player> = BTreeMap::new();
    // Unique names of the players, to know who sends a signal.
    let mut owners: BTreeMap<String, String> = BTreeMap::new();
    let proxy = zbus::fdo::DBusProxy::new(&conn).await?;
    let refresh = async |players: &mut BTreeMap<String, Player>, owners: &mut BTreeMap<String, String>, only: Option<&str>| {
        let list = match only {
            Some(bus) => vec![bus.to_owned()],
            None => names(&conn).await,
        };
        if only.is_none() {
            players.retain(|k, _| list.contains(k));
        }
        for bus in list {
            match read(&conn, &bus).await {
                Some(player) => {
                    players.insert(bus.clone(), player);
                    if let Ok(name) = zbus::names::BusName::try_from(bus.as_str())
                        && let Ok(owner) = proxy.get_name_owner(name).await
                    {
                        owners.insert(owner.to_string(), bus);
                    }
                }
                None => {
                    players.remove(&bus);
                }
            }
        }
    };
    refresh(&mut players, &mut owners, None).await;
    tell(players.values().cloned().collect());
    let mut signals = MessageStream::for_match_rule(MatchRule::builder().msg_type(Type::Signal).build()?, &conn, None).await?;
    loop {
        tokio::select! {
            Some(Ok(message)) = signals.next() => {
                let header = message.header();
                let member = header.member().map(|m| m.to_string()).unwrap_or_default();
                let path = header.path().map(|p| p.to_string()).unwrap_or_default();
                let sender = header.sender().map(|s| s.to_string()).unwrap_or_default();
                if member == "NameOwnerChanged" {
                    if let Ok((name, _, _)) = message.body().deserialize::<(String, String, String)>()
                        && name.starts_with(PREFIX)
                    {
                        refresh(&mut players, &mut owners, None).await;
                        tell(players.values().cloned().collect());
                    }
                } else if path == PATH && (member == "PropertiesChanged" || member == "Seeked")
                    && let Some(bus) = owners.get(&sender).cloned()
                {
                    refresh(&mut players, &mut owners, Some(&bus)).await;
                    tell(players.values().cloned().collect());
                }
            }
            Some(ask) = asks.recv() => {
                let call = async |bus: &str, method: &str| {
                    let _ = conn.call_method(Some(bus), PATH, Some(PLAYER), method, &()).await;
                };
                let set = async |bus: &str, name: &str, value: Value<'_>| {
                    let _ = dbus::set(&conn, bus, PATH, PLAYER, name, value).await;
                };
                match ask {
                    Ask::Toggle(bus) => call(&bus, "PlayPause").await,
                    Ask::Next(bus) => call(&bus, "Next").await,
                    Ask::Previous(bus) => call(&bus, "Previous").await,
                    Ask::Raise(bus) => {
                        let _ = conn.call_method(Some(bus.as_str()), PATH, Some("org.mpris.MediaPlayer2"), "Raise", &()).await;
                    }
                    Ask::Shuffle(bus, on) => set(&bus, "Shuffle", Value::from(on)).await,
                    Ask::Loop(bus, state) => set(&bus, "LoopStatus", Value::from(state.as_str())).await,
                    Ask::SetPosition(bus, seconds) => {
                        if let Some(player) = players.get(&bus)
                            && let Ok(track) = zbus::ObjectPath::try_from(player.track.as_str())
                        {
                            let _ = conn
                                .call_method(Some(bus.as_str()), PATH, Some(PLAYER), "SetPosition", &(track, (seconds * 1e6) as i64))
                                .await;
                        }
                    }
                }
            }
            else => break,
        }
    }
    Ok(())
}

/// Which player is shown: the one picked, else the one playing, else the last that played.
#[derive(Default)]
pub struct Players {
    pub all: Vec<Player>,
    pub picked: Option<String>,
    pub last: Option<String>,
}

impl Players {
    pub fn set(&mut self, all: Vec<Player>) {
        let all: Vec<Player> = all.into_iter().filter(|p| p.can_control).collect();
        // A player that starts to play takes over from the picked one.
        for player in &all {
            let was = self.all.iter().find(|p| p.bus == player.bus).is_some_and(|p| p.playing);
            if player.playing && !was && self.picked.as_deref() != Some(player.bus.as_str()) {
                self.picked = None;
            }
        }
        self.all = all;
        if let Some(active) = self.active().filter(|p| p.playing).map(|p| p.bus.clone()) {
            self.last = Some(active);
        }
    }

    pub fn active(&self) -> Option<&Player> {
        let find = |bus: &Option<String>| bus.as_ref().and_then(|b| self.all.iter().find(|p| &p.bus == b));
        find(&self.picked)
            .or_else(|| self.all.iter().find(|p| p.playing))
            .or_else(|| find(&self.last))
            .or_else(|| self.all.first())
    }
}
