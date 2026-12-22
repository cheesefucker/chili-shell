//! Pictures of windows, taken with Hyprland's toplevel export into shared memory.
//!
//! A view asks for windows by their address in `Shell::shots`; after the frame is drawn the app
//! starts a capture of each, and the picture lands in a texture of the renderer.

use std::collections::{HashMap, HashSet};

use chili_gfx::{Renderer, TextureId};
use smithay_client_toolkit::{
    reexports::client::{
        Connection, QueueHandle,
        protocol::{wl_buffer::WlBuffer, wl_shm},
    },
    shm::raw::RawPool,
};

use crate::{
    app::{App, Ignore},
    protocols::toplevel_export::{
        hyprland_toplevel_export_frame_v1::{self, Flags, HyprlandToplevelExportFrameV1},
        hyprland_toplevel_export_manager_v1::HyprlandToplevelExportManagerV1,
    },
};

/// A picture of a window.
#[derive(Clone, Copy)]
pub struct Shot {
    pub texture: TextureId,
    pub size: [u32; 2],
}

/// What views see: the pictures there are, and the windows they want new ones of.
#[derive(Default)]
pub struct Shots {
    pub pictures: HashMap<String, Shot>,
    pub wanted: HashSet<String>,
}

impl Shots {
    pub fn get(&self, address: &str) -> Option<Shot> {
        self.pictures.get(address).copied()
    }

    pub fn want(&mut self, address: &str) {
        self.wanted.insert(address.to_owned());
    }
}

/// The memory a picture is copied into.
struct Memory {
    pool: RawPool,
    buffer: WlBuffer,
    format: wl_shm::Format,
    size: [u32; 2],
    stride: u32,
}

struct Frame {
    proxy: HyprlandToplevelExportFrameV1,
    format: Option<(wl_shm::Format, [u32; 2], u32)>,
    flipped: bool,
}

#[derive(Default)]
pub struct Captures {
    manager: Option<HyprlandToplevelExportManagerV1>,
    frames: HashMap<String, Frame>,
    memory: HashMap<String, Memory>,
}

impl Captures {
    pub fn new(manager: Option<HyprlandToplevelExportManagerV1>) -> Self {
        if manager.is_none() {
            log::info!("no hyprland_toplevel_export_manager_v1: windows have no pictures");
        }
        Self {
            manager,
            ..Self::default()
        }
    }

    /// Starts the captures the views asked for.
    pub fn start(app: &mut App, qh: &QueueHandle<App>) {
        let wanted: Vec<String> = app.shell.shots.get_mut().wanted.drain().collect();
        let Some(manager) = &app.captures.manager else {
            return;
        };
        for address in wanted {
            if app.captures.frames.contains_key(&address) {
                continue;
            }
            // Hyprland knows a window by the low half of its address.
            let Ok(handle) = u64::from_str_radix(address.trim_start_matches("0x"), 16) else {
                continue;
            };
            let proxy = manager.capture_toplevel(0, handle as u32, qh, FrameOf(address.clone()));
            app.captures.frames.insert(address, Frame { proxy, format: None, flipped: false });
        }
    }

    /// Forgets every picture, when nobody looks at them.
    pub fn clear(app: &mut App) {
        for (_, shot) in app.shell.shots.get_mut().pictures.drain() {
            app.renderer.remove(shot.texture);
        }
        app.captures.memory.clear();
    }

    pub fn busy(&self) -> bool {
        !self.frames.is_empty()
    }

    fn copy(app: &mut App, address: &str, qh: &QueueHandle<App>) {
        let Some(frame) = app.captures.frames.get(address) else {
            return;
        };
        let Some((format, size, stride)) = frame.format else {
            return Self::drop_frame(app, address);
        };
        let fits = app
            .captures
            .memory
            .get(address)
            .is_some_and(|m| m.format == format && m.size == size && m.stride == stride);
        if !fits {
            let len = (stride * size[1]) as usize;
            let Ok(mut pool) = RawPool::new(len, &app.shm) else {
                return Self::drop_frame(app, address);
            };
            let buffer = pool.create_buffer(0, size[0] as i32, size[1] as i32, stride as i32, format, Ignore, qh);
            app.captures.memory.insert(address.to_owned(), Memory { pool, buffer, format, size, stride });
        }
        let memory = &app.captures.memory[address];
        frame.proxy.copy(&memory.buffer, 1);
    }

    fn ready(app: &mut App, address: &str) {
        let flipped = app.captures.frames.get(address).is_some_and(|f| f.flipped);
        Self::drop_frame(app, address);
        let Some(memory) = app.captures.memory.get_mut(address) else {
            return;
        };
        let [w, h] = memory.size;
        let opaque = matches!(memory.format, wl_shm::Format::Xrgb8888 | wl_shm::Format::Xbgr8888);
        let swap = matches!(memory.format, wl_shm::Format::Abgr8888 | wl_shm::Format::Xbgr8888);
        let stride = memory.stride as usize;
        let row = w as usize * 4;
        let source = memory.pool.mmap();
        let mut pixels = Vec::with_capacity(row * h as usize);
        for y in 0..h as usize {
            let from = if flipped { h as usize - 1 - y } else { y } * stride;
            pixels.extend_from_slice(&source[from..from + row]);
        }
        if opaque || swap {
            for px in pixels.chunks_exact_mut(4) {
                if swap {
                    px.swap(0, 2);
                }
                if opaque {
                    px[3] = 255;
                }
            }
        }
        let renderer: &mut Renderer = &mut app.renderer;
        let mut shots = app.shell.shots.borrow_mut();
        let old = shots.pictures.get(address).copied();
        let texture = match old {
            Some(shot) if shot.size == [w, h] => shot.texture,
            _ => {
                if let Some(shot) = old {
                    renderer.remove(shot.texture);
                }
                let Ok(texture) = renderer.texture(w, h, chili_gfx::renderer::FORMAT, false) else {
                    return;
                };
                texture
            }
        };
        if renderer.write(texture, [0, 0, w, h], &pixels).is_err() {
            renderer.remove(texture);
            shots.pictures.remove(address);
            return;
        }
        shots.pictures.insert(address.to_owned(), Shot { texture, size: [w, h] });
    }

    fn drop_frame(app: &mut App, address: &str) {
        if let Some(frame) = app.captures.frames.remove(address) {
            frame.proxy.destroy();
        }
    }
}

/// The frame of one window.
pub struct FrameOf(String);

impl smithay_client_toolkit::dispatch2::Dispatch2<HyprlandToplevelExportFrameV1, App> for FrameOf {
    fn event(
        &self,
        app: &mut App,
        _: &HyprlandToplevelExportFrameV1,
        event: hyprland_toplevel_export_frame_v1::Event,
        _: &Connection,
        qh: &QueueHandle<App>,
    ) {
        use hyprland_toplevel_export_frame_v1::Event;
        let address = &self.0;
        match event {
            Event::Buffer { format, width, height, stride } => {
                let known = match format.into_result() {
                    Ok(format @ (wl_shm::Format::Argb8888 | wl_shm::Format::Xrgb8888 | wl_shm::Format::Abgr8888 | wl_shm::Format::Xbgr8888)) => Some(format),
                    _ => None,
                };
                if let (Some(format), Some(frame)) = (known, app.captures.frames.get_mut(address))
                    && frame.format.is_none()
                {
                    frame.format = Some((format, [width, height], stride));
                }
            }
            Event::Flags { flags } => {
                if let Some(frame) = app.captures.frames.get_mut(address) {
                    frame.flipped = flags.into_result().is_ok_and(|f| f.contains(Flags::YInvert));
                }
            }
            Event::BufferDone => Captures::copy(app, address, qh),
            Event::Ready { .. } => {
                Captures::ready(app, address);
                app.shots_arrived();
            }
            Event::Failed => {
                Captures::drop_frame(app, address);
                app.captures.memory.remove(address);
            }
            _ => {}
        }
    }
}
