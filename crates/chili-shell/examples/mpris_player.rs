//! A pretend player on MPRIS, to try the player of the shell: `mpris_player SECONDS [COVER]`.

use std::{collections::HashMap, sync::{Arc, Mutex}, time::{Duration, Instant}};

use zbus::{Connection, object_server::SignalEmitter, zvariant::{OwnedValue, Value}};

struct Root;

#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    #[zbus(property)]
    fn identity(&self) -> &str {
        "Chili test player"
    }
    #[zbus(property)]
    fn can_raise(&self) -> bool {
        false
    }
}

struct Player {
    playing: Arc<Mutex<bool>>,
    started: Instant,
    cover: String,
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Player {
    #[zbus(property)]
    fn playback_status(&self) -> String {
        if *self.playing.lock().unwrap() { "Playing".into() } else { "Paused".into() }
    }
    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        let mut map = HashMap::new();
        let put = |map: &mut HashMap<String, OwnedValue>, k: &str, v: Value<'_>| {
            map.insert(k.to_owned(), v.try_to_owned().unwrap());
        };
        put(&mut map, "mpris:trackid", Value::from(zbus::zvariant::ObjectPath::try_from("/track/1").unwrap()));
        put(&mut map, "xesam:title", Value::from("Night drive"));
        put(&mut map, "xesam:artist", Value::from(vec!["Chili Band"]));
        put(&mut map, "xesam:album", Value::from("Test tapes"));
        put(&mut map, "mpris:length", Value::from(215_000_000i64));
        if !self.cover.is_empty() {
            put(&mut map, "mpris:artUrl", Value::from(format!("file://{}", self.cover)));
        }
        map
    }
    #[zbus(property)]
    fn position(&self) -> i64 {
        (self.started.elapsed().as_secs_f64() * 1e6) as i64 + 42_000_000
    }
    #[zbus(property)]
    fn can_control(&self) -> bool { true }
    #[zbus(property)]
    fn can_play(&self) -> bool { true }
    #[zbus(property)]
    fn can_pause(&self) -> bool { true }
    #[zbus(property)]
    fn can_go_next(&self) -> bool { true }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool { true }
    #[zbus(property)]
    fn can_seek(&self) -> bool { true }
    #[zbus(property)]
    fn shuffle(&self) -> bool { false }
    #[zbus(property)]
    fn loop_status(&self) -> &str { "Playlist" }

    async fn play_pause(&self, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) {
        {
            let mut playing = self.playing.lock().unwrap();
            *playing = !*playing;
        }
        println!("play_pause");
        let _ = self.playback_status_changed(&emitter).await;
    }
    fn next(&self) { println!("next"); }
    fn previous(&self) { println!("previous"); }
    fn set_position(&self, _track: zbus::zvariant::ObjectPath<'_>, at: i64) { println!("set_position {}", at / 1_000_000); }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> zbus::Result<()> {
    let seconds: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(10);
    let cover = std::env::args().nth(2).unwrap_or_default();
    let conn = Connection::session().await?;
    conn.object_server().at("/org/mpris/MediaPlayer2", Root).await?;
    conn.object_server()
        .at("/org/mpris/MediaPlayer2", Player { playing: Arc::new(Mutex::new(true)), started: Instant::now(), cover })
        .await?;
    conn.request_name("org.mpris.MediaPlayer2.chilitest").await?;
    println!("playing");
    tokio::time::sleep(Duration::from_secs(seconds)).await;
    Ok(())
}
