//! What the pointer drags goes with it to another computer. A program there or here has begun to drag
//! something with the usual means of Wayland. At the edge the shell looks what it is, as any program
//! would over which it is held, and the shell on the other side begins to drag the same thing, so
//! that every program there can take it. The files come behind it, and it falls when they are there.

use std::{
    ffi::c_void,
    io::{Read, Write},
    os::fd::AsRawFd,
    path::PathBuf,
    time::{Duration, Instant},
};

use chili_gfx::{Output, Pass, Renderer, Scene};
use chili_ipc::{
    Request,
    link::{LinkAsk, Load, Parcel, Side, Stage},
};
use smithay_client_toolkit::{
    data_device_manager::{
        DataDeviceManagerState, ReadPipe, WritePipe,
        data_device::{DataDevice, DataDeviceHandler},
        data_offer::{DataOfferHandler, DragOffer},
        data_source::{DataSourceHandler, DragSource},
    },
    reexports::client::{
        Connection, QueueHandle,
        globals::GlobalList,
        protocol::{
            wl_data_device::WlDataDevice, wl_data_device_manager::DndAction, wl_data_source::WlDataSource, wl_pointer::ButtonState, wl_seat::WlSeat, wl_surface::WlSurface,
        },
    },
};

use crate::{
    app::{App, Ignore},
    parts::meter,
    shell::{Message, Shell},
    surface::Surface,
    system::hyprland,
    ui::{
        marks::Plate,
        paint::Paint,
        text::{Font, Text},
        theme::{LETTERS, RADIUS, Theme},
    },
};

/// Files that are not here so long after they were let go are not waited for any longer.
const WAITS: Duration = Duration::from_secs(6);
/// A program that has taken something says so within this time, or never.
const ANSWERS: Duration = Duration::from_secs(4);
/// A drag that goes on after it has left a program is heard of within this time.
const SILENT: Duration = Duration::from_millis(600);
/// A program that has not read what was dropped on it within this time does not want it.
const UNREAD: Duration = Duration::from_millis(1500);
/// The pointer that let something go at the edge does not go over it at once.
const RESTS: Duration = Duration::from_millis(700);
/// The program that is dragged from answers within this time.
const READS: Duration = Duration::from_millis(1500);
/// Pictures and texts that are longer stay.
const LONGEST: usize = 64 * 1024 * 1024;
const LETTERS_MOST: usize = 2 * 1024 * 1024;

/// The plate under the pointer, and how far it is from the tip.
const WIDE: f32 = 264.0;
const TALL: f32 = 60.0;
const OFF: f32 = 20.0;
/// Room for its shadow.
const ROOM: f32 = 40.0;

const TEXTS: [&str; 5] = ["text/plain;charset=utf-8", "text/plain; charset=utf-8", "UTF8_STRING", "text/plain", "STRING"];
const PICTURES: [(&str, &str); 4] = [("image/png", "png"), ("image/jpeg", "jpg"), ("image/webp", "webp"), ("image/gif", "gif")];
const FILES: &str = "text/uri-list";
/// The address and the title below it, in UTF-16.
const PAGE: &str = "text/x-moz-url";
/// The address of a tab that is dragged out of Firefox.
const TAB: &str = "text/x-moz-text-internal";
const HTML: &str = "text/html";

/// Something of a program here is held at the edge.
struct Grip {
    number: u64,
    offer: DragOffer,
    id: String,
    part: f32,
}

/// What this shell drags, for it came from another computer.
struct Held {
    load: Load,
    source: DragSource,
    plate: Surface,
    scene: Scene,
    /// Its mouse is that of another computer. Else it came back with the own one.
    guest: bool,
    /// It is dragged out of the window with the files that are sent here, and stays there if nobody takes it.
    parcel: bool,
    /// So much of its files is here.
    part: f32,
    /// The button was let go, and the programs were told so.
    let_go: Option<Instant>,
    fell: Option<Instant>,
    /// The button is up for sure, and since then nothing is dragged any more.
    up: Option<Instant>,
    /// The program under the pointer has said last that it does not take it there.
    unwanted: bool,
    number: u64,
    /// The compositor does not drag it any more.
    over: bool,
    /// A program has read it after it fell.
    read: bool,
    /// They wait until the files are here.
    asks: Vec<(String, WritePipe)>,
}

impl Held {
    /// When it is let go of. Hyprland gives the pointer to nobody before that, and not every program
    /// tells that it has taken a thing.
    fn ends(&self) -> Option<Instant> {
        if !self.parcel {
            return self.fell.map(|at| at + ANSWERS);
        }
        let up = self.up.map(|at| at + if self.read { SILENT } else { UNREAD });
        up.or(self.fell.map(|at| at + if self.read { SILENT } else { ANSWERS }))
    }
}

#[derive(Default)]
pub struct Carry {
    manager: Option<DataDeviceManagerState>,
    device: Option<DataDevice>,
    count: u64,
    grip: Option<Grip>,
    held: Option<Held>,
    /// Programs have taken these before they were here, and still wait for them.
    late: Vec<(Load, Vec<(String, WritePipe)>)>,
    rests: Option<Instant>,
}

impl Carry {
    pub fn new(globals: &GlobalList, qh: &QueueHandle<App>) -> Self {
        Self { manager: DataDeviceManagerState::bind(globals, qh).ok(), ..Self::default() }
    }

    pub fn seat(&mut self, qh: &QueueHandle<App>, seat: &WlSeat) {
        if self.device.is_none() {
            self.device = self.manager.as_ref().map(|m| m.get_data_device(qh, seat));
        }
    }

    pub fn surface_mut(&mut self, wl: &WlSurface) -> Option<&mut Surface> {
        self.held.as_mut().map(|h| &mut h.plate).filter(|p| p.is(wl))
    }

    /// Something was just let go at the edge.
    pub fn rests(&self) -> bool {
        self.rests.is_some_and(|at| at.elapsed() < RESTS)
    }

    pub fn deadline(&self) -> Option<Instant> {
        let held = self.held.as_ref()?;
        held.ends().or(held.let_go.map(|at| at + WAITS))
    }

    /// It was looked at, and goes over the edge if it is still held there.
    pub fn gripped(app: &mut App, number: u64, load: Load) {
        let Some(grip) = app.carry.grip.as_ref().filter(|g| g.number == number) else { return };
        if load == Load::default() {
            log::info!("nothing of what is dragged can go to another computer");
            return;
        }
        let (id, part) = (grip.id.clone(), grip.part);
        app.shell.ask(Request::Link { link: LinkAsk::Edge { id, part, load: Some(load) } });
    }

    /// The pointer has come with this.
    pub fn begin(app: &mut App, qh: &QueueHandle<App>, mut load: Load) {
        if !is_link(&load.link) {
            // Only pages are opened, whatever the other computer says.
            load.link.clear();
        }
        let guest = app.shell.links.guest.is_some();
        // A file of this computer that came back is here all the time.
        let part = if load.files.is_empty() || !is_carried(&load) { 1.0 } else { 0.0 };
        Self::drag(app, qh, load, guest, false, part);
    }

    /// A file that is sent here is dragged out of its window, whether it has come or not.
    pub fn haul(app: &mut App, qh: &QueueHandle<App>, id: &str) {
        let Some(told) = app.shell.parcels.borrow().get(id).cloned() else { return };
        if matches!(told.stage, Stage::Offered | Stage::Failed { .. }) {
            app.shell.ask(Request::Link { link: LinkAsk::Take { id: told.id.clone(), to: None } });
        }
        Self::drag(app, qh, crate::views::parcels::load(&told), false, true, come(&told.stage));
    }

    pub fn up(app: &mut App, number: u64) {
        if let Some(held) = app.carry.held.as_mut().filter(|h| h.number == number) {
            held.up = Some(Instant::now());
        }
    }

    /// Something is different with a file that is sent here.
    pub fn parcel(app: &mut App, qh: &QueueHandle<App>, told: &Parcel) {
        if matches!(told.stage, Stage::Failed { .. }) {
            Self::forgotten(app, &told.id);
            return;
        }
        let load = crate::views::parcels::load(told);
        let part = come(&told.stage);
        if part >= 1.0 {
            app.carry.late.retain_mut(|(late, asks)| {
                let here = late.id == told.id;
                if here {
                    for (kind, pipe) in asks.drain(..) {
                        write(pipe, bytes(&load, &kind));
                    }
                }
                !here
            });
        }
        if let Some(held) = app.carry.held.as_mut().filter(|h| h.parcel && h.load.id == told.id) {
            held.load = load;
            Self::loaded(app, qh, &told.id, part);
        }
    }

    /// A file that was sent here does not come.
    pub fn forgotten(app: &mut App, id: &str) {
        app.carry.late.retain(|(load, _)| load.id != id);
        if app.carry.held.as_ref().is_some_and(|h| h.parcel && h.part < 1.0 && h.load.id == id) {
            app.carry.forget(&mut app.renderer);
        }
    }

    fn drag(app: &mut App, qh: &QueueHandle<App>, load: Load, guest: bool, parcel: bool, part: f32) {
        app.carry.forget(&mut app.renderer);
        let kinds = kinds(&load);
        let origin = app.edges.strip_surface().or(app.screens.first().map(|s| s.wl())).cloned();
        let (Some(manager), Some(device), Some(origin)) = (&app.carry.manager, &app.carry.device, origin) else { return };
        if kinds.is_empty() {
            return;
        }
        // A file of this computer that came back is not to be moved from its place by an accident.
        let own = load.files.is_empty() || !is_carried(&load);
        let actions = if own { DndAction::Copy } else { DndAction::Copy | DndAction::Move };
        let source = manager.create_drag_and_drop_source(qh, kinds, actions);
        let wl = app.compositor.create_surface(qh);
        app.compositor_empty_input(&wl);
        source.start_drag(device, &origin, Some(&wl), 0);
        let mut plate = Surface::plain(app, qh, wl);
        // Nobody tells such a surface the scale it is seen in.
        let at = hyprland::pointer().unwrap_or_default();
        let within = |m: &&hyprland::Monitor| at[0] >= m.x as f32 && at[1] >= m.y as f32 && at[0] < m.x as f32 + m.width as f32 / m.scale && at[1] < m.y as f32 + m.height as f32 / m.scale;
        plate.scale = app.shell.hypr.monitors.iter().find(within).map_or(1.0, |m| f64::from(m.scale));
        plate.configure(((WIDE + OFF + ROOM) as u32, (TALL + OFF + ROOM) as u32));
        app.carry.count += 1;
        let number = app.carry.count;
        if parcel {
            let post = app.shell.post();
            chili_services::button::when_up(move || post(Message::Up(number)));
        }
        log::debug!("dragging {} files, a link: {}, a text: {}", load.files.len(), !load.link.is_empty(), !load.text.is_empty());
        app.carry.held = Some(Held { load, source, plate, scene: Scene::default(), guest, parcel, part, let_go: None, fell: None, up: None, unwanted: false, number, over: false, read: false, asks: Vec::new() });
    }

    /// So much of the files is here.
    pub fn loaded(app: &mut App, qh: &QueueHandle<App>, id: &str, part: f32) {
        let Some(held) = app.carry.held.as_mut().filter(|h| h.load.id == id) else { return };
        held.part = part;
        held.plate.damage_all();
        if part >= 1.0 {
            for (kind, pipe) in std::mem::take(&mut held.asks) {
                write(pipe, bytes(&held.load, &kind));
            }
            if held.let_go.is_some() {
                Self::fall(app, qh);
            }
        }
    }

    pub fn lost(app: &mut App, id: &str) {
        if app.carry.held.as_ref().is_some_and(|h| h.load.id == id) {
            app.carry.forget(&mut app.renderer);
            app.shell.ask(Request::Link { link: LinkAsk::Dropped });
            app.shell.briefs.borrow_mut().link(&app.shell, "The files did not come", "The connection was lost, or they have changed", true);
        }
    }

    /// The button was let go: `here`, or on another computer, where the hands have gone.
    pub fn let_go(app: &mut App, qh: &QueueHandle<App>, here: bool) {
        let Some(held) = &mut app.carry.held else {
            app.shell.ask(Request::Link { link: LinkAsk::Dropped });
            return;
        };
        if !here {
            // The pointer stays at the edge, and is not to follow them.
            app.carry.rests = Some(Instant::now());
            app.carry.forget(&mut app.renderer);
            return;
        }
        if held.let_go.is_none() {
            held.let_go = Some(Instant::now());
            if held.part >= 1.0 {
                Self::fall(app, qh);
            }
        }
    }

    /// Tells the compositor that the button is up, and so the program under the pointer.
    fn fall(app: &mut App, qh: &QueueHandle<App>) {
        let Some(held) = &mut app.carry.held else { return };
        if held.over {
            Self::settle(app, false);
            return;
        }
        if held.fell.is_some() {
            return;
        }
        held.fell = Some(Instant::now());
        let seat = app.seats.seats().next();
        if let Some(pointer) = app.pointers.as_ref().map(|p| p.create_virtual_pointer(seat.as_ref(), qh, Ignore)) {
            pointer.button(app.started.elapsed().as_millis() as u32, crate::ui::input::LEFT, ButtonState::Released);
            pointer.frame();
            pointer.destroy();
        }
        app.shell.ask(Request::Link { link: LinkAsk::Dropped });
    }

    /// Looks whether something is waited for too long.
    pub fn sync(app: &mut App) {
        let Some(held) = &app.carry.held else { return };
        if held.parcel {
            if held.ends().is_some_and(|at| at <= Instant::now()) {
                let taken = held.read && !held.unwanted;
                Self::settle(app, taken);
            }
        } else if held.fell.is_some_and(|at| at.elapsed() >= ANSWERS) {
            // Programs of X11 never tell.
            app.carry.forget(&mut app.renderer);
        } else if held.fell.is_none() && held.let_go.is_some_and(|at| at.elapsed() >= WAITS) {
            Self::settle(app, false);
        }
    }

    /// It has fallen, and a program has taken it or not. What nobody wanted is not lost.
    fn settle(app: &mut App, taken: bool) {
        let Some(held) = &app.carry.held else { return };
        if held.parcel {
            let id = held.load.id.clone();
            app.carry.forget(&mut app.renderer);
            app.shell.parcels.get_mut().taken(&id, taken);
            app.changed();
            return;
        }
        let load = held.load.clone();
        let late = held.part < 1.0;
        let own = !load.files.is_empty() && !is_carried(&load);
        app.carry.forget(&mut app.renderer);
        app.shell.ask(Request::Link { link: LinkAsk::Dropped });
        if taken || own {
            return;
        }
        let shell = &app.shell;
        if !load.files.is_empty() {
            if late {
                shell.briefs.borrow_mut().link(shell, "Still on the way", "It goes to the downloads", false);
            }
            shell.ask(Request::Link { link: LinkAsk::Keep { id: load.id } });
        } else if is_link(&load.link) {
            let _ = std::process::Command::new("xdg-open").arg(&load.link).spawn().map(|mut child| std::thread::spawn(move || child.wait()));
        } else if !load.text.is_empty() {
            crate::settings::copy(&load.text);
            shell.briefs.borrow_mut().link(shell, "In the clipboard", &load.title, false);
        }
    }

    fn forget(&mut self, renderer: &mut Renderer) {
        if let Some(mut held) = self.held.take() {
            held.plate.destroy(renderer);
            if held.parcel && held.part < 1.0 && !held.asks.is_empty() {
                self.late.push((held.load.clone(), std::mem::take(&mut held.asks)));
            }
            let Held { source, plate, .. } = held;
            // The compositor stops to drag it, if it still does.
            drop(source);
            plate.wl().destroy();
        }
    }

    /// It is dragged on, and has not fallen where it was seen last.
    fn goes_on(&mut self) {
        if let Some(held) = self.held.as_mut().filter(|h| h.parcel) {
            held.fell = None;
        }
    }

    fn is_own(&self, source: &WlDataSource) -> bool {
        self.held.as_ref().is_some_and(|h| h.source.inner() == source)
    }

    pub fn draw(&mut self, shell: &Shell, text: &mut Text, renderer: &mut Renderer, display: *mut c_void, qh: &QueueHandle<App>) {
        let Some(held) = self.held.as_mut().filter(|h| h.plate.ready()) else { return };
        let size = [held.plate.width as f32, held.plate.height as f32];
        held.scene.clear();
        let mut paint = Paint { scene: &mut held.scene, text, renderer, scale: held.plate.scale as f32, clip: None, origin: [0.0; 2] };
        plate(&mut paint, &shell.theme, shell.look.drift, &held.load, held.part);
        let mut passes = vec![Pass { output: Output::Screen, size, origin: [0.0; 2], clear: Some([0.0; 4]), scene: std::mem::take(&mut held.scene) }];
        if let Err(error) = held.plate.present(renderer, display, qh, &mut passes) {
            log::error!("cannot draw what is dragged: {error:#}");
        }
        if let Some(last) = passes.last_mut() {
            held.scene = std::mem::take(&mut last.scene);
        }
    }
}

/// How much of it is here.
fn come(stage: &Stage) -> f32 {
    match stage {
        Stage::Offered | Stage::Failed { .. } => 0.0,
        Stage::Coming { part } => *part,
        Stage::Here | Stage::Saved => 1.0,
    }
}

/// Its files came from another computer, and lie in the cache.
fn is_carried(load: &Load) -> bool {
    let (Ok(shelf), Some(number)) = (chili_services::link::shelf(), load.id.get(..16)) else { return false };
    let dir = shelf.join(number);
    !load.paths.is_empty() && load.paths.iter().all(|p| PathBuf::from(p).starts_with(&dir))
}

fn plate(paint: &mut Paint, theme: &Theme, drift: f32, load: &Load, part: f32) {
    let rect = [OFF, OFF, WIDE, TALL];
    Plate::default().draw(paint, theme, drift, rect);
    let square = [OFF + 11.0, OFF + 11.0, 38.0, 38.0];
    paint.rect(square, theme.pick_color(), RADIUS);
    let icon = match load.files.first() {
        Some(_) if load.paths.len() > 1 => "content_copy",
        Some(one) if one.folder => "folder",
        Some(one) if PICTURES.iter().any(|(_, end)| one.name.to_lowercase().ends_with(&format!(".{end}"))) => "image",
        Some(_) => "description",
        None if !load.link.is_empty() => "language",
        None => "text_fields",
    };
    paint.centered(icon, Font::icons(22.0), square, theme.text);
    let (x, wide) = (OFF + 60.0, WIDE - 72.0);
    let title = paint.elided(&load.title, Font::mono(LETTERS), wide);
    paint.label(&title, Font::mono(LETTERS), x, OFF + 10.0, theme.text);
    if part < 1.0 {
        meter(paint, theme, [x, OFF + 36.0, wide, 10.0], drift, part, theme.accent);
        return;
    }
    let size: u64 = load.files.iter().map(|f| f.size).sum();
    let below = match load.paths.len() {
        0 if !load.link.is_empty() => host(&load.link).to_owned(),
        0 => format!("{} letters", load.text.chars().count()),
        1 => chili_services::link::measure(size),
        count => format!("{count} things, {}", chili_services::link::measure(size)),
    };
    let below = paint.elided(&below, Font::mono(14.0), wide);
    paint.label(&below, Font::mono(14.0), x, OFF + 32.0, theme.text_dim);
}

fn host(link: &str) -> &str {
    let rest = link.split_once("://").map_or(link, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

fn is_link(text: &str) -> bool {
    (text.starts_with("https://") || text.starts_with("http://")) && !text.contains(char::is_whitespace)
}

/// What the programs may ask for.
fn kinds(load: &Load) -> Vec<&'static str> {
    let mut all = Vec::new();
    if !load.paths.is_empty() {
        all.push(FILES);
        all.extend(TEXTS);
    } else if !load.link.is_empty() {
        all.extend([FILES, PAGE, "_NETSCAPE_URL"]);
        all.extend(TEXTS);
        all.push(HTML);
    } else if !load.text.is_empty() {
        all.extend(TEXTS);
        if !load.html.is_empty() {
            all.push(HTML);
        }
    }
    all
}

fn bytes(load: &Load, kind: &str) -> Vec<u8> {
    let title = if load.title.is_empty() { &load.link } else { &load.title };
    match kind {
        FILES if load.paths.is_empty() => format!("{}\r\n", load.link).into_bytes(),
        FILES => load.paths.iter().map(|p| format!("{}\r\n", address(p))).collect::<String>().into_bytes(),
        PAGE => format!("{}\n{title}", load.link).encode_utf16().flat_map(u16::to_le_bytes).collect(),
        "_NETSCAPE_URL" => format!("{}\n{title}", load.link).into_bytes(),
        HTML if load.html.is_empty() => {
            let plain = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
            format!("<a href=\"{}\">{}</a>", plain(&load.link), plain(title)).into_bytes()
        }
        HTML => load.html.clone().into_bytes(),
        _ if !load.paths.is_empty() => load.paths.join("\n").into_bytes(),
        _ if !load.link.is_empty() => load.link.clone().into_bytes(),
        _ => load.text.clone().into_bytes(),
    }
}

fn address(path: &str) -> String {
    let mut out = String::from("file://");
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The files of a list of addresses, and the first page among them.
fn addresses(list: &str) -> (Vec<String>, String) {
    let mut link = String::new();
    let mut files = Vec::new();
    for line in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if let Some(path) = line.strip_prefix("file://") {
            // The name of this computer may stand before the path.
            if let Some(start) = path.find('/') {
                files.push(chili_services::link::decode(&path[start..]).to_string_lossy().into_owned());
            }
        } else if link.is_empty() && is_link(line) {
            link = line.to_owned();
        }
    }
    (files, link)
}

/// Some tell it in UTF-16.
fn letters(bytes: &[u8]) -> String {
    let wide = bytes.len() >= 2 && bytes.len() % 2 == 0 && bytes.iter().skip(1).step_by(2).filter(|b| **b == 0).count() * 2 > bytes.len() / 2;
    let text = if wide {
        let units: Vec<u16> = bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    };
    text.trim_start_matches('\u{feff}').trim_end_matches('\0').to_owned()
}

/// Makes a load of what a program offers; `read` gives the bytes of a kind.
fn look(mimes: &[String], mut read: impl FnMut(&str) -> Vec<u8>, picture: impl FnOnce(&[u8], &str) -> Option<String>) -> Load {
    let has = |kind: &str| mimes.iter().any(|m| m == kind);
    let mut load = Load::default();
    let (files, mut link) = if has(FILES) { addresses(&letters(&read(FILES))) } else { Default::default() };
    load.paths = files;
    if load.paths.is_empty()
        && let Some((kind, end)) = PICTURES.iter().find(|(kind, _)| has(kind))
    {
        load.paths.extend(picture(&read(kind), end));
    }
    if let Some(first) = load.paths.first() {
        load.title = PathBuf::from(first).file_name().unwrap_or_default().to_string_lossy().into_owned();
        return load;
    }
    for kind in [PAGE, TAB].into_iter().filter(|k| has(k)) {
        let told = letters(&read(kind));
        let mut lines = told.lines();
        let address = lines.next().unwrap_or_default().trim();
        if link.is_empty() && is_link(address) {
            link = address.to_owned();
            load.title = lines.next().unwrap_or_default().trim().to_owned();
        }
    }
    let text = TEXTS.iter().find(|k| has(k)).map(|k| letters(&read(k))).filter(|t| t.len() <= LETTERS_MOST).unwrap_or_default();
    if link.is_empty() && is_link(text.trim()) {
        link = text.trim().to_owned();
    }
    if link.is_empty() {
        load.text = text;
        load.title = load.text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().chars().take(80).collect();
        if load.title.is_empty() {
            return Load::default();
        }
    } else {
        if load.title.is_empty() {
            load.title = link.split_once("://").map_or(link.as_str(), |(_, rest)| rest).trim_end_matches('/').chars().take(200).collect();
        }
        load.link = link;
    }
    if has(HTML) {
        load.html = Some(letters(&read(HTML))).filter(|t| t.len() <= LETTERS_MOST).unwrap_or_default();
    }
    load
}

/// Reads until the program is ready, or takes too long.
fn drain(mut pipe: ReadPipe, until: Instant) -> Vec<u8> {
    let mut all = Vec::new();
    let mut bytes = vec![0; 64 * 1024];
    loop {
        let left = until.saturating_duration_since(Instant::now()).as_millis() as i32;
        let mut file = libc::pollfd { fd: pipe.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // SAFETY: it lives through the call, and the pipe is open.
        if left == 0 || unsafe { libc::poll(&mut file, 1, left) } <= 0 {
            return Vec::new();
        }
        match pipe.read(&mut bytes) {
            Ok(0) => return all,
            Ok(count) => all.extend_from_slice(&bytes[..count]),
            Err(error) if matches!(error.kind(), std::io::ErrorKind::Interrupted | std::io::ErrorKind::WouldBlock) => {}
            Err(_) => return Vec::new(),
        }
        if all.len() > LONGEST {
            return Vec::new();
        }
    }
}

/// A program may read slowly, or not at all.
fn write(mut pipe: WritePipe, bytes: Vec<u8>) {
    std::thread::spawn(move || {
        let _ = pipe.write_all(&bytes);
    });
}

/// A picture that is no file yet becomes one.
fn picture_file(bytes: &[u8], end: &str) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?;
    let dir = chili_services::link::shelf().ok()?.join(format!("own-{}", since.as_nanos()));
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join(format!("image.{end}"));
    std::fs::write(&path, bytes).ok()?;
    Some(path.to_string_lossy().into_owned())
}

impl DataDeviceHandler for App {
    fn enter(&mut self, conn: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64, surface: &WlSurface) {
        self.carry.goes_on();
        if !self.edges.owns(surface) || self.locker.active {
            return;
        }
        let Some(offer) = self.carry.device.as_ref().and_then(|d| d.data().drag_offer()) else { return };
        let mimes = offer.with_mime_types(<[String]>::to_vec);
        let known = |m: &&String| [FILES, PAGE, TAB].contains(&m.as_str()) || TEXTS.contains(&m.as_str()) || PICTURES.iter().any(|(kind, _)| kind == m);
        let Some(first) = mimes.iter().find(known).cloned() else { return };
        offer.accept_mime_type(offer.serial, Some(first.clone()));
        offer.set_actions(DndAction::Copy | DndAction::Move, DndAction::Copy);
        let at = hyprland::pointer().unwrap_or_default();
        let over = self.edges.strip(surface).filter(|_| self.shell.links.away.is_none()).and_then(|(id, side)| {
            let (_, rect) = crate::edges::outer(self, side)?;
            let i = usize::from(matches!(side, Side::Left | Side::Right));
            Some((id, ((at[i] - rect[i]) / rect[i + 2].max(1.0)).clamp(0.0, 1.0)))
        });
        let Some((id, part)) = over else {
            // It is let go here once it has gone over, and the compositor counts only who has read.
            if let Ok(pipe) = offer.receive(first) {
                std::thread::spawn(move || drain(pipe, Instant::now() + READS));
            }
            return;
        };
        self.carry.count += 1;
        let number = self.carry.count;
        self.carry.grip = Some(Grip { number, offer: offer.clone(), id, part });
        if let Some(held) = &self.carry.held {
            // It goes on, or back to where it came from.
            let load = held.load.clone();
            if held.part >= 1.0 || self.shell.links.guest.is_some() {
                let _ = offer.receive(first);
                Carry::gripped(self, number, load);
            }
            return;
        }
        let (post, conn) = (self.shell.post(), conn.clone());
        std::thread::spawn(move || {
            let until = Instant::now() + READS;
            let read = |kind: &str| {
                let Ok(pipe) = offer.receive(kind.to_owned()) else { return Vec::new() };
                let _ = conn.flush();
                drain(pipe, until)
            };
            post(Message::Gripped(number, Box::new(look(&mimes, read, picture_file))));
        });
    }

    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        self.carry.grip = None;
    }

    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64) {
        self.carry.goes_on();
    }

    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}

    fn drop_performed(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &WlDataDevice) {
        self.carry.rests = Some(Instant::now());
        let offer = self.carry.device.as_ref().and_then(|d| d.data().drag_offer());
        let offer = offer.or(self.carry.grip.take().map(|g| g.offer));
        if let Some(offer) = offer.filter(|o| self.edges.owns(&o.surface)) {
            offer.finish();
            offer.destroy();
        }
        self.draw(qh);
    }
}

impl DataOfferHandler for App {
    fn source_actions(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}

    fn selected_action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
}

impl DataSourceHandler for App {
    fn accept_mime(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource, kind: Option<String>) {
        if self.carry.is_own(source) {
            if let Some(held) = &mut self.carry.held {
                held.unwanted = kind.is_none();
            }
            self.carry.goes_on();
        }
    }

    fn send_request(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource, mime: String, fd: WritePipe) {
        if !self.carry.is_own(source) {
            return;
        }
        let Some(held) = &mut self.carry.held else { return };
        held.read |= held.parcel || held.fell.is_some();
        // With the own mouse nobody holds the button back until the files are here.
        if held.part < 1.0 && !held.guest {
            held.asks.push((mime, fd));
        } else {
            write(fd, bytes(&held.load, &mime));
        }
    }

    fn cancelled(&mut self, _: &Connection, qh: &QueueHandle<Self>, source: &WlDataSource) {
        if !self.carry.is_own(source) {
            return;
        }
        let Some(held) = &mut self.carry.held else { return };
        held.over = true;
        // The own mouse has let it go already.
        if held.fell.is_some() || !held.guest {
            Carry::settle(self, false);
            self.draw(qh);
        }
    }

    fn dnd_dropped(&mut self, _: &Connection, qh: &QueueHandle<Self>, source: &WlDataSource) {
        if self.carry.is_own(source) {
            Carry::settle(self, true);
            self.draw(qh);
        }
    }

    fn dnd_finished(&mut self, _: &Connection, qh: &QueueHandle<Self>, source: &WlDataSource) {
        // Hyprland says so also when the program has only looked away.
        if self.carry.is_own(source)
            && let Some(held) = &self.carry.held
            && (held.fell.is_some() || !held.guest)
        {
            if held.parcel {
                // It has fallen, or was only held over that program, and then more is heard of it.
                // Hyprland gives the pointer to nobody until one that has fallen is let go of.
                if let Some(held) = &mut self.carry.held {
                    held.fell = Some(Instant::now());
                }
                // Nothing else may move, and then nobody would look at the clock.
                self.draw(qh);
                return;
            }
            let taken = held.read;
            Carry::settle(self, taken);
        }
    }

    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(offers: &[(&str, &[u8])]) -> Load {
        let mimes: Vec<String> = offers.iter().map(|(kind, _)| (*kind).to_owned()).collect();
        let read = |kind: &str| offers.iter().find(|(k, _)| *k == kind).map(|(_, b)| b.to_vec()).unwrap_or_default();
        look(&mimes, read, |bytes, end| (!bytes.is_empty()).then(|| format!("/pictures/image.{end}")))
    }

    #[test]
    fn files_are_seen_before_anything_else() {
        let load = seen(&[(FILES, b"# list\r\nfile:///a/b%20c.txt\r\nfile://host/d\r\n"), ("text/plain", b"/a/b c.txt")]);
        assert_eq!((load.paths, load.title, load.text), (vec!["/a/b c.txt".to_owned(), "/d".into()], "b c.txt".into(), String::new()));
        assert_eq!(address("/a/b c.txt"), "file:///a/b%20c.txt");
    }

    #[test]
    fn a_picture_of_a_page_is_a_file() {
        let load = seen(&[(PAGE, &[]), ("image/png", b"png"), (FILES, b"https://a.b/c.png")]);
        assert_eq!(load.paths, ["/pictures/image.png"]);
        // Without its bytes it is at least a link.
        assert_eq!(seen(&[("image/png", b""), (FILES, b"https://a.b/c.png")]).link, "https://a.b/c.png");
    }

    #[test]
    fn a_link_keeps_its_title_and_a_tab_is_a_link() {
        let wide: Vec<u8> = "https://a.b/c\nСтраница".encode_utf16().flat_map(u16::to_le_bytes).collect();
        let load = seen(&[(PAGE, &wide), ("text/plain", b"https://a.b/c")]);
        assert_eq!((load.link.as_str(), load.title.as_str()), ("https://a.b/c", "Страница"));
        assert_eq!(bytes(&load, PAGE), wide);
        let tab = seen(&[("application/x-moz-tabbrowser-tab", b""), (TAB, b"https://a.b/c/")]);
        assert_eq!((tab.link.as_str(), tab.title.as_str()), ("https://a.b/c/", "a.b/c"));
        assert_eq!(host(&tab.link), "a.b");
        // One that only this browser knows stays.
        assert_eq!(seen(&[(TAB, b"")]), Load::default());
    }

    #[test]
    fn a_text_is_a_text() {
        let load = seen(&[("UTF8_STRING", "\n  два слова\nи ещё".as_bytes()), (HTML, b"<b>x</b>")]);
        assert_eq!((load.title.as_str(), load.html.as_str(), load.link.as_str()), ("два слова", "<b>x</b>", ""));
        assert!(kinds(&load).contains(&HTML) && !kinds(&load).contains(&FILES));
        assert_eq!(seen(&[("text/plain", b" https://a.b ")]).link, "https://a.b");
        assert_eq!(seen(&[("text/plain", b" \n")]), Load::default());
    }
}
