//! The pointer of a screen that is seen on another computer. In the video it would be as late as
//! everything there, so it is left out of it and goes ahead: where it is and how it looks is told on
//! a connection of its own, and it is drawn over the window there.

use std::{
    collections::HashMap,
    fs::File,
    io::{ErrorKind, Read, Write},
    os::{
        fd::{AsFd, AsRawFd},
        unix::net::UnixStream,
    },
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use base64::{Engine, prelude::BASE64_STANDARD};
use serde::{Deserialize, Serialize};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, delegate_noop,
    backend::WaylandError,
    globals::{GlobalList, GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer::WlBuffer,
        wl_compositor::WlCompositor,
        wl_output::{self, WlOutput},
        wl_pointer::WlPointer,
        wl_region::WlRegion,
        wl_registry::{self, WlRegistry},
        wl_seat::{self, WlSeat},
        wl_shm::{Format, WlShm},
        wl_shm_pool::WlShmPool,
        wl_subcompositor::WlSubcompositor,
        wl_subsurface::WlSubsurface,
        wl_surface::WlSurface,
    },
};
use wayland_protocols::{
    ext::{
        image_capture_source::v1::client::{
            ext_image_capture_source_v1::ExtImageCaptureSourceV1, ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1,
        },
        image_copy_capture::v1::client::{
            ext_image_copy_capture_cursor_session_v1::{self as cursor, ExtImageCopyCaptureCursorSessionV1},
            ext_image_copy_capture_frame_v1::{self as frame, ExtImageCopyCaptureFrameV1},
            ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1,
            ext_image_copy_capture_session_v1::{self as session, ExtImageCopyCaptureSessionV1},
        },
    },
    wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};
use wayland_protocols_wlr::{
    layer_shell::v1::client::{
        zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
        zwlr_layer_surface_v1::{self as layer, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1},
    },
    screencopy::v1::client::{
        zwlr_screencopy_frame_v1::{self as copy, ZwlrScreencopyFrameV1},
        zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
    },
};

use crate::hyprland::{self, Shown};

/// It is looked for so often while it moves, and while it rests.
const MOVES: Duration = Duration::from_millis(2);
const RESTS: Duration = Duration::from_millis(8);
const LATELY: Duration = Duration::from_secs(1);
/// So much of the screen around it is looked at to find out how it looks. It may be on its way.
const AROUND: i32 = 160;
/// A look that brings nothing for so long is over, and how often another one is tried.
const LOOKS: Duration = Duration::from_millis(400);
const TRIES: u8 = 4;
/// One that is hidden is looked for again.
const AGAIN: Duration = Duration::from_millis(700);
/// The window it is drawn over is looked for as often.
const WINDOW: Duration = Duration::from_millis(200);
/// No side of a pointer is longer, in pixels.
const MOST: u32 = 256;
/// A word of the other computer is not longer.
const LONG: usize = 512 * 1024;
/// So different a colour may be after all the mixing and rounding.
const ALIKE: f32 = 26.0;

/// What is told of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "point", rename_all = "lowercase")]
pub enum Point {
    /// The picture is so much wider than tall.
    Screen { aspect: f32 },
    /// As parts of the picture.
    At { at: [f32; 2] },
    /// It is hidden, or on another screen.
    Gone,
    /// Rows of blue, green, red and alpha. The other numbers are pixels as well, of which so many
    /// make one of the screen.
    Shape { size: [u32; 2], hot: [i32; 2], scale: f32, data: String },
    #[serde(other)]
    Unknown,
}

fn say(to: &mut impl Write, point: &Point) -> Result<()> {
    let bytes = serde_json::to_vec(point)?;
    to.write_all(&[&(bytes.len() as u32).to_be_bytes()[..], &bytes].concat())?;
    Ok(())
}

/// Takes the whole words out of what has come.
fn words(bytes: &mut Vec<u8>) -> Result<Vec<Point>> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(head) = bytes.get(from..from + 4) {
        let long = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        ensure!(long <= LONG, "{long} bytes are too many");
        let Some(word) = bytes.get(from + 4..from + 4 + long) else { break };
        out.push(serde_json::from_slice(word)?);
        from += 4 + long;
    }
    bytes.drain(..from);
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
struct Look {
    size: [u32; 2],
    hot: [i32; 2],
    pixels: Vec<u8>,
}

/// The pointers of the themes that may be shown. What the compositor draws itself it does not give away.
fn themes() -> (Vec<Look>, Option<Look>) {
    let chosen = Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "cursor-theme"]).output().ok();
    let chosen = chosen.map(|out| String::from_utf8_lossy(&out.stdout).trim().trim_matches('\'').to_owned());
    let size = Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "cursor-size"]).output().ok();
    let size = size.and_then(|out| String::from_utf8_lossy(&out.stdout).trim().parse::<u32>().ok()).unwrap_or(24);
    let names = std::env::var("XCURSOR_THEME").ok().into_iter().chain(chosen).chain(["default".into(), "chili-pen".into(), "chili-pen-clear".into()]);
    let mut all: Vec<Look> = Vec::new();
    let mut arrow = None;
    let mut seen: Vec<PathBuf> = Vec::new();
    for name in names.filter(|n| !n.is_empty()) {
        let theme = xcursor::CursorTheme::load(&name);
        let Some(path) = ["default", "left_ptr"].iter().find_map(|n| theme.load_icon(n)) else { continue };
        let Some(folder) = path.parent().map(PathBuf::from).filter(|f| !seen.contains(f)) else { continue };
        let read = |path: &PathBuf| std::fs::read(path).ok().and_then(|bytes| xcursor::parser::parse_xcursor(&bytes)).unwrap_or_default();
        let look = |image: &xcursor::parser::Image| Look { size: [image.width, image.height], hot: [image.xhot as i32, image.yhot as i32], pixels: image.pixels_rgba.clone() };
        if arrow.is_none() {
            arrow = read(&path).iter().min_by_key(|i| i.size.abs_diff(size)).map(look);
        }
        for file in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            for image in read(&file.path()).iter().filter(|i| i.width.max(i.height) <= MOST) {
                let look = look(image);
                if !all.contains(&look) {
                    all.push(look);
                }
            }
        }
        seen.push(folder);
    }
    (all, arrow)
}

/// A piece of the screen, in rows of blue, green, red and something.
struct Piece {
    size: [i32; 2],
    pixels: Vec<u8>,
}

impl Piece {
    fn at(&self, x: i32, y: i32) -> [f32; 3] {
        let i = (y * self.size[0] + x) as usize * 4;
        [0, 1, 2].map(|c| f32::from(self.pixels[i + c]))
    }
}

/// Which of these is on the screen, seen with it and without it. `None` if there is nothing, and
/// `Some(None)` if it is none of these.
fn which<'a>(with: &Piece, without: &Piece, looks: &[&'a Look]) -> Option<Option<&'a Look>> {
    let [w, h] = with.size;
    let differs = |x: i32, y: i32| with.at(x, y).iter().zip(without.at(x, y)).any(|(a, b)| (a - b).abs() > 6.0);
    let spots: Vec<[i32; 2]> = (0..h).flat_map(|y| (0..w).map(move |x| [x, y])).filter(|p| differs(p[0], p[1])).collect();
    let first = |i: usize| spots.iter().map(|p| p[i]).min();
    let (left, top) = (first(0)?, first(1)?);
    let mut best: Option<(f32, &Look)> = None;
    for look in looks {
        let [lw, lh] = look.size.map(|v| v as i32);
        let inked: Vec<([i32; 2], [f32; 4])> = (0..lh)
            .flat_map(|y| (0..lw).map(move |x| [x, y]))
            .map(|p| (p, [0, 1, 2, 3].map(|c| f32::from(look.pixels[((p[1] * lw + p[0]) * 4) as usize + c]))))
            .filter(|(_, ink)| ink[3] > 0.0)
            .collect();
        let edge = |i: usize| inked.iter().map(|(p, _)| p[i]).min().unwrap_or(0);
        let (from_x, from_y) = (left - edge(0), top - edge(1));
        // Its edge may have the colour of what lies under it.
        for (dx, dy) in (-3..=1).flat_map(|y| (-3..=1).map(move |x| (x, y))) {
            let (x, y) = (from_x + dx, from_y + dy);
            let mut wrong = 0.0;
            let mut count = 0.0_f32;
            for (p, ink) in &inked {
                let at = [x + p[0], y + p[1]];
                if at[0] < 0 || at[1] < 0 || at[0] >= w || at[1] >= h {
                    continue;
                }
                let (under, seen) = (without.at(at[0], at[1]), with.at(at[0], at[1]));
                wrong += (0..3).map(|c| (ink[c] + under[c] * (1.0 - ink[3] / 255.0) - seen[c]).abs()).sum::<f32>() / 3.0;
                count += 1.0;
            }
            // What is seen and not in it counts as well.
            let covers = |p: &[i32; 2]| {
                let [px, py] = [p[0] - x, p[1] - y];
                (0..lw).contains(&px) && (0..lh).contains(&py) && look.pixels[((py * lw + px) * 4 + 3) as usize] > 0
            };
            let beside = spots.iter().filter(|p| !covers(p)).count() as f32;
            let score = (wrong + beside * 128.0) / (count + beside).max(1.0);
            if best.is_none_or(|(least, _)| score < least) {
                best = Some((score, look));
            }
        }
    }
    Some(best.filter(|(score, _)| *score < ALIKE).map(|(_, look)| look))
}

/// A buffer that the compositor writes to, and its memory.
fn memory(shm: &WlShm, handle: &QueueHandle<Host>, [w, h, stride]: [i32; 3], format: Format) -> Result<(File, WlBuffer)> {
    let file = File::from(rustix::fs::memfd_create("chili-pointer", rustix::fs::MemfdFlags::CLOEXEC)?);
    let long = stride * h;
    file.set_len(long as u64)?;
    let pool = shm.create_pool(file.as_fd(), long, handle, ());
    let buffer = pool.create_buffer(0, w, h, stride, format, handle, ());
    pool.destroy();
    Ok((file, buffer))
}

/// A copy of something that is on its way.
struct Shot {
    file: File,
    size: [i32; 2],
    stride: i32,
    format: Format,
    buffer: WlBuffer,
    /// Whether it has come, once it is known.
    came: Option<bool>,
}

impl Shot {
    fn piece(&self) -> Option<Piece> {
        use std::os::unix::fs::FileExt;
        let turned = match self.format {
            Format::Argb8888 | Format::Xrgb8888 => false,
            Format::Abgr8888 | Format::Xbgr8888 => true,
            _ => return None,
        };
        let mut all = vec![0; (self.stride * self.size[1]) as usize];
        self.file.read_exact_at(&mut all, 0).ok()?;
        let mut pixels: Vec<u8> = all.chunks(self.stride as usize).flat_map(|row| &row[..self.size[0] as usize * 4]).copied().collect();
        if turned {
            pixels.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.swap(0, 2));
        }
        Some(Piece { size: self.size, pixels })
    }
}

/// A session for a single picture of the pointer. The first picture of a session is copied at once. A
/// later one waits until the pointer changes, and Hyprland 0.57 crashes at that change if the frame
/// was destroyed while it waited.
struct Once {
    told: ExtImageCopyCaptureCursorSessionV1,
    session: ExtImageCopyCaptureSessionV1,
    frame: ExtImageCopyCaptureFrameV1,
}

impl Drop for Once {
    fn drop(&mut self) {
        self.frame.destroy();
        self.session.destroy();
        self.told.destroy();
    }
}

/// Marks what belongs to a session for a single picture: the lasting one tells of the changes.
struct Single;

/// The look at the pointer that is going on.
struct Trying {
    since: Instant,
    /// Kept until the look is over.
    _own: Option<Once>,
    around: Vec<ZwlrScreencopyFrameV1>,
}

/// What the side that is seen hears from the compositor.
#[derive(Default)]
struct Host {
    names: HashMap<u32, String>,
    mouse: bool,
    size: [u32; 2],
    hot: [i32; 2],
    changed: bool,
    over: bool,
    /// Its own picture, and the screen with it and without it.
    shots: [Option<Shot>; 3],
    shm: Option<WlShm>,
}

impl Host {
    fn come(&mut self, i: usize, came: bool) {
        if let Some(shot) = &mut self.shots[i] {
            shot.came = Some(came);
        }
    }

    fn clear(&mut self) {
        for shot in self.shots.iter_mut().filter_map(Option::take) {
            shot.buffer.destroy();
        }
    }
}

delegate_noop!(Host: ignore WlShm);
delegate_noop!(Host: WlShmPool);
delegate_noop!(Host: ignore WlBuffer);
delegate_noop!(Host: ignore WlPointer);
delegate_noop!(Host: ExtImageCaptureSourceV1);
delegate_noop!(Host: ExtOutputImageCaptureSourceManagerV1);
delegate_noop!(Host: ExtImageCopyCaptureManagerV1);
delegate_noop!(Host: ZwlrScreencopyManagerV1);

impl Dispatch<ExtImageCopyCaptureCursorSessionV1, Single> for Host {
    fn event(_: &mut Self, _: &ExtImageCopyCaptureCursorSessionV1, _: cursor::Event, _: &Single, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ExtImageCopyCaptureSessionV1, Single> for Host {
    fn event(_: &mut Self, _: &ExtImageCopyCaptureSessionV1, _: session::Event, _: &Single, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlRegistry, GlobalListContents> for Host {
    fn event(_: &mut Self, _: &WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlOutput, u32> for Host {
    fn event(host: &mut Self, _: &WlOutput, event: wl_output::Event, number: &u32, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_output::Event::Name { name } = event {
            host.names.insert(*number, name);
        }
    }
}

impl Dispatch<WlSeat, ()> for Host {
    fn event(host: &mut Self, _: &WlSeat, event: wl_seat::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(all) } = event {
            host.mouse = all.contains(wl_seat::Capability::Pointer);
        }
    }
}

impl Dispatch<ExtImageCopyCaptureCursorSessionV1, ()> for Host {
    fn event(host: &mut Self, _: &ExtImageCopyCaptureCursorSessionV1, event: cursor::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if let cursor::Event::Hotspot { x, y } = event {
            host.hot = [x, y];
            host.changed = true;
        }
    }
}

impl Dispatch<ExtImageCopyCaptureSessionV1, ()> for Host {
    fn event(host: &mut Self, _: &ExtImageCopyCaptureSessionV1, event: session::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            session::Event::BufferSize { width, height } => host.size = [width, height],
            session::Event::Done => host.changed = true,
            session::Event::Stopped => host.over = true,
            _ => {}
        }
    }
}

impl Dispatch<ExtImageCopyCaptureFrameV1, ()> for Host {
    fn event(host: &mut Self, _: &ExtImageCopyCaptureFrameV1, event: frame::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            frame::Event::Ready => host.come(0, true),
            frame::Event::Failed { .. } => host.come(0, false),
            _ => {}
        }
    }
}

impl Dispatch<ZwlrScreencopyFrameV1, usize> for Host {
    fn event(host: &mut Self, shot: &ZwlrScreencopyFrameV1, event: copy::Event, i: &usize, _: &Connection, handle: &QueueHandle<Self>) {
        match event {
            copy::Event::Buffer { format: WEnum::Value(format), width, height, stride } if host.shots[*i].is_none() => {
                let Some(shm) = &host.shm else { return };
                let size = [width as i32, height as i32];
                let Ok((file, buffer)) = memory(shm, handle, [size[0], size[1], stride as i32], format) else { return };
                shot.copy(&buffer);
                host.shots[*i] = Some(Shot { file, size, stride: stride as i32, format, buffer, came: None });
            }
            copy::Event::Ready { .. } => host.come(*i, true),
            copy::Event::Failed => host.come(*i, false),
            _ => {}
        }
    }
}

fn outputs<T: Dispatch<WlOutput, u32> + 'static>(globals: &GlobalList, handle: &QueueHandle<T>) -> Vec<(u32, WlOutput)> {
    let numbers: Vec<u32> = globals.contents().with_list(|all| all.iter().filter(|g| g.interface == WlOutput::interface().name).map(|g| g.name).collect());
    numbers.into_iter().map(|n| (n, globals.registry().bind(n, 4, handle, n))).collect()
}

/// Waits until the compositor or the other one says something, or for this long.
fn wait<T>(queue: &mut EventQueue<T>, state: &mut T, other: &UnixStream, long: Duration) -> Result<()> {
    queue.dispatch_pending(state)?;
    queue.flush()?;
    if let Some(guard) = queue.prepare_read() {
        let mut all = [guard.connection_fd().as_raw_fd(), other.as_raw_fd()].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
        // SAFETY: both are open, and the list lives through the call.
        unsafe { libc::poll(all.as_mut_ptr(), all.len() as libc::nfds_t, long.as_millis() as libc::c_int) };
        if all[0].revents != 0 {
            match guard.read() {
                Err(WaylandError::Io(error)) if error.kind() == ErrorKind::WouldBlock => {}
                end => drop(end?),
            }
        }
    }
    queue.dispatch_pending(state)?;
    Ok(())
}

/// Where a point of all the screens is in the picture, which has no rim.
fn part([x, y, w, h]: [i32; 4], rim: i32, at: [i32; 2]) -> Option<[f32; 2]> {
    if !(x..x + w).contains(&at[0]) || !(y..y + h).contains(&at[1]) {
        return None;
    }
    let one = |at: i32, from: i32, long: i32| ((at - from - rim) as f32 / (long - 2 * rim).max(1) as f32).clamp(0.0, 1.0);
    Some([one(at[0], x, w), one(at[1], y, h)])
}

/// Tells of the pointer of this screen until nobody listens any more. The picture has so much less at
/// every side.
pub fn tell(shown: &Shown, rim: i32, mut to: UnixStream) -> Result<()> {
    let (looks, arrow) = themes();
    let arrow = arrow.context("no theme of pointers")?;
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Host>(&connection)?;
    let handle = queue.handle();
    let mut host = Host { shm: Some(globals.bind(&handle, 1..=1, ())?), ..Host::default() };
    let seat: WlSeat = globals.bind(&handle, 1..=5, ())?;
    let outputs = outputs(&globals, &handle);
    queue.roundtrip(&mut host)?;
    let output = outputs.iter().find(|(n, _)| host.names.get(n) == Some(&shown.name)).map(|(_, o)| o).context("the screen is gone")?;
    ensure!(host.mouse, "there is no pointer");
    let sources: ExtOutputImageCaptureSourceManagerV1 = globals.bind(&handle, 1..=1, ())?;
    let copies: ExtImageCopyCaptureManagerV1 = globals.bind(&handle, 1..=1, ())?;
    let screens: ZwlrScreencopyManagerV1 = globals.bind(&handle, 1..=3, ())?;
    let source = sources.create_source(output, &handle, ());
    let mouse = seat.get_pointer(&handle, ());
    let told = copies.create_pointer_cursor_session(&source, &mouse, &handle, ());
    let _session = told.get_capture_session(&handle, ());
    queue.roundtrip(&mut host)?;

    let [x, y, w, h] = shown.place;
    say(&mut to, &Point::Screen { aspect: (w - 2 * rim).max(1) as f32 / (h - 2 * rim).max(1) as f32 })?;
    let scale = shown.size[0] as f32 / w.max(1) as f32;
    let mut trying: Option<Trying> = None;
    let mut tries = 0;
    let mut hidden = true;
    let mut last: Option<Look> = None;
    let mut was: Option<Option<[f32; 2]>> = None;
    let (mut stood, mut moved) = ([i32::MIN; 2], Instant::now());
    let mut looked: Option<Instant> = None;
    host.changed = true;
    loop {
        let quick = trying.is_some() || moved.elapsed() < LATELY;
        wait(&mut queue, &mut host, &to, if quick { MOVES } else { RESTS })?;
        ensure!(!host.over, "the compositor tells no more");
        let mut byte = [0];
        to.set_nonblocking(true)?;
        let end = to.read(&mut byte);
        to.set_nonblocking(false)?;
        if matches!(end, Ok(0)) {
            return Ok(());
        }
        let at = hyprland::pointer()?;
        let place = part(shown.place, rim, at);

        if host.changed {
            // What is under way is of the last one.
            host.changed = false;
            tries = TRIES;
        } else if hidden && tries == 0 && moved.elapsed() < AGAIN && looked.is_none_or(|l| l.elapsed() > AGAIN) {
            tries = 1;
        }
        if tries > 0 && trying.is_none() && place.is_some() {
            tries -= 1;
            looked = Some(Instant::now());
            let own = if host.size.iter().all(|v| (1..=MOST).contains(v)) {
                let [w, h] = host.size.map(|v| v as i32);
                let shm = host.shm.as_ref().context("no memory")?;
                let (file, buffer) = memory(shm, &handle, [w, h, w * 4], Format::Argb8888)?;
                let told = copies.create_pointer_cursor_session(&source, &mouse, &handle, Single);
                let session = told.get_capture_session(&handle, Single);
                let frame = session.create_frame(&handle, ());
                frame.attach_buffer(&buffer);
                frame.damage_buffer(0, 0, w, h);
                frame.capture();
                host.shots[0] = Some(Shot { file, size: [w, h], stride: w * 4, format: Format::Argb8888, buffer, came: None });
                Some(Once { told, session, frame })
            } else {
                None
            };
            let side = [AROUND.min(w), AROUND.min(h)];
            let left = (at[0] - x - side[0] / 2).clamp(0, w - side[0]);
            let top = (at[1] - y - side[1] / 2).clamp(0, h - side[1]);
            let around = [1, 0].map(|with| screens.capture_output_region(with, output, left, top, side[0], side[1], &handle, 2 - with as usize));
            trying = Some(Trying { since: Instant::now(), _own: own, around: around.into() });
        }
        let done = host.shots[1..].iter().all(|s| s.as_ref().is_some_and(|s| s.came.is_some()));
        if let Some(over) = trying.take_if(|t| done || t.since.elapsed() > LOOKS) {
            let piece = |i: usize| host.shots[i].as_ref().filter(|s| s.came == Some(true)).and_then(Shot::piece);
            // A program that draws it itself gives it away.
            let own = piece(0).filter(|p| p.pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
            let own = own.map(|p| Look { size: p.size.map(|v| v as u32), hot: host.hot, pixels: p.pixels });
            let found = match (own, piece(1).zip(piece(2))) {
                (Some(own), _) => Some(Some(own)),
                (None, Some((with, without))) if with.size == without.size => {
                    let fits: Vec<&Look> = looks.iter().filter(|l| l.size == host.size && l.hot == host.hot).collect();
                    match which(&with, &without, &fits) {
                        None => Some(None),
                        Some(Some(look)) => Some(Some(look.clone())),
                        // It may have been on its way out of the piece.
                        Some(None) if tries > 0 => None,
                        Some(None) => Some(Some(arrow.clone())),
                    }
                }
                _ if tries > 0 => None,
                _ => Some(Some(arrow.clone())),
            };
            if let Some(found) = found {
                tries = 0;
                hidden = found.is_none();
                if let Some(look) = found.filter(|look| last.as_ref() != Some(look)) {
                    say(&mut to, &Point::Shape { size: look.size, hot: look.hot, scale, data: BASE64_STANDARD.encode(&look.pixels) })?;
                    last = Some(look);
                }
            }
            over.around.iter().for_each(ZwlrScreencopyFrameV1::destroy);
            host.clear();
        }

        let now = place.filter(|_| !hidden);
        if was != Some(now) {
            say(&mut to, &now.map_or(Point::Gone, |at| Point::At { at }))?;
            was = Some(now);
        }
        if stood != at {
            (stood, moved) = (at, Instant::now());
        }
    }
}

/// The window of the video, as it lies on its screen.
#[derive(Debug, Clone, PartialEq)]
struct Window {
    screen: String,
    place: [f32; 4],
}

/// The picture in its window: as large as it can be, and in the middle.
fn picture([x, y, w, h]: [f32; 4], aspect: f32) -> [f32; 4] {
    let (wide, tall) = if w / h.max(1.0) > aspect { (h * aspect, h) } else { (w, w / aspect) };
    [x + (w - wide) / 2.0, y + (h - tall) / 2.0, wide, tall]
}

fn window() -> Option<Window> {
    let (screen, place) = hyprland::window(super::screen::WINDOW).ok()??;
    Some(Window { screen, place: place.map(|v| v as f32) })
}

/// What the side that sees it hears from the compositor.
#[derive(Default)]
struct Guest {
    names: HashMap<u32, String>,
    size: Option<[u32; 2]>,
    closed: bool,
}

delegate_noop!(Guest: ignore WlShm);
delegate_noop!(Guest: WlShmPool);
delegate_noop!(Guest: ignore WlBuffer);
delegate_noop!(Guest: WlCompositor);
delegate_noop!(Guest: WlSubcompositor);
delegate_noop!(Guest: WlSubsurface);
delegate_noop!(Guest: WlRegion);
delegate_noop!(Guest: ignore WlSurface);
delegate_noop!(Guest: WpViewporter);
delegate_noop!(Guest: WpViewport);
delegate_noop!(Guest: ZwlrLayerShellV1);

impl Dispatch<WlRegistry, GlobalListContents> for Guest {
    fn event(_: &mut Self, _: &WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlOutput, u32> for Guest {
    fn event(guest: &mut Self, _: &WlOutput, event: wl_output::Event, number: &u32, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_output::Event::Name { name } = event {
            guest.names.insert(*number, name);
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for Guest {
    fn event(guest: &mut Self, surface: &ZwlrLayerSurfaceV1, event: layer::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            layer::Event::Configure { serial, width, height } => {
                surface.ack_configure(serial);
                guest.size = Some([width, height]);
            }
            layer::Event::Closed => guest.closed = true,
            _ => {}
        }
    }
}

/// A clear sheet over a whole screen, and the pointer on it. To move it costs nothing: it is never
/// drawn again.
struct Sheet {
    screen: String,
    surface: WlSurface,
    view: WpViewport,
    layer: ZwlrLayerSurfaceV1,
    pointer: WlSurface,
    pointer_view: WpViewport,
    place: WlSubsurface,
}

impl Drop for Sheet {
    fn drop(&mut self) {
        self.place.destroy();
        self.pointer_view.destroy();
        self.pointer.destroy();
        self.view.destroy();
        self.layer.destroy();
        self.surface.destroy();
    }
}

/// Draws the pointer over the window until nothing more comes.
pub fn draw(mut from: UnixStream) -> Result<()> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Guest>(&connection)?;
    let handle = queue.handle();
    let mut guest = Guest::default();
    let compositor: WlCompositor = globals.bind(&handle, 4..=5, ())?;
    let parts: WlSubcompositor = globals.bind(&handle, 1..=1, ())?;
    let views: WpViewporter = globals.bind(&handle, 1..=1, ())?;
    let layers: ZwlrLayerShellV1 = globals.bind(&handle, 1..=4, ())?;
    let shm: WlShm = globals.bind(&handle, 1..=1, ())?;
    let outputs = outputs(&globals, &handle);
    queue.roundtrip(&mut guest)?;
    let buffer = |pixels: &[u8], [w, h]: [u32; 2]| -> Result<WlBuffer> {
        let mut file = File::from(rustix::fs::memfd_create("chili-pointer", rustix::fs::MemfdFlags::CLOEXEC)?);
        file.write_all(pixels)?;
        let pool = shm.create_pool(file.as_fd(), pixels.len() as i32, &handle, ());
        let buffer = pool.create_buffer(0, w as i32, h as i32, w as i32 * 4, Format::Argb8888, &handle, ());
        pool.destroy();
        Ok(buffer)
    };
    let clear = buffer(&[0; 4], [1, 1])?;

    let mut aspect = 16.0 / 9.0;
    let mut at: Option<[f32; 2]> = None;
    let mut shape: Option<(WlBuffer, [i32; 2], [f32; 2])> = None;
    let mut sheet: Option<Sheet> = None;
    // Whether the sheet has its size, and what it shows.
    let mut ready = false;
    let mut shown: Option<[i32; 2]> = None;
    let mut fresh = false;
    let mut over = window();
    let mut looked = Instant::now();
    let mut heard = Vec::new();
    from.set_nonblocking(true)?;
    loop {
        wait(&mut queue, &mut guest, &from, WINDOW.saturating_sub(looked.elapsed()).max(Duration::from_millis(1)))?;
        let mut bytes = [0; 16 * 1024];
        loop {
            match from.read(&mut bytes) {
                Ok(0) => return Ok(()),
                Ok(got) => heard.extend_from_slice(&bytes[..got]),
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) => return Err(error.into()),
            }
        }
        for word in words(&mut heard)? {
            match word {
                Point::Screen { aspect: new } if new.is_finite() && new > 0.0 => aspect = new,
                Point::At { at: new } if new.iter().all(|v| (0.0..=1.0).contains(v)) => at = Some(new),
                Point::Gone => at = None,
                Point::Shape { size, hot, scale, data } => {
                    let pixels = BASE64_STANDARD.decode(data)?;
                    let fits = size.iter().all(|v| (1..=MOST).contains(v)) && pixels.len() == (size[0] * size[1] * 4) as usize;
                    ensure!(fits && scale.is_finite() && scale >= 0.1, "no pointer looks like that");
                    if let Some((old, ..)) = shape.replace((buffer(&pixels, size)?, hot.map(|v| (v as f32 / scale).round() as i32), size.map(|v| (v as f32 / scale).max(1.0)))) {
                        old.destroy();
                    }
                    fresh = true;
                }
                _ => {}
            }
        }
        if looked.elapsed() >= WINDOW {
            looked = Instant::now();
            over = window();
        }

        if guest.closed || sheet.as_ref().is_some_and(|s| over.as_ref().is_none_or(|o| o.screen != s.screen)) {
            sheet = None;
            (guest.closed, guest.size, ready, shown) = (false, None, false, None);
        }
        if sheet.is_none()
            && let Some(over) = &over
            && let Some((_, output)) = outputs.iter().find(|(n, _)| guest.names.get(n) == Some(&over.screen))
        {
            let surface = compositor.create_surface(&handle, ());
            let pointer = compositor.create_surface(&handle, ());
            let nothing = compositor.create_region(&handle, ());
            surface.set_input_region(Some(&nothing));
            pointer.set_input_region(Some(&nothing));
            nothing.destroy();
            let layer = layers.get_layer_surface(&surface, Some(output), Layer::Overlay, "chili-pointer".into(), &handle, ());
            layer.set_anchor(Anchor::all());
            layer.set_exclusive_zone(-1);
            layer.set_keyboard_interactivity(KeyboardInteractivity::None);
            surface.commit();
            let place = parts.get_subsurface(&pointer, &surface, &handle, ());
            let (view, pointer_view) = (views.get_viewport(&surface, &handle, ()), views.get_viewport(&pointer, &handle, ()));
            sheet = Some(Sheet { screen: over.screen.clone(), surface, view, layer, pointer, pointer_view, place });
            fresh = true;
        }
        let Some(sheet) = &sheet else { continue };
        let mut changed = false;
        if let Some([w, h]) = guest.size.take().filter(|s| s[0] > 0 && s[1] > 0) {
            sheet.view.set_destination(w as i32, h as i32);
            sheet.surface.attach(Some(&clear), 0, 0);
            sheet.surface.damage_buffer(0, 0, 1, 1);
            (ready, changed) = (true, true);
        }
        if !ready {
            continue;
        }
        let wanted = match (&over, at, &shape) {
            (Some(over), Some(at), Some((_, hot, _))) => {
                let [x, y, w, h] = picture(over.place, aspect);
                Some([(x + at[0] * w).round() as i32 - hot[0], (y + at[1] * h).round() as i32 - hot[1]])
            }
            _ => None,
        };
        if wanted.is_some() && (fresh || shown.is_none())
            && let Some((picture, _, size)) = &shape
        {
            sheet.pointer.attach(Some(picture), 0, 0);
            sheet.pointer.damage_buffer(0, 0, i32::MAX, i32::MAX);
            sheet.pointer_view.set_destination(size[0].round() as i32, size[1].round() as i32);
            sheet.pointer.commit();
            (fresh, changed) = (false, true);
        } else if wanted.is_none() && shown.is_some() {
            sheet.pointer.attach(None, 0, 0);
            sheet.pointer.commit();
            changed = true;
        }
        if let Some([x, y]) = wanted.filter(|_| wanted != shown) {
            sheet.place.set_position(x, y);
            changed = true;
        }
        shown = wanted;
        if changed {
            sheet.surface.commit();
            queue.flush()?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs a compositor, which an error here can crash: run it in a nested one"]
    fn the_pointer_here_is_told() {
        let (to, from) = UnixStream::pair().unwrap();
        let shown = hyprland::focused().unwrap();
        let telling = std::thread::spawn(move || tell(&shown, 0, to));
        std::thread::sleep(Duration::from_secs(20));
        drop(from);
        telling.join().unwrap().unwrap();
    }

    #[test]
    fn the_place_is_told_without_the_rim() {
        let screen = [100, 0, 1010, 510];
        assert_eq!(part(screen, 5, [105, 5]), Some([0.0, 0.0]));
        assert_eq!(part(screen, 5, [605, 255]), Some([0.5, 0.5]));
        assert_eq!(part(screen, 5, [1109, 509]), Some([1.0, 1.0]));
        assert_eq!(part(screen, 5, [99, 5]), None);
    }

    #[test]
    fn the_picture_is_in_the_middle_of_its_window() {
        assert_eq!(picture([0.0, 0.0, 1000.0, 1000.0], 2.0), [0.0, 250.0, 1000.0, 500.0]);
        assert_eq!(picture([10.0, 0.0, 1000.0, 200.0], 2.0), [310.0, 0.0, 400.0, 200.0]);
    }

    #[test]
    fn words_come_in_pieces() {
        let mut all = Vec::new();
        say(&mut all, &Point::At { at: [0.25, 1.0] }).unwrap();
        say(&mut all, &Point::Gone).unwrap();
        let mut heard = all[..all.len() - 3].to_vec();
        assert_eq!(words(&mut heard).unwrap(), [Point::At { at: [0.25, 1.0] }]);
        heard.extend(&all[all.len() - 3..]);
        assert_eq!(words(&mut heard).unwrap(), [Point::Gone]);
        assert!(heard.is_empty());
        assert!(words(&mut vec![255; 8]).is_err());
    }

    /// A white bar, or a white box, with a black line on its left.
    fn look(w: u32) -> Look {
        let pixels = (0..12 * w).flat_map(|i| if i % w == 0 { [0, 0, 0, 255] } else { [255; 4] }).collect();
        Look { size: [w, 12], hot: [0, 0], pixels }
    }

    #[test]
    fn a_pointer_is_known_by_what_it_covers() {
        let (thin, wide) = (look(4), look(9));
        for under in [90, 255] {
            let without = Piece { size: [40, 40], pixels: vec![under; 40 * 40 * 4] };
            let mut with = Piece { size: [40, 40], pixels: without.pixels.clone() };
            assert_eq!(which(&with, &without, &[&thin, &wide]), None);
            for y in 0..12 {
                for x in 0..9 {
                    let ink = if x == 0 { 0 } else { 255 };
                    with.pixels[((y + 7) * 40 + x + 11) * 4..][..4].fill(ink);
                }
            }
            if under == 90 {
                assert_eq!(which(&with, &without, &[&thin, &wide]), Some(Some(&wide)));
                assert_eq!(which(&with, &without, &[&thin]), Some(None));
            } else {
                // White on white, only the line is seen: one of them, and not nothing.
                assert!(matches!(which(&with, &without, &[&thin, &wide]), Some(Some(_))));
            }
        }
    }
}
