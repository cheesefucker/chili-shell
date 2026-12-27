//! Makes a video of a screen. The compositor gives every new picture of it in the memory of the
//! graphics card, without the pointer, and only when something has changed.

use std::{
    io::Write,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer::WlBuffer,
        wl_output::{self, WlOutput},
        wl_registry::{self, WlRegistry},
    },
};
use wayland_protocols::{
    ext::{
        image_capture_source::v1::client::{
            ext_image_capture_source_v1::ExtImageCaptureSourceV1, ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1,
        },
        image_copy_capture::v1::client::{
            ext_image_copy_capture_frame_v1::{self as frame, ExtImageCopyCaptureFrameV1},
            ext_image_copy_capture_manager_v1::{ExtImageCopyCaptureManagerV1, Options},
            ext_image_copy_capture_session_v1::{self as session, ExtImageCopyCaptureSessionV1},
        },
    },
    wp::linux_dmabuf::zv1::client::{zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1, zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1},
};

use crate::{
    av::{self, Films, Frame},
    wayland::{buffer, device, node, wait},
};

/// One is drawn while another one is filmed.
const ROUND: usize = 3;
/// When nothing changes any more the last picture is told so many times again, and gets sharp.
const SHARPER: u32 = 24;
/// The first byte of every piece on the way: this one is of the video.
const VIDEO: u8 = 0;

pub struct Want {
    pub output: String,
    /// The screen it is seen on.
    pub most: [i32; 2],
    pub frames: u32,
    /// Thousands of bits in a second.
    pub rate: u32,
    /// So much is left out at every side, in pixels.
    pub rim: u32,
}

#[derive(Default)]
struct State {
    names: Vec<(u32, String)>,
    size: [i32; 2],
    device: Option<u64>,
    /// How the pictures have to be is known, or has changed.
    told: bool,
    came: Option<bool>,
    over: bool,
}

delegate_noop!(State: ExtImageCaptureSourceV1);
delegate_noop!(State: ExtOutputImageCaptureSourceManagerV1);
delegate_noop!(State: ExtImageCopyCaptureManagerV1);
delegate_noop!(State: ignore ZwpLinuxDmabufV1);
delegate_noop!(State: ignore ZwpLinuxBufferParamsV1);

impl Dispatch<WlBuffer, usize> for State {
    fn event(_: &mut Self, _: &WlBuffer, _: <WlBuffer as Proxy>::Event, _: &usize, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlOutput, u32> for State {
    fn event(state: &mut Self, _: &WlOutput, event: wl_output::Event, number: &u32, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_output::Event::Name { name } = event {
            state.names.push((*number, name));
        }
    }
}

impl Dispatch<ExtImageCopyCaptureSessionV1, ()> for State {
    fn event(state: &mut Self, _: &ExtImageCopyCaptureSessionV1, event: session::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            session::Event::BufferSize { width, height } => state.size = [width as i32, height as i32],
            session::Event::DmabufDevice { device: bytes } => state.device = device(&bytes),
            session::Event::Done => state.told = true,
            session::Event::Stopped => state.over = true,
            _ => {}
        }
    }
}

impl Dispatch<ExtImageCopyCaptureFrameV1, ()> for State {
    fn event(state: &mut Self, _: &ExtImageCopyCaptureFrameV1, event: frame::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            frame::Event::Ready => state.came = Some(true),
            frame::Event::Failed { .. } => state.came = Some(false),
            _ => {}
        }
    }
}

/// As large as it is seen, but never larger than it is, and with even sides.
fn fit([w, h]: [i32; 2], most: [i32; 2]) -> [i32; 2] {
    let part = (f64::from(most[0]) / f64::from(w)).min(f64::from(most[1]) / f64::from(h)).min(1.0);
    [w, h].map(|side| ((f64::from(side) * part / 2.0).round() as i32 * 2).max(64))
}

pub fn run(want: &Want) -> Result<()> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<State>(&connection)?;
    let handle = queue.handle();
    let mut state = State::default();
    let maker: ZwpLinuxDmabufV1 = globals.bind(&handle, 3..=4, ())?;
    let sources: ExtOutputImageCaptureSourceManagerV1 = globals.bind(&handle, 1..=1, ()).context("the compositor gives no pictures of a screen")?;
    let copies: ExtImageCopyCaptureManagerV1 = globals.bind(&handle, 1..=1, ()).context("the compositor gives no pictures of a screen")?;
    let numbers: Vec<u32> = globals.contents().with_list(|all| all.iter().filter(|g| g.interface == WlOutput::interface().name).map(|g| g.name).collect());
    let outputs: Vec<(u32, WlOutput)> = numbers.into_iter().map(|n| (n, globals.registry().bind(n, 4, &handle, n))).collect();
    queue.roundtrip(&mut state)?;
    let number = state.names.iter().find(|(_, name)| *name == want.output).map(|(n, _)| *n);
    let output = outputs.iter().find(|(n, _)| Some(*n) == number).map(|(_, o)| o).with_context(|| format!("there is no screen {}", want.output))?;
    let source = sources.create_source(output, &handle, ());
    // Without the pointer: that is told apart.
    let session = copies.create_session(&source, Options::empty(), &handle, ());
    while !state.told {
        ensure!(!state.over, "the screen is gone");
        queue.blocking_dispatch(&mut state)?;
    }
    let card = av::card(&node(state.device.context("the compositor keeps its graphics card to itself")?)?)?;

    let mut out = std::io::stdout().lock();
    let mut give = |bytes: &[u8]| -> Result<()> {
        let mut piece = Vec::with_capacity(bytes.len() + 5);
        piece.extend((bytes.len() as u32 + 1).to_be_bytes());
        piece.push(VIDEO);
        piece.extend(bytes);
        out.write_all(&piece)?;
        Ok(out.flush()?)
    };
    let pace = Duration::from_secs(1) / want.frames;
    let begun = Instant::now();
    loop {
        // This is the first time, or the size of the screen is another one now.
        state.told = false;
        let size = state.size;
        let rim = want.rim as i32;
        ensure!(size.iter().all(|v| *v > 2 * rim + 64), "the screen has no size");
        let pool = av::pictures(&card, size)?;
        let mut round = Vec::new();
        for _ in 0..ROUND {
            let frame = Frame::of(&pool)?;
            let buffer = buffer(&maker, &handle, &frame)?;
            round.push((frame, buffer));
        }
        let mut films: Option<Films> = None;
        let mut last = Instant::now();
        let mut again = SHARPER;
        for i in (0..ROUND).cycle() {
            let picture = session.create_frame(&handle, ());
            picture.attach_buffer(&round[i].1);
            picture.damage_buffer(0, 0, size[0], size[1]);
            picture.capture();
            state.came = None;
            while state.came.is_none() {
                let calm = films.is_some() && again < SHARPER;
                wait(&mut queue, &mut state, None, if calm { pace.as_millis().max(1) as i32 * 2 } else { 1000 })?;
                ensure!(!state.over, "the screen is gone");
                if state.came.is_none()
                    && calm
                    && last.elapsed() >= pace
                    && let Some(films) = &mut films
                {
                    let old = &mut round[(i + ROUND - 1) % ROUND].0;
                    old.trim(want.rim as usize, begun.elapsed().as_micros() as i64);
                    films.film(old, &mut give)?;
                    (last, again) = (Instant::now(), again + 1);
                }
            }
            picture.destroy();
            if state.came == Some(false) {
                if state.told {
                    break;
                }
                // It may be off for a while.
                std::thread::sleep(pace.max(Duration::from_millis(20)));
                continue;
            }
            last = Instant::now();
            let frame = &mut round[i].0;
            frame.trim(want.rim as usize, begun.elapsed().as_micros() as i64);
            if films.is_none() {
                films = Some(Films::new(&card, frame, fit(size.map(|v| v - 2 * rim), want.most), want.frames, want.rate)?);
            }
            if let Some(films) = &mut films {
                films.film(frame, &mut give)?;
            }
            again = 0;
            if state.told {
                break;
            }
            // Much sooner, or some are missed when both go equally fast.
            std::thread::sleep((pace / 2).saturating_sub(last.elapsed()));
        }
        round.iter().for_each(|(_, buffer)| buffer.destroy());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_fits_and_is_not_made_larger() {
        assert_eq!(fit([2550, 1430], [1920, 1080]), [1920, 1076]);
        assert_eq!(fit([1280, 720], [1920, 1080]), [1280, 720]);
        assert_eq!(fit([1080, 1920], [1920, 1080]), [608, 1080]);
    }
}
