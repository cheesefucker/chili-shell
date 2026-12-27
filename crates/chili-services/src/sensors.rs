//! Accelerometer (through iio-sensor-proxy) and lid hinge.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::Duration,
};

use anyhow::Result;
use chili_ipc::{Mode, State};
use futures_util::StreamExt;
use tokio::sync::watch::Receiver;
use zbus::{Connection, proxy};

use crate::{hub::Hub, hyprland};

const HINGE_INTERVAL: Duration = Duration::from_secs(1);
/// Degrees. The gap between the two keeps the mode stable around the threshold.
const TABLET_ANGLE: f64 = 220.0;
const LAPTOP_ANGLE: f64 = 190.0;

#[proxy(
    interface = "net.hadess.SensorProxy",
    default_service = "net.hadess.SensorProxy",
    default_path = "/net/hadess/SensorProxy"
)]
trait SensorProxy {
    fn claim_accelerometer(&self) -> zbus::Result<()>;
    fn release_accelerometer(&self) -> zbus::Result<()>;
    #[zbus(property)]
    fn accelerometer_orientation(&self) -> zbus::Result<String>;
}

/// Reads the accelerometer, but only while its readings matter.
pub async fn follow_accelerometer(
    bus: Connection,
    hub: Arc<Hub>,
    mut state: Receiver<State>,
) -> Result<()> {
    let sensor = SensorProxyProxy::new(&bus).await?;
    let mut changes = sensor.receive_accelerometer_orientation_changed().await;
    let mut claimed = false;
    let mut warned = false;
    loop {
        let wanted = {
            let state = state.borrow_and_update();
            state.mode == Mode::Tablet && !state.rotation_locked
        };
        if wanted && !claimed {
            // It may be installed later, so the next change of the state tries again.
            match claim(&sensor).await {
                Ok(orientation) => {
                    claimed = true;
                    report(&orientation, &hub);
                }
                Err(error) if !warned => {
                    warned = true;
                    log::warn!(
                        "the screen does not rotate by itself, is iio-sensor-proxy installed? {error}"
                    );
                }
                Err(_) => {}
            }
        } else if claimed && !wanted {
            sensor.release_accelerometer().await?;
            claimed = false;
        }

        tokio::select! {
            change = state.changed() => change?,
            Some(change) = changes.next() => {
                if claimed {
                    report(&change.get().await?, &hub);
                }
            }
        }
    }
}

async fn claim(sensor: &SensorProxyProxy<'_>) -> zbus::Result<String> {
    sensor.claim_accelerometer().await?;
    sensor.accelerometer_orientation().await
}

fn report(orientation: &str, hub: &Hub) {
    if let Some(transform) = transform(orientation) {
        hub.set_orientation(transform);
    }
}

fn transform(orientation: &str) -> Option<u8> {
    match orientation {
        "normal" => Some(0),
        "left-up" => Some(1),
        "bottom-up" => Some(2),
        "right-up" => Some(3),
        _ => None,
    }
}

/// Applies the rotation from the state to the display.
pub async fn apply_rotation(hub: Arc<Hub>, mut state: Receiver<State>) -> Result<()> {
    // Hyprland puts the display as its own config says.
    let mut applied = 0;
    loop {
        let wanted = state.borrow_and_update().transform;
        if wanted != applied {
            applied = wanted;
            let output = hub.config().rotation.output;
            if let Err(error) = hyprland::rotate(&output, wanted) {
                log::error!("{error:#}");
            }
        }
        state.changed().await?;
    }
}

/// Hyprland forgets the rotation when it reads its config again.
pub fn keep_rotation(hub: Arc<Hub>) {
    crate::keep::thread("rotation", move || {
        let result = hyprland::on_config_reload(|| {
            let transform = hub.state().transform;
            if transform != 0
                && let Err(error) = hyprland::rotate(&hub.config().rotation.output, transform)
            {
                log::error!("{error:#}");
            }
        });
        if let Err(error) = result {
            log::warn!("Hyprland events are not available: {error:#}");
        }
    });
}

/// Tells the mode by the angle between the lid and the base, for devices without a switch.
pub fn follow_hinge(devices: &Path, hub: &Arc<Hub>) -> bool {
    let Some(sensor) = find_hinge(devices) else {
        return false;
    };
    log::info!("hinge sensor: {}", sensor.display());
    let hub = hub.clone();
    thread::spawn(move || {
        let mut mode = Mode::Laptop;
        while let Some(angle) = hinge_angle(&sensor) {
            mode = hinge_mode(mode, angle);
            hub.set_switch(mode);
            thread::sleep(HINGE_INTERVAL);
        }
        log::error!("the hinge sensor stopped answering");
    });
    true
}

fn find_hinge(devices: &Path) -> Option<PathBuf> {
    fs::read_dir(devices)
        .ok()?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .find(|device| {
            fs::read_to_string(device.join("name")).is_ok_and(|name| name.trim() == "hinge")
                && hinge_angle(device).is_some()
        })
}

fn hinge_angle(device: &Path) -> Option<f64> {
    let read = |name: &str| -> Option<f64> {
        fs::read_to_string(device.join(name))
            .ok()?
            .trim()
            .parse()
            .ok()
    };
    let raw = read("in_angl0_raw")?;
    // The scale converts to radians. Drivers without one report degrees.
    Some(match read("in_angl_scale") {
        Some(scale) => (raw * scale).to_degrees(),
        None => raw,
    })
}

fn hinge_mode(current: Mode, angle: f64) -> Mode {
    if angle >= TABLET_ANGLE {
        Mode::Tablet
    } else if angle <= LAPTOP_ANGLE {
        Mode::Laptop
    } else {
        current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hinge_does_not_flicker_around_the_threshold() {
        assert_eq!(hinge_mode(Mode::Laptop, 110.0), Mode::Laptop);
        assert_eq!(hinge_mode(Mode::Laptop, 205.0), Mode::Laptop);
        assert_eq!(hinge_mode(Mode::Laptop, 340.0), Mode::Tablet);
        assert_eq!(hinge_mode(Mode::Tablet, 205.0), Mode::Tablet);
    }

    #[test]
    fn hinge_is_found_by_name() {
        let devices = std::env::temp_dir().join(format!("chili-hinge-{}", std::process::id()));
        for (device, name) in [("iio:device0", "accel_3d"), ("iio:device1", "hinge")] {
            let dir = devices.join(device);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("name"), format!("{name}\n")).unwrap();
        }
        assert_eq!(find_hinge(&devices), None);

        let hinge = devices.join("iio:device1");
        fs::write(hinge.join("in_angl0_raw"), "180\n").unwrap();
        fs::write(hinge.join("in_angl_scale"), "0.017453293\n").unwrap();
        assert_eq!(find_hinge(&devices), Some(hinge.clone()));
        assert!((hinge_angle(&hinge).unwrap() - 180.0).abs() < 0.01);
        fs::remove_dir_all(devices).unwrap();
    }
}
