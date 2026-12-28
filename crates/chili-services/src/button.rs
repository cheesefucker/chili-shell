//! Whether the button of the mouse, a finger or the pen is down. The compositor does not tell it to
//! the one whose thing is dragged, but the devices do.

use std::{
    thread,
    time::{Duration, Instant},
};

use evdev::{Device, KeyCode};

const LOOKS: Duration = Duration::from_millis(30);
/// Nobody drags for longer.
const MOST: Duration = Duration::from_secs(600);
const HOLDS: [KeyCode; 2] = [KeyCode::BTN_LEFT, KeyCode::BTN_TOUCH];

/// Tells when nothing is held any more, or never if no device can be read.
pub fn when_up(tell: impl FnOnce() + Send + 'static) {
    thread::spawn(move || {
        let holds = |device: &Device| device.supported_keys().is_some_and(|keys| HOLDS.iter().any(|key| keys.contains(*key)));
        let devices: Vec<Device> = evdev::enumerate().map(|(_, device)| device).filter(holds).collect();
        if devices.is_empty() {
            return;
        }
        let since = Instant::now();
        let down = |device: &Device| device.get_key_state().is_ok_and(|keys| HOLDS.iter().any(|key| keys.contains(*key)));
        while devices.iter().any(down) && since.elapsed() < MOST {
            thread::sleep(LOOKS);
        }
        tell();
    });
}
