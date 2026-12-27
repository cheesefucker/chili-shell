//! The window in which the screen of another computer is seen. A picture is given to the compositor as
//! soon as it is read, and waits for nothing: neither for the sound nor for the pictures before it.

use std::{
    collections::{HashMap, hash_map::Entry},
    fs::File,
    io::{ErrorKind, Read, Write},
    os::fd::AsFd,
    process::Command,
};

use anyhow::{Context, Result, ensure};
use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer::{self, WlBuffer},
        wl_compositor::WlCompositor,
        wl_keyboard::{self, KeyState, WlKeyboard},
        wl_pointer::{self, ButtonState, WlPointer},
        wl_region::WlRegion,
        wl_registry::{self, WlRegistry},
        wl_seat::{self, Capability, WlSeat},
        wl_shm::{Format, WlShm},
        wl_shm_pool::WlShmPool,
        wl_subcompositor::WlSubcompositor,
        wl_subsurface::WlSubsurface,
        wl_surface::WlSurface,
    },
};
use wayland_protocols::{
    wp::{
        cursor_shape::v1::client::{
            wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
            wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
        },
        linux_dmabuf::zv1::client::{
            zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1,
            zwp_linux_dmabuf_feedback_v1::{self as feedback, ZwpLinuxDmabufFeedbackV1},
            zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1,
        },
        viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
    },
    xdg::shell::client::{
        xdg_surface::{self, XdgSurface},
        xdg_toplevel::{self, XdgToplevel},
        xdg_wm_base::{self, XdgWmBase},
    },
};

use crate::{
    av::{self, Frame, Shows},
    menu::{self, Key, Menu},
    wayland::{buffer, device, node, wait},
};

/// How the compositor calls the window. The shell looks for it by this name.
const NAME: &str = "chili-view";
/// No picture is so large.
const LONG: usize = 32 * 1024 * 1024;
const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Close,
    Fill,
    Menu,
    Take,
    Move(Key),
    /// A click, and with which button.
    Press(u32),
}

#[derive(Default)]
struct State {
    device: Option<u64>,
    /// The size of the window, as it is told and as it holds.
    told: [i32; 2],
    size: Option<[i32; 2]>,
    full: bool,
    acts: Vec<Act>,
    at: [f64; 2],
    keyboard: Option<WlKeyboard>,
    pointer: Option<WlPointer>,
    shapes: Option<WpCursorShapeManagerV1>,
    shape: Option<WpCursorShapeDeviceV1>,
    /// The pictures the compositor still reads.
    held: HashMap<usize, Frame>,
}

delegate_noop!(State: ignore WlShm);
delegate_noop!(State: WlShmPool);
delegate_noop!(State: ignore WlBuffer);
delegate_noop!(State: WlCompositor);
delegate_noop!(State: WlSubcompositor);
delegate_noop!(State: WlSubsurface);
delegate_noop!(State: WlRegion);
delegate_noop!(State: ignore WlSurface);
delegate_noop!(State: WpViewporter);
delegate_noop!(State: WpViewport);
delegate_noop!(State: WpCursorShapeManagerV1);
delegate_noop!(State: WpCursorShapeDeviceV1);
delegate_noop!(State: ignore ZwpLinuxDmabufV1);
delegate_noop!(State: ignore ZwpLinuxBufferParamsV1);

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZwpLinuxDmabufFeedbackV1, ()> for State {
    fn event(state: &mut Self, _: &ZwpLinuxDmabufFeedbackV1, event: feedback::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if let feedback::Event::MainDevice { device: bytes } = event {
            state.device = device(&bytes);
        }
    }
}

impl Dispatch<WlBuffer, usize> for State {
    fn event(state: &mut Self, _: &WlBuffer, event: wl_buffer::Event, number: &usize, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_buffer::Event::Release = event {
            state.held.remove(number);
        }
    }
}

impl Dispatch<XdgWmBase, ()> for State {
    fn event(_: &mut Self, base: &XdgWmBase, event: xdg_wm_base::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            base.pong(serial);
        }
    }
}

impl Dispatch<XdgSurface, ()> for State {
    fn event(state: &mut Self, surface: &XdgSurface, event: xdg_surface::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
            state.size = Some(if state.told.iter().all(|v| *v > 0) { state.told } else { [1280, 720] });
        }
    }
}

impl Dispatch<XdgToplevel, ()> for State {
    fn event(state: &mut Self, _: &XdgToplevel, event: xdg_toplevel::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            xdg_toplevel::Event::Configure { width, height, states } => {
                state.told = [width, height];
                let all = states.as_chunks::<4>().0.iter().map(|s| u32::from_ne_bytes(*s));
                state.full = all.into_iter().any(|s| s == xdg_toplevel::State::Fullscreen as u32);
            }
            xdg_toplevel::Event::Close => state.acts.push(Act::Close),
            _ => {}
        }
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(state: &mut Self, seat: &WlSeat, event: wl_seat::Event, (): &(), _: &Connection, handle: &QueueHandle<Self>) {
        let wl_seat::Event::Capabilities { capabilities: WEnum::Value(all) } = event else { return };
        if all.contains(Capability::Keyboard) && state.keyboard.is_none() {
            state.keyboard = Some(seat.get_keyboard(handle, ()));
        } else if !all.contains(Capability::Keyboard) {
            state.keyboard.take().iter().for_each(WlKeyboard::release);
        }
        if all.contains(Capability::Pointer) && state.pointer.is_none() {
            let pointer = seat.get_pointer(handle, ());
            state.shape = state.shapes.as_ref().map(|s| s.get_pointer(&pointer, handle, ()));
            state.pointer = Some(pointer);
        } else if !all.contains(Capability::Pointer) {
            state.shape.take().iter().for_each(WpCursorShapeDeviceV1::destroy);
            state.pointer.take().iter().for_each(WlPointer::release);
        }
    }
}

/// By the place of a key and not by its letter: the same in every language.
fn act(key: u32) -> Option<Act> {
    Some(match key {
        1 => Act::Close,
        16 => Act::Close,
        28 | 96 => Act::Take,
        33 => Act::Fill,
        50 => Act::Menu,
        103 => Act::Move(Key::Up),
        105 => Act::Move(Key::Left),
        106 => Act::Move(Key::Right),
        108 => Act::Move(Key::Down),
        _ => return None,
    })
}

impl Dispatch<WlKeyboard, ()> for State {
    fn event(state: &mut Self, _: &WlKeyboard, event: wl_keyboard::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_keyboard::Event::Key { key, state: WEnum::Value(KeyState::Pressed), .. } = event {
            state.acts.extend(act(key));
        }
    }
}

impl Dispatch<WlPointer, ()> for State {
    fn event(state: &mut Self, _: &WlPointer, event: wl_pointer::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_pointer::Event::Enter { serial, surface_x, surface_y, .. } => {
                state.at = [surface_x, surface_y];
                if let Some(shape) = &state.shape {
                    shape.set_shape(serial, Shape::Default);
                }
            }
            wl_pointer::Event::Motion { surface_x, surface_y, .. } => state.at = [surface_x, surface_y],
            wl_pointer::Event::Button { button, state: WEnum::Value(ButtonState::Pressed), .. } => state.acts.push(Act::Press(button)),
            _ => {}
        }
    }
}

/// As large as the window lets it be, and in the middle.
fn place([w, h]: [i32; 2], [pw, ph]: [i32; 2]) -> [i32; 4] {
    let part = (f64::from(w) / f64::from(pw)).min(f64::from(h) / f64::from(ph));
    let [wide, tall] = [pw, ph].map(|v| ((f64::from(v) * part).round() as i32).max(1));
    [(w - wide) / 2, (h - tall) / 2, wide, tall]
}

/// The whole pieces that have come, each after its length.
fn pieces(bytes: &mut Vec<u8>) -> Result<Vec<Vec<u8>>> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(head) = bytes.get(from..from + 4) {
        let long = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        ensure!(long <= LONG, "{long} bytes are too many");
        let Some(piece) = bytes.get(from + 4..from + 4 + long) else { break };
        out.push(piece.to_vec());
        from += 4 + long;
    }
    bytes.drain(..from);
    Ok(out)
}

fn shell(words: &[&str]) {
    // It is asked from a thread of its own, so that nobody waits for it.
    let words: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
    std::thread::spawn(move || {
        if let Err(error) = Command::new("chili").args(&words).status() {
            eprintln!("chili: {error}");
        }
    });
}

pub fn run(name: &str) -> Result<()> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<State>(&connection)?;
    let handle = queue.handle();
    let mut state = State { shapes: globals.bind(&handle, 1..=1, ()).ok(), ..State::default() };
    let compositor: WlCompositor = globals.bind(&handle, 4..=5, ())?;
    let parts: WlSubcompositor = globals.bind(&handle, 1..=1, ())?;
    let views: WpViewporter = globals.bind(&handle, 1..=1, ())?;
    let shm: WlShm = globals.bind(&handle, 1..=1, ())?;
    let base: XdgWmBase = globals.bind(&handle, 1..=3, ())?;
    let maker: ZwpLinuxDmabufV1 = globals.bind(&handle, 4..=4, ()).context("the compositor takes no pictures of the graphics card")?;
    let _seat: WlSeat = globals.bind(&handle, 1..=5, ())?;
    let asked = maker.get_default_feedback(&handle, ());
    queue.roundtrip(&mut state)?;
    asked.destroy();
    let card = av::card(&node(state.device.context("the compositor does not name its graphics card")?)?)?;
    let mut shows = Shows::new(&card)?;

    let plain = |pixels: &[u8], [w, h]: [i32; 2]| -> Result<WlBuffer> {
        let path = c"chili-view";
        // SAFETY: the name lives through the call, and the file is only held here.
        let mut file = unsafe {
            let fd = libc::memfd_create(path.as_ptr(), libc::MFD_CLOEXEC);
            ensure!(fd >= 0, "no memory");
            <File as std::os::fd::FromRawFd>::from_raw_fd(fd)
        };
        file.write_all(pixels)?;
        let pool = shm.create_pool(file.as_fd(), pixels.len() as i32, &handle, ());
        let buffer = pool.create_buffer(0, w, h, w * 4, Format::Argb8888, &handle, ());
        pool.destroy();
        Ok(buffer)
    };
    let black = plain(&[0, 0, 0, 255], [1, 1])?;

    // The window is black, and the picture and the menu lie on it.
    let window = compositor.create_surface(&handle, ());
    let window_view = views.get_viewport(&window, &handle, ());
    let nothing = compositor.create_region(&handle, ());
    let above = || {
        let surface = compositor.create_surface(&handle, ());
        surface.set_input_region(Some(&nothing));
        let part = parts.get_subsurface(&surface, &window, &handle, ());
        // Each picture is seen at once, and not only with the window.
        part.set_desync();
        let view = views.get_viewport(&surface, &handle, ());
        (surface, part, view)
    };
    let (picture, picture_part, picture_view) = above();
    let (sheet, sheet_part, _sheet_view) = above();
    let role = base.get_xdg_surface(&window, &handle, ());
    let top = role.get_toplevel(&handle, ());
    top.set_app_id(NAME.into());
    top.set_title(name.into());
    top.set_fullscreen(None);
    window.commit();

    let mut menu = Menu::new(name, &std::env::var("CHILI_STREAM").unwrap_or_default());
    let mut open = false;
    let mut size: Option<[i32; 2]> = None;
    let mut seen: Option<[i32; 2]> = None;
    let mut known: HashMap<usize, WlBuffer> = HashMap::new();
    let mut heard = Vec::new();
    let mut bytes = vec![0; 256 * 1024];
    let mut from = std::io::stdin().lock();
    // SAFETY: it is open, and only waits no more.
    unsafe { libc::fcntl(0, libc::F_SETFL, libc::fcntl(0, libc::F_GETFL) | libc::O_NONBLOCK) };
    loop {
        // Nothing is read before the window is there to show it.
        wait(&mut queue, &mut state, size.map(|_| 0), 1000)?;
        let mut again = false;
        for act in std::mem::take(&mut state.acts) {
            let mut take = false;
            match act {
                Act::Close if open => open = false,
                Act::Close => return Ok(()),
                Act::Fill if state.full => top.unset_fullscreen(),
                Act::Fill => top.set_fullscreen(None),
                Act::Menu | Act::Press(RIGHT) => {
                    open = !open;
                    menu.open();
                }
                Act::Move(key) if open => menu.key(key),
                Act::Take if open => take = true,
                Act::Press(LEFT) if open => {
                    let [w, h] = size.unwrap_or_default();
                    let corner = [(w - menu::SIZE[0]) / 2, (h - menu::SIZE[1]) / 2].map(f64::from);
                    take = menu.press([state.at[0] - corner[0], state.at[1] - corner[1]]);
                    open = take;
                }
                // The hands go there again.
                Act::Press(LEFT) => shell(&["control", "--to", name]),
                _ => {}
            }
            if take {
                open = false;
                if let Some(wanted) = menu.wanted() {
                    shell(&[&["view"], wanted.as_slice()].concat());
                }
            }
            again = true;
        }
        let new = state.size.take();
        if let Some([w, h]) = new {
            size = new;
            window_view.set_destination(w, h);
            window.attach(Some(&black), 0, 0);
            window.damage_buffer(0, 0, 1, 1);
        }
        let Some(size) = size else { continue };
        if let Some(seen) = seen.filter(|_| new.is_some()) {
            let [x, y, w, h] = place(size, seen);
            picture_part.set_position(x, y);
            picture_view.set_destination(w, h);
            picture.commit();
        }
        if again || new.is_some() {
            if open {
                sheet_part.set_position((size[0] - menu::SIZE[0]) / 2, (size[1] - menu::SIZE[1]) / 2);
                sheet.attach(Some(&plain(&menu.draw(), menu::SIZE)?), 0, 0);
                sheet.damage_buffer(0, 0, i32::MAX, i32::MAX);
            } else {
                sheet.attach(None, 0, 0);
            }
            sheet.commit();
            window.commit();
        }

        loop {
            match from.read(&mut bytes) {
                Ok(0) => return Ok(()),
                Ok(got) => heard.extend_from_slice(&bytes[..got]),
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) => return Err(error.into()),
            }
        }
        // All of them are read, as each is only what is new in it, but the last one is seen.
        let mut last = None;
        for piece in pieces(&mut heard)? {
            last = shows.show(&piece)?.or(last);
        }
        let Some(frame) = last else { continue };
        let now = frame.size();
        if seen != Some(now) {
            known.drain().for_each(|(_, buffer)| buffer.destroy());
            seen = Some(now);
            let [x, y, w, h] = place(size, now);
            picture_part.set_position(x, y);
            picture_view.set_destination(w, h);
            window.commit();
        }
        let number = frame.number();
        let whole = match known.entry(number) {
            Entry::Occupied(old) => {
                // It is given away only when it is drawn.
                frame.plan()?;
                old.into_mut()
            }
            Entry::Vacant(new) => new.insert(buffer(&maker, &handle, &frame)?),
        };
        picture.attach(Some(whole), 0, 0);
        picture.damage_buffer(0, 0, i32::MAX, i32::MAX);
        picture.commit();
        state.held.insert(number, frame);
        queue.flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_is_in_the_middle() {
        assert_eq!(place([1920, 1080], [1920, 1076]), [0, 2, 1920, 1076]);
        assert_eq!(place([1000, 1000], [500, 250]), [0, 250, 1000, 500]);
    }

    #[test]
    fn a_piece_waits_until_it_is_whole() {
        let mut bytes = vec![0, 0, 0, 2, 7, 8, 0, 0, 0, 1];
        assert_eq!(pieces(&mut bytes).unwrap(), [vec![7, 8]]);
        assert!(pieces(&mut bytes).unwrap().is_empty());
        bytes.push(9);
        assert_eq!(pieces(&mut bytes).unwrap(), [vec![9]]);
        assert!(pieces(&mut vec![255; 8]).is_err());
    }
}
