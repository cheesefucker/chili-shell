//! Follows Caps Lock and Num Lock through the lights of the keyboards, because Hyprland
//! does not announce them.

use std::{
    collections::HashMap,
    ffi::OsStr,
    io,
    os::fd::AsRawFd,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Sender},
    },
    thread,
};

use anyhow::Result;
use evdev::{AttributeSetRef, Device, EventSummary, EventType, LedCode};
use inotify::{Inotify, WatchMask};

use crate::hub::Hub;

const DEVICES: &str = "/dev/input";

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Locks {
    pub caps: bool,
    pub num: bool,
}

/// The lights of one keyboard; `None` after it is gone.
type Report = (PathBuf, Option<Locks>);

pub fn spawn(hub: &Arc<Hub>) {
    let (sender, receiver) = mpsc::channel::<Report>();
    crate::keep::thread("lights", move || {
        if let Err(error) = follow_devices(&sender) {
            log::warn!("keyboard lights: {error:#}");
        }
    });
    let hub = hub.clone();
    crate::keep::thread("locks", move || {
        let mut keyboards = HashMap::new();
        for (path, locks) in receiver.iter() {
            match locks {
                Some(locks) => keyboards.insert(path, locks),
                None => keyboards.remove(&path),
            };
            hub.set_locks(combine(keyboards.values()));
        }
    });
}

/// Every keyboard has locks of its own. One that is on is worth showing.
fn combine<'a>(keyboards: impl Iterator<Item = &'a Locks>) -> Locks {
    keyboards.fold(Locks::default(), |all, one| Locks {
        caps: all.caps || one.caps,
        num: all.num || one.num,
    })
}

/// Follows the keyboards that are here and the ones that are connected later.
fn follow_devices(sender: &Sender<Report>) -> Result<()> {
    let mut inotify = Inotify::init()?;
    // A new device may be opened only after udev changes its permissions.
    inotify
        .watches()
        .add(DEVICES, WatchMask::CREATE | WatchMask::ATTRIB)?;
    let (finished, gone) = mpsc::channel::<PathBuf>();
    let mut followed: Vec<PathBuf> = Vec::new();
    let mut try_follow = |path: PathBuf| {
        for path in gone.try_iter() {
            followed.retain(|other| *other != path);
        }
        if followed.contains(&path) {
            return;
        }
        let Some(device) = open(&path) else {
            return;
        };
        followed.push(path.clone());
        let sender = sender.clone();
        let finished = finished.clone();
        thread::spawn(move || {
            if let Err(error) = follow(device, &path, &sender) {
                log::debug!("keyboard {}: {error}", path.display());
            }
            // Both receivers live as long as the daemon.
            let _ = finished.send(path.clone());
            let _ = sender.send((path, None));
        });
    };

    for (path, _) in evdev::enumerate() {
        try_follow(path);
    }
    let mut buffer = [0; 4096];
    loop {
        let names: Vec<_> = inotify
            .read_events_blocking(&mut buffer)?
            .filter_map(|event| event.name.map(OsStr::to_owned))
            .filter(|name| name.to_string_lossy().starts_with("event"))
            .collect();
        for name in names {
            try_follow(Path::new(DEVICES).join(name));
        }
    }
}

/// Opens a device if it has a light for Caps Lock and can keep the typed text to itself.
fn open(path: &Path) -> Option<Device> {
    let device = Device::open(path).ok()?;
    if !device.supported_leds()?.contains(LedCode::LED_CAPSL) {
        return None;
    }
    if let Err(error) = only_lights(&device) {
        log::warn!("{}: {error}; its locks are not shown", path.display());
        return None;
    }
    Some(device)
}

/// Asks the kernel for nothing but the lights. Keys never reach the daemon and do not
/// wake it up.
fn only_lights(device: &Device) -> io::Result<()> {
    #[repr(C)]
    struct InputMask {
        kind: u32,
        size: u32,
        codes: u64,
    }
    const EVIOCSMASK: libc::Ioctl = libc::_IOW::<InputMask>(b'E' as u32, 0x93);

    // The kernel takes whole words only.
    let kinds = (1 as libc::c_ulong) << EventType::LED.0;
    let mask = InputMask {
        // The mask of this type holds the types themselves.
        kind: EventType::SYNCHRONIZATION.0.into(),
        size: size_of_val(&kinds) as u32,
        codes: &raw const kinds as u64,
    };
    // SAFETY: the kernel only reads the mask and the word it points to during the call.
    match unsafe { libc::ioctl(device.as_raw_fd(), EVIOCSMASK, &mask) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

fn follow(mut device: Device, path: &Path, sender: &Sender<Report>) -> io::Result<()> {
    let mut locks = read(&device.get_led_state()?);
    loop {
        if sender.send((path.to_owned(), Some(locks))).is_err() {
            return Ok(());
        }
        for event in device.fetch_events()? {
            match event.destructure() {
                EventSummary::Led(_, LedCode::LED_CAPSL, on) => locks.caps = on != 0,
                EventSummary::Led(_, LedCode::LED_NUML, on) => locks.num = on != 0,
                _ => {}
            }
        }
    }
}

fn read(lights: &AttributeSetRef<LedCode>) -> Locks {
    Locks {
        caps: lights.contains(LedCode::LED_CAPSL),
        num: lights.contains(LedCode::LED_NUML),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_on_any_keyboard_counts() {
        let caps = Locks {
            caps: true,
            num: false,
        };
        let num = Locks {
            caps: false,
            num: true,
        };
        assert_eq!(combine([].iter()), Locks::default());
        assert_eq!(combine([caps, Locks::default()].iter()), caps);
        assert_eq!(
            combine([caps, num].iter()),
            Locks {
                caps: true,
                num: true
            }
        );
    }
}
