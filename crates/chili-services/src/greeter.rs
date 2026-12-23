//! What the login screen knows of the user. It runs as a user of its own before anybody has
//! logged in, and cannot look into a home directory. So the shell keeps copies of the look, the
//! colours and the picture in a directory which that user can read. `chili-greeter-setup` makes
//! the directory; without it nothing is copied.

use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::{
        Arc, OnceLock,
        mpsc::{RecvTimeoutError, Sender, channel},
    },
    time::{Duration, SystemTime},
};

use anyhow::{Context, Result};

use crate::{
    config::{Config, Idle, Keyboard, Lock, Tablet, Theme},
    hub::Hub,
    hyprland, wallpaper,
};

/// Changes come several at a time.
const SETTLE: Duration = Duration::from_millis(1500);
/// The states of the shell that the login screen draws with.
const STATES: [&str; 2] = ["look.json", "keyboard.json"];

static CHANGED: OnceLock<Sender<()>> = OnceLock::new();

/// The home of the login screen.
pub fn home() -> PathBuf {
    env::var_os("CHILI_GREETER_HOME").map_or_else(|| "/var/lib/chili-greeter".into(), PathBuf::from)
}

/// What the user gave to the login screen: the state directory of its shell.
fn given() -> PathBuf {
    home().join("chili-shell")
}

/// Something the login screen shows may be different now.
pub fn changed() {
    if let Some(sender) = CHANGED.get() {
        let _ = sender.send(());
    }
}

/// Keeps the copies up to date.
pub fn spawn(hub: &Arc<Hub>) {
    let (sender, changes) = channel();
    if CHANGED.set(sender).is_err() {
        return;
    }
    hub.listen(Box::new(|_| changed()));
    changed();
    let hub = hub.clone();
    std::thread::spawn(move || {
        let mut picture = None;
        while changes.recv().is_ok() {
            while !matches!(changes.recv_timeout(SETTLE), Err(RecvTimeoutError::Timeout)) {}
            if given().is_dir()
                && let Err(error) = give(&hub, &given(), &mut picture)
            {
                log::warn!("the login screen keeps its old look: {error:#}");
            }
        }
    });
}

fn give(hub: &Hub, to: &Path, picture: &mut Option<(PathBuf, SystemTime)>) -> Result<()> {
    let state = hub.state();
    let from = wallpaper::state_dir()?;
    put(to, "config.toml", toml::to_string(&fit(&hub.config()))?.as_bytes())?;
    for name in STATES {
        if let Ok(text) = fs::read(from.join(name)) {
            put(to, name, &text)?;
        }
    }
    if let Some(scheme) = &state.scheme {
        put(to, "scheme.json", &fs::read(scheme)?)?;
    }
    if let Some(path) = state.wallpaper.map(PathBuf::from) {
        let now = (path.clone(), fs::metadata(&path)?.modified()?);
        if picture.as_ref() != Some(&now) {
            put(to, "picture", &fs::read(&path)?)?;
            *picture = Some(now);
        }
    }
    let mut input: String = ["kb_layout", "kb_variant", "kb_options", "kb_model"]
        .iter()
        .filter_map(|name| Some(format!("{name}={}\n", hyprland::option(&format!("input:{name}")).ok()?)))
        .collect();
    for screen in hyprland::screens()? {
        input += &format!("monitor={screen}\n");
    }
    put(to, "input", input.as_bytes())
}

/// Writes a file if it is another one. A reader never sees a half of it.
fn put(dir: &Path, name: &str, data: &[u8]) -> Result<()> {
    let path = dir.join(name);
    if fs::read(&path).is_ok_and(|old| old == data) {
        return Ok(());
    }
    let draft = dir.join(format!(".{name}.new"));
    fs::write(&draft, data).with_context(|| format!("{}", draft.display()))?;
    // The directory lets only the login screen in.
    fs::set_permissions(&draft, fs::Permissions::from_mode(0o640))?;
    fs::rename(&draft, &path)?;
    Ok(())
}

/// Only how it looks and feels. Nothing that starts programs, or tells what the user does.
fn fit(config: &Config) -> Config {
    Config {
        theme: Theme {
            mode: config.theme.mode,
            style: config.theme.style,
            scheme: String::new(),
            programs: Vec::new(),
            hook: String::new(),
        },
        frame: config.frame.clone(),
        keyboard: Keyboard { auto: false, ..config.keyboard.clone() },
        tablet: Tablet { swipe: false, desks: false, ..config.tablet.clone() },
        rotation: config.rotation.clone(),
        lock: Lock { fingerprint: false, ..config.lock.clone() },
        // It is always locked.
        idle: Idle { lock: 0, ..config.idle.clone() },
        power: config.power.clone(),
        ..Config::default()
    }
}

/// The config of the login screen. What was given is not trusted: it is fitted once more.
pub fn config() -> Config {
    let path = given().join("config.toml");
    let given = Config::load(&path).unwrap_or_else(|error| {
        log::warn!("{error:#}; using the defaults");
        Config::default()
    });
    fit(&given)
}

/// The colours and the picture, if they were given.
pub fn look(hub: &Hub) {
    let there = |name: &str| Some(given().join(name)).filter(|path| path.is_file());
    hub.set_wallpaper(there("picture"));
    hub.set_scheme(there("scheme.json"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_login_screen_starts_no_programs() {
        let mut config = Config::default();
        config.theme.hook = "touch /tmp/never".into();
        config.theme.scheme = "/home/somebody/scheme.json".into();
        config.lock.fingerprint = true;
        config.idle.lock = 60;
        config.frame.rounding = 3;
        let fit = fit(&config);
        assert!(fit.theme.hook.is_empty() && fit.theme.scheme.is_empty() && fit.theme.programs.is_empty());
        assert!(!fit.lock.fingerprint && fit.idle.lock == 0 && fit.menu.is_empty());
        assert_eq!(fit.frame.rounding, 3);
        let text = toml::to_string(&fit).unwrap();
        assert_eq!(toml::from_str::<Config>(&text).unwrap(), fit);
    }

    #[test]
    fn a_file_is_put_whole_and_only_for_the_group() {
        let dir = env::temp_dir().join(format!("chili-greeter-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        put(&dir, "look.json", b"{}").unwrap();
        put(&dir, "look.json", b"{ }").unwrap();
        assert_eq!(fs::read(dir.join("look.json")).unwrap(), b"{ }");
        assert_eq!(fs::metadata(dir.join("look.json")).unwrap().permissions().mode() & 0o777, 0o640);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }
}
