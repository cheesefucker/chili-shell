use std::{path::Path, sync::Arc, thread};

use chili_ipc::Mode;
use evdev::{Device, EventSummary, SwitchCode};

use crate::{hub::Hub, sensors};

/// Follows every `SW_TABLET_MODE` switch. Reading input devices needs the `input` group.
pub fn spawn(hub: &Arc<Hub>) {
    let mut found = false;
    for (path, device) in evdev::enumerate() {
        let has_switch = device
            .supported_switches()
            .is_some_and(|switches| switches.contains(SwitchCode::SW_TABLET_MODE));
        if has_switch {
            found = true;
            let name = device.name().unwrap_or("unnamed").to_owned();
            log::info!("tablet switch: {name} ({})", path.display());
            let hub = hub.clone();
            thread::spawn(move || {
                if let Err(error) = follow(device, &hub) {
                    log::error!("tablet switch {name}: {error}");
                }
            });
        }
    }
    if !found && !sensors::follow_hinge(Path::new("/sys/bus/iio/devices"), hub) {
        log::warn!(
            "no readable tablet switch; use `chili mode`, or join the `input` group if the device has one"
        );
    }
}

fn follow(mut device: Device, hub: &Hub) -> std::io::Result<()> {
    let switches = device.get_switch_state()?;
    hub.set_switch(position(switches.contains(SwitchCode::SW_TABLET_MODE)));
    loop {
        for event in device.fetch_events()? {
            if let EventSummary::Switch(_, SwitchCode::SW_TABLET_MODE, on) = event.destructure() {
                hub.set_switch(position(on != 0));
            }
        }
    }
}

fn position(on: bool) -> Mode {
    if on { Mode::Tablet } else { Mode::Laptop }
}
