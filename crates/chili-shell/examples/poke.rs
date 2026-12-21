//! Moves a virtual pointer, to try the shell without hands: `poke move X Y`, `poke click`,
//! `poke press`, `poke release`, `poke drag X Y X2 Y2`, `poke scroll DY`, `poke wait MS`, in any
//! sequence.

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

struct State;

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
    let mut time = 1u32;
    let mut at = (0u32, 0u32);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    let num = |s: &str| s.parse::<f64>().expect("a number");
    let flush = |queue: &mut wayland_client::EventQueue<State>| {
        queue.roundtrip(&mut State).expect("roundtrip");
    };
    let mut go = |pointer: &ZwlrVirtualPointerV1, x: u32, y: u32, time: &mut u32| {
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
            "press" | "release" | "click" => {
                let button = 0x110;
                if args[i] != "release" {
                    time += 16;
                    pointer.button(time, button, wl_pointer::ButtonState::Pressed);
                    pointer.frame();
                }
                if args[i] == "click" {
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
