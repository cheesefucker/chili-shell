//! A small picture that floats beside the caret of the field in focus. The compositor knows where
//! the caret is and puts the popup of an input method under it, or over it if there is no room
//! under it. So the popup is nearly as tall as the screen, and clear: there is never room under the
//! caret, except on the first lines, and there the picture must stand under it anyway. Hyprland gives
//! the popup every touch in its box, whatever its input region, and before the keyboard. So a popup
//! under the caret becomes as low as the picture at once, or it would lie over the keys.

use std::{fs::File, io::Write, os::fd::AsFd, sync::Mutex};

use anyhow::Result;
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::GlobalList,
    protocol::{
        wl_buffer::{self, WlBuffer},
        wl_compositor::WlCompositor,
        wl_region::WlRegion,
        wl_shm::{Format, WlShm},
        wl_shm_pool::WlShmPool,
        wl_subcompositor::WlSubcompositor,
        wl_subsurface::WlSubsurface,
        wl_surface::WlSurface,
    },
};
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_v2::ZwpInputMethodV2,
    zwp_input_popup_surface_v2::{self, ZwpInputPopupSurfaceV2},
};

use crate::typing::Focus;

/// Between the picture and the line.
const GAP: i32 = 4;
/// The first lines of a screen, with what may be over them.
const FIRST: i32 = 90;
/// The popup keeps its size, as Hyprland squeezes a picture that grows with it.
const WIDE: i32 = 480;
const HIGH: i32 = 32;
/// The popup that has only the picture in it.
const LOW: i32 = HIGH + 2 * GAP;

pub struct Picture {
    /// Rows of blue, green, red and alpha, multiplied by it.
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// Its size on the screen.
    pub size: [i32; 2],
    /// The height of the screen, or nothing if the popup may not be taller than the picture.
    pub screen: Option<i32>,
}

pub struct Bubble {
    shm: WlShm,
    popup: WlSurface,
    popup_view: WpViewport,
    picture: WlSurface,
    picture_view: WpViewport,
    place: WlSubsurface,
    handle: QueueHandle<Focus>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    shown: bool,
    /// The popup reaches over the screen, to stand over the caret.
    tall: bool,
    size: [i32; 2],
    /// The caret, from the corner of the popup: its left, top and bottom.
    caret: Option<[i32; 3]>,
    at: Option<[i32; 2]>,
}

impl Bubble {
    pub fn new(globals: &GlobalList, handle: &QueueHandle<Focus>, method: &ZwpInputMethodV2) -> Result<Self> {
        let compositor: WlCompositor = globals.bind(handle, 4..=5, ())?;
        let parts: WlSubcompositor = globals.bind(handle, 1..=1, ())?;
        let views: WpViewporter = globals.bind(handle, 1..=1, ())?;
        let shm = globals.bind(handle, 1..=1, ())?;
        let popup = compositor.create_surface(handle, ());
        let picture = compositor.create_surface(handle, ());
        // A finger goes through to the program.
        let nothing = compositor.create_region(handle, ());
        popup.set_input_region(Some(&nothing));
        picture.set_input_region(Some(&nothing));
        nothing.destroy();
        let place = parts.get_subsurface(&picture, &popup, handle, ());
        method.get_input_popup_surface(&popup, handle, ());
        Ok(Self {
            popup_view: views.get_viewport(&popup, handle, ()),
            picture_view: views.get_viewport(&picture, handle, ()),
            shm,
            popup,
            picture,
            place,
            handle: handle.clone(),
            state: Mutex::default(),
        })
    }

    /// Shows a picture in the place of the last one, or none.
    pub fn show(&self, picture: Option<&Picture>) -> Result<()> {
        let mut state = self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(new) = picture else {
            if state.shown {
                self.popup.attach(None, 0, 0);
                self.popup.commit();
                state.shown = false;
            }
            return Ok(());
        };
        let buffer = self.buffer(&new.pixels, new.width, new.height)?;
        self.picture.attach(Some(&buffer), 0, 0);
        self.picture.damage_buffer(0, 0, i32::MAX, i32::MAX);
        self.picture_view.set_destination(new.size[0], new.size[1]);
        self.picture.commit();
        if !state.shown {
            self.popup.attach(Some(&self.buffer(&[0; 4], 1, 1)?), 0, 0);
            self.popup.damage_buffer(0, 0, i32::MAX, i32::MAX);
        }
        // Once it is low it stays so until it is gone, and does not cover the keys at every letter.
        let high = new.screen.filter(|_| !state.shown || state.tall).map_or(LOW, |screen| (screen - HIGH - GAP - FIRST).max(LOW));
        self.popup_view.set_destination(WIDE, high);
        state.tall = high > LOW;
        state.shown = true;
        state.size = new.size;
        self.put(&mut state);
        self.popup.commit();
        Ok(())
    }

    fn put(&self, state: &mut State) -> bool {
        let Some([left, top, bottom]) = state.caret else { return false };
        // At the right edge of the screen the popup begins before the caret.
        let at = [left.min(WIDE - state.size[0]).max(0), if top > 0 { top - GAP - state.size[1] } else { bottom + GAP }];
        if state.at == Some(at) {
            return false;
        }
        state.at = Some(at);
        self.place.set_position(at[0], at[1]);
        true
    }

    fn buffer(&self, pixels: &[u8], width: u32, height: u32) -> Result<WlBuffer> {
        let mut file = File::from(rustix::fs::memfd_create("chili-bubble", rustix::fs::MemfdFlags::CLOEXEC)?);
        file.write_all(pixels)?;
        let pool = self.shm.create_pool(file.as_fd(), pixels.len() as i32, &self.handle, ());
        let buffer = pool.create_buffer(0, width as i32, height as i32, width as i32 * 4, Format::Argb8888, &self.handle, ());
        pool.destroy();
        Ok(buffer)
    }
}

impl Dispatch<ZwpInputPopupSurfaceV2, ()> for Focus {
    fn event(
        focus: &mut Self,
        _: &ZwpInputPopupSurfaceV2,
        event: zwp_input_popup_surface_v2::Event,
        _: &(),
        connection: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwp_input_popup_surface_v2::Event::TextInputRectangle { x, y, height, .. } = event
            && let Some(bubble) = focus.bubble()
        {
            let mut state = bubble.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            state.caret = Some([x, y, y + height]);
            let lies_under = state.shown && state.tall && y <= 0;
            if lies_under {
                bubble.popup_view.set_destination(WIDE, LOW);
                state.tall = false;
            }
            if state.shown && (bubble.put(&mut state) || lies_under) {
                bubble.popup.commit();
                let _ = connection.flush();
            }
        }
    }
}

impl Dispatch<WlBuffer, ()> for Focus {
    fn event(_: &mut Self, buffer: &WlBuffer, event: wl_buffer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_buffer::Event::Release = event {
            buffer.destroy();
        }
    }
}

delegate_noop!(Focus: WlCompositor);
delegate_noop!(Focus: WlSubcompositor);
delegate_noop!(Focus: WlSubsurface);
delegate_noop!(Focus: WlRegion);
delegate_noop!(Focus: WlShmPool);
delegate_noop!(Focus: WpViewporter);
delegate_noop!(Focus: WpViewport);
delegate_noop!(Focus: ignore WlShm);
delegate_noop!(Focus: ignore WlSurface);
