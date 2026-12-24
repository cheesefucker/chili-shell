//! Moves a virtual pointer and types on a virtual keyboard, to try the shell without hands:
//! `poke move X Y`, `poke click`, `poke press`, `poke release`, `poke drag X Y X2 Y2`,
//! `poke rclick`, `poke scroll DY`, `poke key NAME` (esc, enter, backspace, tab, up, down, left, right, and with `ctrl+` or `shift+` before it; the layout is `POKE_LAYOUT`),
//! `poke type TEXT` (small letters, digits, space), `poke fingers DX DY MS` (two fingers over a touchpad go so far to the right and down),
//! `poke wait MS`, in any sequence.

use std::{thread, time::Duration};

use wayland_client::{
    Connection, Dispatch, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_pointer, wl_registry, wl_seat},
};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
};

use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

struct State;

impl Dispatch<ZwpVirtualKeyboardManagerV1, ()> for State {
    fn event(_: &mut Self, _: &ZwpVirtualKeyboardManagerV1, _: <ZwpVirtualKeyboardManagerV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<ZwpVirtualKeyboardV1, ()> for State {
    fn event(_: &mut Self, _: &ZwpVirtualKeyboardV1, _: <ZwpVirtualKeyboardV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

/// The evdev code of a key by its name or its letter.
fn code(name: &str) -> u32 {
    const ROWS: [(&str, u32); 4] = [("1234567890", 2), ("qwertyuiop", 16), ("asdfghjkl", 30), ("zxcvbnm", 44)];
    match name {
        "esc" => 1,
        "backspace" => 14,
        "tab" => 15,
        "enter" => 28,
        "space" | " " => 57,
        "up" => 103,
        "left" => 105,
        "right" => 106,
        "down" => 108,
        "-" => 12,
        "." => 52,
        _ => {
            let c = name.chars().next().expect("a key");
            ROWS.iter()
                .find_map(|(row, first)| row.find(c).map(|i| first + i as u32))
                .unwrap_or_else(|| panic!("no key {name}"))
        }
    }
}

/// A keyboard with the US layout.
fn keyboard(manager: &ZwpVirtualKeyboardManagerV1, seat: &wl_seat::WlSeat, qh: &QueueHandle<State>) -> ZwpVirtualKeyboardV1 {
    use std::io::Write;
    use std::os::fd::AsFd;
    let context = xkbcommon::xkb::Context::new(xkbcommon::xkb::CONTEXT_NO_FLAGS);
    let keymap = xkbcommon::xkb::Keymap::new_from_names(&context, "", "", &std::env::var("POKE_LAYOUT").unwrap_or_else(|_| "us".into()), "", None, xkbcommon::xkb::KEYMAP_COMPILE_NO_FLAGS)
        .expect("a keymap");
    let text = keymap.get_as_string(xkbcommon::xkb::KEYMAP_FORMAT_TEXT_V1);
    let mut file = tempfile();
    file.write_all(text.as_bytes()).expect("keymap written");
    file.write_all(&[0]).expect("keymap written");
    let keyboard = manager.create_virtual_keyboard(seat, qh, ());
    keyboard.keymap(1, file.as_fd(), text.len() as u32 + 1);
    keyboard
}

fn tempfile() -> std::fs::File {
    let name = std::ffi::CString::new("poke-keymap").expect("a name");
    let fd = unsafe { libc_memfd(name.as_ptr()) };
    assert!(fd >= 0, "memfd");
    unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(fd) }
}

unsafe extern "C" {
    #[link_name = "memfd_create"]
    fn memfd_create(name: *const std::ffi::c_char, flags: u32) -> i32;
}

unsafe fn libc_memfd(name: *const std::ffi::c_char) -> i32 {
    unsafe { memfd_create(name, 0) }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(_: &mut Self, _: &wl_seat::WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<ZwlrVirtualPointerManagerV1, ()> for State {
    fn event(_: &mut Self, _: &ZwlrVirtualPointerManagerV1, _: <ZwlrVirtualPointerManagerV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<ZwlrVirtualPointerV1, ()> for State {
    fn event(_: &mut Self, _: &ZwlrVirtualPointerV1, _: <ZwlrVirtualPointerV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

fn main() {
    let width: u32 = std::env::var("POKE_WIDTH").ok().and_then(|w| w.parse().ok()).unwrap_or(2560);
    let height: u32 = std::env::var("POKE_HEIGHT").ok().and_then(|h| h.parse().ok()).unwrap_or(1440);
    let conn = Connection::connect_to_env().expect("wayland");
    let (globals, mut queue) = registry_queue_init::<State>(&conn).expect("registry");
    let qh = queue.handle();
    let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=7, ()).expect("seat");
    let manager: ZwlrVirtualPointerManagerV1 = globals.bind(&qh, 1..=2, ()).expect("virtual pointer");
    let pointer = manager.create_virtual_pointer(Some(&seat), &qh, ());
    let keys: Option<ZwpVirtualKeyboardManagerV1> = globals.bind(&qh, 1..=1, ()).ok();
    let mut board: Option<ZwpVirtualKeyboardV1> = None;
    let mut time = 1u32;
    let mut at = (0u32, 0u32);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    let num = |s: &str| s.parse::<f64>().expect("a number");
    let flush = |queue: &mut wayland_client::EventQueue<State>| {
        queue.roundtrip(&mut State).expect("roundtrip");
    };
    let go = |pointer: &ZwlrVirtualPointerV1, x: u32, y: u32, time: &mut u32| {
        *time += 16;
        pointer.motion_absolute(*time, x, y, width, height);
        pointer.frame();
    };
    while i < args.len() {
        match args[i].as_str() {
            "move" => {
                at = (num(&args[i + 1]) as u32, num(&args[i + 2]) as u32);
                go(&pointer, at.0, at.1, &mut time);
                i += 3;
            }
            "press" | "release" | "click" | "rclick" => {
                let button = if args[i] == "rclick" { 0x111 } else { 0x110 };
                let click = args[i] == "click" || args[i] == "rclick";
                if args[i] != "release" {
                    time += 16;
                    pointer.button(time, button, wl_pointer::ButtonState::Pressed);
                    pointer.frame();
                }
                if click {
                    flush(&mut queue);
                    thread::sleep(Duration::from_millis(60));
                }
                if args[i] != "press" {
                    time += 16;
                    pointer.button(time, button, wl_pointer::ButtonState::Released);
                    pointer.frame();
                }
                i += 1;
            }
            "drag" => {
                let (x0, y0, x1, y1) = (num(&args[i + 1]), num(&args[i + 2]), num(&args[i + 3]), num(&args[i + 4]));
                go(&pointer, x0 as u32, y0 as u32, &mut time);
                time += 16;
                pointer.button(time, 0x110, wl_pointer::ButtonState::Pressed);
                pointer.frame();
                for step in 1..=20 {
                    let t = step as f64 / 20.0;
                    flush(&mut queue);
                    thread::sleep(Duration::from_millis(16));
                    go(&pointer, (x0 + (x1 - x0) * t) as u32, (y0 + (y1 - y0) * t) as u32, &mut time);
                }
                flush(&mut queue);
                thread::sleep(Duration::from_millis(30));
                time += 16;
                pointer.button(time, 0x110, wl_pointer::ButtonState::Released);
                pointer.frame();
                at = (x1 as u32, y1 as u32);
                i += 5;
            }
            "scroll" => {
                time += 16;
                pointer.axis_source(wl_pointer::AxisSource::Wheel);
                pointer.axis_discrete(time, wl_pointer::Axis::VerticalScroll, num(&args[i + 1]) * 15.0, num(&args[i + 1]) as i32);
                pointer.frame();
                i += 2;
            }
            "fingers" => {
                let steps = (num(&args[i + 3]) / 16.0).max(1.0) as u32;
                let axes = [
                    (wl_pointer::Axis::HorizontalScroll, num(&args[i + 1])),
                    (wl_pointer::Axis::VerticalScroll, num(&args[i + 2])),
                ];
                for step in 0..=steps {
                    time += 16;
                    for (axis, far) in axes.into_iter().filter(|a| a.1 != 0.0) {
                        // The content goes with the fingers, so the axis goes against them.
                        if step < steps {
                            pointer.axis(time, axis, -far / steps as f64);
                        } else {
                            pointer.axis_stop(time, axis);
                        }
                        // Hyprland forgets the source with every axis.
                        pointer.axis_source(wl_pointer::AxisSource::Finger);
                    }
                    pointer.frame();
                    flush(&mut queue);
                    thread::sleep(Duration::from_millis(16));
                }
                i += 4;
            }
            "key" | "type" => {
                let board = board.get_or_insert_with(|| {
                    let board = keyboard(keys.as_ref().expect("virtual keyboard"), &seat, &qh);
                    flush(&mut queue);
                    board
                });
                let names: Vec<String> = if args[i] == "key" {
                    vec![args[i + 1].clone()]
                } else {
                    args[i + 1].chars().map(String::from).collect()
                };
                for name in names {
                    let mut parts: Vec<&str> = name.split('+').collect();
                    let key = code(parts.pop().unwrap_or_default());
                    let held = parts.iter().fold(0, |held, part| held | if *part == "ctrl" { 4 } else { 1 });
                    board.modifiers(held, 0, 0, 0);
                    time += 16;
                    board.key(time, key, 1);
                    flush(&mut queue);
                    time += 16;
                    board.key(time, key, 0);
                    board.modifiers(0, 0, 0, 0);
                    flush(&mut queue);
                    thread::sleep(Duration::from_millis(20));
                }
                i += 2;
            }
            "wait" => {
                flush(&mut queue);
                thread::sleep(Duration::from_millis(num(&args[i + 1]) as u64));
                i += 2;
            }
            other => panic!("unknown step {other}"),
        }
        flush(&mut queue);
    }
    let _ = at;
    pointer.destroy();
    flush(&mut queue);
}
