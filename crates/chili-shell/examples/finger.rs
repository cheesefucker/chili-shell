//! A touchscreen for tests, made with uinput on the output the compositor maps it to:
//! `finger tap X Y`, `finger hold X Y MS`, `finger swipe X1 Y1 X2 Y2 MS`,
//! `finger drag X1 Y1 X2 Y2 MS REST` (stays at the end for REST ms before it lifts), `finger wait MS`,
//! `finger carry X1 Y1 X2 Y2 MS REST` (rests for 600 ms before it goes, to take a block),
//! `finger rest X1 Y1 X2 Y2 MS` (two fingers that lie still). There is a pen as well:
//! `finger pen-over X Y`, `finger pen-tap X Y`, `finger pen-draw X1 Y1 X2 Y2 MS` (presses harder on its way),
//! `finger pen-menu X1 Y1 X2 Y2 MS` (holds its first button from one point to the other), `finger pen-away`,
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

/// Two fingers at once, in slots of their own.
fn both(device: &mut VirtualDevice, at: Option<[(i32, i32); 2]>) {
    let mut events = Vec::new();
    for slot in 0..2 {
        events.push(abs(AbsoluteAxisCode::ABS_MT_SLOT, slot));
        match at {
            Some(at) => events.extend([
                abs(AbsoluteAxisCode::ABS_MT_TRACKING_ID, 10 + slot),
                abs(AbsoluteAxisCode::ABS_MT_POSITION_X, at[slot as usize].0),
                abs(AbsoluteAxisCode::ABS_MT_POSITION_Y, at[slot as usize].1),
            ]),
            None => events.push(abs(AbsoluteAxisCode::ABS_MT_TRACKING_ID, -1)),
        }
    }
    events.push(InputEvent::new(EventType::KEY.0, KeyCode::BTN_TOUCH.0, at.is_some() as i32));
    device.emit(&events).expect("the touch goes");
}

fn key(code: KeyCode, down: bool) -> InputEvent {
    InputEvent::new(EventType::KEY.0, code.0, down as i32)
}

fn pen(w: i32, h: i32) -> std::io::Result<VirtualDevice> {
    let mut keys = AttributeSet::<KeyCode>::new();
    for code in [KeyCode::BTN_TOOL_PEN, KeyCode::BTN_TOOL_RUBBER, KeyCode::BTN_TOUCH, KeyCode::BTN_STYLUS, KeyCode::BTN_STYLUS2] {
        keys.insert(code);
    }
    let mut props = AttributeSet::<PropType>::new();
    props.insert(PropType::DIRECT);
    let axis = |code, max, fine| UinputAbsSetup::new(code, AbsInfo::new(0, 0, max, 0, 0, fine));
    VirtualDevice::builder()?
        .name("chili test pen")
        .with_keys(&keys)?
        .with_properties(&props)?
        .with_absolute_axis(&axis(AbsoluteAxisCode::ABS_X, w - 1, 10))?
        .with_absolute_axis(&axis(AbsoluteAxisCode::ABS_Y, h - 1, 10))?
        .with_absolute_axis(&axis(AbsoluteAxisCode::ABS_PRESSURE, 2047, 0))?
        .build()
}

/// The pen is near at a point, and presses that hard.
fn point(device: &mut VirtualDevice, (x, y): (i32, i32), pressure: i32) {
    let events = [
        abs(AbsoluteAxisCode::ABS_X, x),
        abs(AbsoluteAxisCode::ABS_Y, y),
        abs(AbsoluteAxisCode::ABS_PRESSURE, pressure),
        key(KeyCode::BTN_TOOL_PEN, true),
        key(KeyCode::BTN_TOUCH, pressure > 0),
    ];
    device.emit(&events).expect("the pen goes");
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
    let args: Vec<String> = env::args().skip(1).collect();
    let mut pen = if args.iter().any(|a| a.starts_with("pen-")) { Some(pen(w, h)?) } else { None };
    // The compositor finds the devices first.
    thread::sleep(Duration::from_millis(1200));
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
            "rest" => {
                both(&mut device, Some([(num(i + 1), num(i + 2)), (num(i + 3), num(i + 4))]));
                thread::sleep(Duration::from_millis(num(i + 5) as u64));
                both(&mut device, None);
                i += 6;
            }
            "pen-over" | "pen-tap" => {
                let pen = pen.as_mut().expect("made above");
                let at = (num(i + 1), num(i + 2));
                point(pen, at, 0);
                if args[i] == "pen-tap" {
                    thread::sleep(Duration::from_millis(80));
                    point(pen, at, 900);
                    thread::sleep(Duration::from_millis(60));
                    point(pen, at, 0);
                }
                i += 3;
            }
            "pen-draw" | "pen-menu" => {
                let pen = pen.as_mut().expect("made above");
                let draws = args[i] == "pen-draw";
                let (x1, y1, x2, y2, ms) = (num(i + 1), num(i + 2), num(i + 3), num(i + 4), num(i + 5).max(16));
                let steps = (ms / 16).max(2);
                point(pen, (x1, y1), 0);
                thread::sleep(Duration::from_millis(80));
                if !draws {
                    pen.emit(&[key(KeyCode::BTN_STYLUS, true)])?;
                    thread::sleep(Duration::from_millis(250));
                }
                for s in 0..=steps {
                    let t = s as f32 / steps as f32;
                    let at = (x1 + ((x2 - x1) as f32 * t) as i32, y1 + ((y2 - y1) as f32 * t) as i32);
                    point(pen, at, if draws { 200 + (1800.0 * t) as i32 } else { 0 });
                    thread::sleep(Duration::from_millis(16));
                }
                if draws {
                    point(pen, (x2, y2), 0);
                } else {
                    thread::sleep(Duration::from_millis(300));
                    pen.emit(&[key(KeyCode::BTN_STYLUS, false)])?;
                }
                i += 6;
            }
            "pen-away" => {
                pen.as_mut().expect("made above").emit(&[key(KeyCode::BTN_TOOL_PEN, false)])?;
                i += 1;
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
