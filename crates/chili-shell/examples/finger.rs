//! A touchscreen for tests, made with uinput on the output the compositor maps it to:
//! `finger tap X Y`, `finger hold X Y MS`, `finger swipe X1 Y1 X2 Y2 MS`,
//! `finger drag X1 Y1 X2 Y2 MS REST` (stays at the end for REST ms before it lifts), `finger wait MS`,
//! `finger carry X1 Y1 X2 Y2 MS REST` (rests for 600 ms before it goes, to take a block),
//! in the pixels of a 2560×1440 output unless `FINGER_SIZE=WxH` says otherwise.

use std::{env, thread, time::Duration};

use evdev::{
    AbsInfo, AbsoluteAxisCode, AttributeSet, EventType, InputEvent, KeyCode, PropType, UinputAbsSetup,
    uinput::VirtualDevice,
};

fn abs(code: AbsoluteAxisCode, value: i32) -> InputEvent {
    InputEvent::new(EventType::ABSOLUTE.0, code.0, value)
}

fn touch(device: &mut VirtualDevice, at: Option<(i32, i32)>) {
    let mut events = vec![abs(AbsoluteAxisCode::ABS_MT_SLOT, 0)];
    match at {
        Some((x, y)) => events.extend([
            abs(AbsoluteAxisCode::ABS_MT_TRACKING_ID, 1),
            abs(AbsoluteAxisCode::ABS_MT_POSITION_X, x),
            abs(AbsoluteAxisCode::ABS_MT_POSITION_Y, y),
            abs(AbsoluteAxisCode::ABS_X, x),
            abs(AbsoluteAxisCode::ABS_Y, y),
            InputEvent::new(EventType::KEY.0, KeyCode::BTN_TOUCH.0, 1),
        ]),
        None => events.extend([
            abs(AbsoluteAxisCode::ABS_MT_TRACKING_ID, -1),
            InputEvent::new(EventType::KEY.0, KeyCode::BTN_TOUCH.0, 0),
        ]),
    }
    device.emit(&events).expect("the touch goes");
}

fn main() -> std::io::Result<()> {
    let (w, h) = env::var("FINGER_SIZE")
        .ok()
        .and_then(|s| s.split_once('x').map(|(a, b)| (a.parse().unwrap_or(2560), b.parse().unwrap_or(1440))))
        .unwrap_or((2560, 1440));
    let mut keys = AttributeSet::<KeyCode>::new();
    keys.insert(KeyCode::BTN_TOUCH);
    let mut props = AttributeSet::<PropType>::new();
    props.insert(PropType::DIRECT);
    let axis = |code, max| UinputAbsSetup::new(code, AbsInfo::new(0, 0, max, 0, 0, 10));
    let mut device = VirtualDevice::builder()?
        .name("chili test finger")
        .with_keys(&keys)?
        .with_properties(&props)?
        .with_absolute_axis(&axis(AbsoluteAxisCode::ABS_X, w - 1))?
        .with_absolute_axis(&axis(AbsoluteAxisCode::ABS_Y, h - 1))?
        .with_absolute_axis(&axis(AbsoluteAxisCode::ABS_MT_SLOT, 9))?
        .with_absolute_axis(&axis(AbsoluteAxisCode::ABS_MT_TRACKING_ID, 65535))?
        .with_absolute_axis(&axis(AbsoluteAxisCode::ABS_MT_POSITION_X, w - 1))?
        .with_absolute_axis(&axis(AbsoluteAxisCode::ABS_MT_POSITION_Y, h - 1))?
        .build()?;
    // The compositor finds the device first.
    thread::sleep(Duration::from_millis(1200));
    let args: Vec<String> = env::args().skip(1).collect();
    let num = |i: usize| args.get(i).and_then(|a| a.parse::<i32>().ok()).unwrap_or(0);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "tap" => {
                touch(&mut device, Some((num(i + 1), num(i + 2))));
                thread::sleep(Duration::from_millis(60));
                touch(&mut device, None);
                i += 3;
            }
            "hold" => {
                touch(&mut device, Some((num(i + 1), num(i + 2))));
                thread::sleep(Duration::from_millis(num(i + 3) as u64));
                touch(&mut device, None);
                i += 4;
            }
            "swipe" | "drag" | "carry" => {
                let long = args[i] != "swipe";
                let rest = if long { num(i + 6) as u64 } else { 0 };
                let (x1, y1, x2, y2, ms) = (num(i + 1), num(i + 2), num(i + 3), num(i + 4), num(i + 5).max(16));
                let steps = (ms / 16).max(2);
                if args[i] == "carry" {
                    touch(&mut device, Some((x1, y1)));
                    thread::sleep(Duration::from_millis(600));
                }
                for s in 0..=steps {
                    let t = s as f32 / steps as f32;
                    let at = (x1 + ((x2 - x1) as f32 * t) as i32, y1 + ((y2 - y1) as f32 * t) as i32);
                    touch(&mut device, Some(at));
                    thread::sleep(Duration::from_millis(16));
                }
                thread::sleep(Duration::from_millis(rest));
                touch(&mut device, None);
                i += if long { 7 } else { 6 };
            }
            "wait" => {
                thread::sleep(Duration::from_millis(num(i + 1) as u64));
                i += 2;
            }
            other => {
                eprintln!("unknown step {other}");
                i += 1;
            }
        }
    }
    thread::sleep(Duration::from_millis(200));
    Ok(())
}
