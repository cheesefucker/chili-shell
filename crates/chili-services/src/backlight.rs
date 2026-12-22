//! Brightness of the built-in display.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context, Result};
use inotify::{Inotify, WatchMask};
use zbus::proxy;

use crate::hub::Hub;

/// The picture disappears on some panels at zero.
const MIN_PERCENT: u8 = 1;

#[proxy(
    interface = "org.freedesktop.login1.Session",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1/session/auto"
)]
trait Session {
    fn set_brightness(&self, subsystem: &str, name: &str, brightness: u32) -> zbus::Result<()>;
}

#[derive(Debug, Clone)]
pub struct Backlight {
    dir: PathBuf,
    max: u32,
}

impl Backlight {
    /// Prefers the native interface of the GPU to the one of the firmware.
    pub fn find(devices: &Path) -> Option<Self> {
        let mut found: Vec<Self> = fs::read_dir(devices)
            .ok()?
            .filter_map(|entry| {
                let dir = entry.ok()?.path();
                let max = read(&dir.join("max_brightness")).filter(|max| *max > 0)?;
                Some(Self { dir, max })
            })
            .collect();
        found.sort_by_key(|backlight| {
            let kind = fs::read_to_string(backlight.dir.join("type")).unwrap_or_default();
            (kind.trim() != "raw", backlight.dir.clone())
        });
        found.into_iter().next()
    }

    pub fn percent(&self) -> Option<u8> {
        let value = read(&self.dir.join("brightness"))?.min(self.max);
        Some((f64::from(value) / f64::from(self.max) * 100.0).round() as u8)
    }

    fn raw(&self, percent: u8) -> u32 {
        let share = f64::from(percent.clamp(MIN_PERCENT, 100)) / 100.0;
        ((f64::from(self.max) * share).round() as u32).max(1)
    }

    /// The session owner may change the brightness through logind without extra rights.
    pub async fn set(&self, bus: &zbus::Connection, percent: u8) -> Result<()> {
        let name = self
            .dir
            .file_name()
            .and_then(|name| name.to_str())
            .context("the backlight has no name")?;
        SessionProxy::new(bus)
            .await?
            .set_brightness("backlight", name, self.raw(percent))
            .await?;
        Ok(())
    }

    /// Reports changes made by anyone, such as brightnessctl in a key binding.
    pub fn follow(&self, hub: Arc<Hub>) {
        hub.set_brightness(self.percent());
        let backlight = self.clone();
        crate::keep::thread("backlight", move || {
            if let Err(error) = backlight.watch(&hub) {
                log::warn!("brightness is not watched: {error:#}");
            }
        });
    }

    fn watch(&self, hub: &Hub) -> Result<()> {
        let mut inotify = Inotify::init()?;
        inotify
            .watches()
            .add(self.dir.join("brightness"), WatchMask::MODIFY)?;
        let mut buffer = [0; 1024];
        loop {
            inotify.read_events_blocking(&mut buffer)?;
            hub.set_brightness(self.percent());
        }
    }
}

fn read(path: &Path) -> Option<u32> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_backlight_is_preferred() {
        let root = std::env::temp_dir().join(format!("chili-backlight-{}", std::process::id()));
        for (name, kind, max) in [
            ("acpi_video0", "firmware", 15),
            ("intel_backlight", "raw", 852),
        ] {
            let dir = root.join(name);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("type"), kind).unwrap();
            fs::write(dir.join("max_brightness"), format!("{max}\n")).unwrap();
            fs::write(dir.join("brightness"), "426\n").unwrap();
        }
        let backlight = Backlight::find(&root).unwrap();
        assert_eq!(backlight.max, 852);
        assert_eq!(backlight.percent(), Some(50));
        assert_eq!(backlight.raw(0), 9);
        assert_eq!(backlight.raw(100), 852);
        fs::remove_dir_all(root).unwrap();
    }
}
