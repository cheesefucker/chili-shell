use crate::protocols::focus_grab::{
    hyprland_focus_grab_manager_v1::HyprlandFocusGrabManagerV1,
    hyprland_focus_grab_v1::{self, HyprlandFocusGrabV1},
};
use std::{
    ffi::c_void,
    sync::Arc,
    time::{Duration, Instant},
};

use chili_gfx::{Gpu, Renderer};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{
        client::{
            Connection, Proxy, QueueHandle,
            protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface, wl_touch},
        },
        protocols::wp::{
            cursor_shape::v1::client::{
                wp_cursor_shape_device_v1::Shape,
                wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
            },
            fractional_scale::v1::client::{
                wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
                wp_fractional_scale_v1,
            },
            tablet::zv2::client::{zwp_tablet_manager_v2::ZwpTabletManagerV2, zwp_tablet_seat_v2::ZwpTabletSeatV2},
            viewporter::client::wp_viewporter::WpViewporter,
        },
        protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
        touch::TouchHandler,
    },
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
    },
};

use smithay_client_toolkit::{
    reexports::client::protocol::{wl_buffer::WlBuffer, wl_shm},
    shm::{Shm, ShmHandler, raw::RawPool},
};

use crate::{
    screen::Screen,
    shell::{LookChange, Message, Shell},
    surface::Surface,
    system::hyprland::{self, Dress},
    ui::text::Text,
};

pub struct App {
    pub registry: RegistryState,
    pub outputs: OutputState,
    pub seats: SeatState,
    pub compositor: CompositorState,
    pub layers: LayerShell,
    pub viewporter: Option<WpViewporter>,
    idle: Option<smithay_client_toolkit::reexports::protocols::wp::idle_inhibit::zv1::client::zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1>,
    inhibitor: Option<smithay_client_toolkit::reexports::protocols::wp::idle_inhibit::zv1::client::zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1>,
    pub fractional: Option<WpFractionalScaleManagerV1>,
    /// Hyprland: a click beside the popups closes them.
    pub grabs: Option<HyprlandFocusGrabManagerV1>,
    pub captures: crate::capture::Captures,
    pub display: *mut c_void,
    pub renderer: Renderer,
    pub shm: Shm,
    /// A transparent pixel for surfaces that only hold a place.
    pub blank: WlBuffer,
    _blank_pool: RawPool,
    pub shell: Shell,
    pub text: Text,
    pub screens: Vec<Screen>,
    pub pointer: Option<wl_pointer::WlPointer>,
    shapes: Option<WpCursorShapeManagerV1>,
    /// The pointer was last over the surface that hides it.
    veiled: bool,
    pub keyboard: Option<wl_keyboard::WlKeyboard>,
    /// The surface the keys go to.
    pub keyboard_focus: Option<wl_surface::WlSurface>,
    pub modifiers: Modifiers,
    pub touch: Option<wl_touch::WlTouch>,
    /// The pens, once there is a seat.
    tablets: Option<ZwpTabletManagerV2>,
    pens: Option<ZwpTabletSeatV2>,
    pub pointers: Option<ZwlrVirtualPointerManagerV1>,
    pub presence: crate::hands::Presence,
    /// Hears when a pen is near, for the dot under it.
    pub dot: std::sync::mpsc::Sender<crate::system::dot::Under>,
    /// What was asked for last.
    pub dotted: crate::system::dot::Under,
    pub pen_near: bool,
    pub trail: crate::trail::Trail,
    /// The fingers that called the menu are still on the screen.
    pub fingers_hold: bool,
    /// A finger rests on a program that wants the right button for that.
    pub finger_rests: bool,
    /// When something of the shell was pressed for the last time.
    pub felt: Option<Instant>,
    /// The screen whose desks three fingers hold, and where they took them.
    pub swiping: Option<(String, f32)>,
    /// The finger that acts as the pointer: its number, surface and place.
    pub finger: Option<(i32, wl_surface::WlSurface, (f64, f64))>,
    /// Where the surface it is told of lies on the one it is taken for.
    finger_from: (f64, f64),
    pub started: Instant,
    pub exit: bool,
    /// The one timer that wakes the views when they asked.
    pub wake: Option<(Instant, calloop::RegistrationToken)>,
    pub qh: Option<QueueHandle<App>>,
    pub loop_handle: Option<calloop::LoopHandle<'static, App>>,
    pub locker: crate::lock::Locker,
    pub asker: crate::asker::Asker,
    pub edges: crate::edges::Edges,
    pub carry: crate::carry::Carry,
    pub board: crate::keyboard::Keyboard,
    pub idle_watch: crate::idle::Idle,
    pub serving: crate::serving::Serving,
    /// When the clock of moving things last ticked, and the degauss last stepped.
    pub look_at: Instant,
    /// When the timer went off last.
    pub woke: Option<Instant>,
    pub degauss_at: Instant,
    /// The colours were told to the other programs this many times; a newer change waits.
    pub inks: u32,
    pub dresser: Dresser,
}

/// Keeps the edges of the windows in Hyprland like those of the panels.
#[derive(Default)]
pub struct Dresser {
    /// What the windows should wear, and after which reload of the config.
    wanted: Option<(Option<Dress>, u32)>,
    /// Colours change several at a time: they are told a little later.
    due: Option<Instant>,
    dressed: bool,
    /// The windows go from edge to edge, and after which reload of the config.
    bare: Option<u32>,
    /// The pressure of the pen the programs get, and after which reload of the config.
    pressed: Option<(f64, f64, u32)>,
    /// A panel took the screen when it was looked at last.
    open: bool,
}

impl Dresser {
    fn press(&mut self, shell: &Shell) {
        let pen = &shell.config.pen;
        let wanted = (pen.light, pen.hard, shell.hypr.reloads);
        let usual = pen.light <= 0.0 && pen.hard >= 1.0;
        // The config of Hyprland has its say until something is changed here.
        let told = self.pressed.is_some_and(|p| p.0 > 0.0 || p.1 < 1.0);
        if self.pressed == Some(wanted) || std::env::var_os("CHILI_KEEP_PROGRAMS").is_some() {
            return;
        }
        self.pressed = Some(wanted);
        if !usual || told {
            hyprland::press(pen.light, pen.hard);
        }
    }

    fn update(&mut self, shell: &Shell, now: Instant) {
        let open = !shell.panels.borrow().open.is_empty();
        if open && !self.open {
            // It takes the pointer once the compositor has its new shape.
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_millis(80));
                hyprland::run(hyprland::Do::Stir);
            });
        }
        self.open = open;
        self.press(shell);
        // The windows of a tablet have nothing around them. Back on the laptop they are dressed.
        let bare = shell.tablet().then_some(shell.hypr.reloads);
        if bare != self.bare {
            hyprland::bare(bare.is_some(), bare.is_some() && self.bare.is_some());
            self.bare = bare;
            self.wanted = None;
        }
        if bare.is_some() || std::env::var_os("CHILI_KEEP_PROGRAMS").is_some() {
            return;
        }
        let theme = &shell.theme;
        let hex = |c: crate::ui::theme::Color| {
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            format!("{:02x}{:02x}{:02x}", byte(c[0]), byte(c[1]), byte(c[2]))
        };
        let width = 2;
        let dress = shell.config.frame.windows.then(|| Dress {
            lit: hex(theme.text),
            edge: hex(crate::ui::theme::mix(theme.text_dim, theme.text, 0.25)),
            width,
            corner: crate::ui::theme::CORNER as u32 - width,
        });
        let wanted = Some((dress, shell.hypr.reloads));
        if wanted != self.wanted {
            let reloaded = self.wanted.as_ref().map(|w| w.1) != Some(shell.hypr.reloads);
            if reloaded {
                hyprland::still();
            }
            self.wanted = wanted;
            self.due = Some(now + Duration::from_millis(300));
        }
        if self.due.is_some_and(|at| at <= now) {
            self.due = None;
            let dress = self.wanted.as_ref().and_then(|w| w.0.clone());
            // Its own config comes back only if the shell has changed something.
            if dress.is_some() || self.dressed {
                self.dressed = dress.is_some();
                hyprland::dress(dress);
            }
        }
    }
}

/// Remembers which surface a fractional scale belongs to.
pub struct ScaleOf(pub wl_surface::WlSurface);

impl App {
    pub fn new(
        conn: &Connection,
        globals: &smithay_client_toolkit::reexports::client::globals::GlobalList,
        qh: &QueueHandle<Self>,
        shell: Shell,
        text: Text,
    ) -> anyhow::Result<Self> {
        let display = conn.backend().display_ptr() as *mut c_void;
        let main = crate::system::gpu::main_device(conn, globals);
        log::info!("the compositor draws on device {main:?}");
        let gpu = Arc::new(Gpu::new(display, main)?);
        let mut renderer = Renderer::new(gpu)?;
        let began = std::time::Instant::now();
        renderer.warm_up()?;
        log::info!("the effects are built in {} ms", began.elapsed().as_millis());
        let shm = Shm::bind(globals, qh)?;
        let mut pool = RawPool::new(4, &shm)?;
        pool.mmap()[..4].copy_from_slice(&[0; 4]);
        let blank = pool.create_buffer(0, 1, 1, 4, wl_shm::Format::Argb8888, Ignore, qh);
        Ok(Self {
            shm,
            blank,
            _blank_pool: pool,
            shell,
            text,
            registry: RegistryState::new(globals),
            outputs: OutputState::new(globals, qh),
            seats: SeatState::new(globals, qh),
            compositor: CompositorState::bind(globals, qh)?,
            layers: LayerShell::bind(globals, qh)?,
            viewporter: globals.bind(qh, 1..=1, Ignore).ok(),
            idle: globals.bind(qh, 1..=1, Ignore).ok(),
            inhibitor: None,
            fractional: globals.bind(qh, 1..=1, Ignore).ok(),
            grabs: globals.bind(qh, 1..=1, Ignore).ok(),
            captures: crate::capture::Captures::new(globals.bind(qh, 1..=2, Ignore).ok()),
            display,
            renderer,
            screens: Vec::new(),
            pointer: None,
            shapes: globals.bind(qh, 1..=1, Ignore).ok(),
            veiled: false,
            keyboard: None,
            keyboard_focus: None,
            modifiers: Modifiers::default(),
            touch: None,
            tablets: globals.bind(qh, 1..=1, Ignore).ok(),
            pens: None,
            pointers: globals.bind(qh, 1..=2, Ignore).ok(),
            dot: {
                crate::crossing::restore();
                crate::system::dot::spawn()
            },
            dotted: crate::system::dot::Under::Arrow,
            pen_near: false,
            trail: crate::trail::Trail::new(),
            fingers_hold: false,
            finger_rests: false,
            felt: None,
            swiping: None,
            presence: Default::default(),
            finger: None,
            finger_from: (0.0, 0.0),
            started: Instant::now(),
            woke: None,
            look_at: Instant::now(),
            degauss_at: Instant::now(),
            inks: 0,
            dresser: Dresser::default(),
            exit: false,
            wake: None,
            loop_handle: None,
            qh: Some(qh.clone()),
            asker: crate::asker::Asker::new(),
            edges: Default::default(),
            carry: crate::carry::Carry::new(globals, qh),
            board: crate::keyboard::Keyboard::new(),
            idle_watch: crate::idle::Idle::new(globals.bind(qh, 1..=2, Ignore).ok()),
            serving: Default::default(),
            locker: crate::lock::Locker::new(smithay_client_toolkit::session_lock::SessionLockState::new(globals, qh)),
        })
    }

    /// A layer surface on an output.
    pub fn layer_surface(
        &self,
        qh: &QueueHandle<Self>,
        output: &wl_output::WlOutput,
        layer: Layer,
        namespace: &str,
        anchor: Anchor,
    ) -> Surface {
        let wl = self.compositor.create_surface(qh);
        let surface = self.layers.create_layer_surface(qh, wl, layer, Some(namespace), Some(output));
        surface.set_anchor(anchor);
        Surface::new(self, qh, surface)
    }

    pub fn surface_mut(&mut self, wl: &wl_surface::WlSurface) -> Option<&mut Surface> {
        if self.locker.owns(wl) {
            return self.locker.surface_mut(wl);
        }
        if self.board.owns(wl) {
            return self.board.surface_mut(wl);
        }
        if self.asker.owns(wl) {
            return self.asker.surface_mut(wl);
        }
        if self.trail.owns(wl) {
            return self.trail.surface_mut();
        }
        if self.edges.owns(wl) {
            return self.edges.surface_mut(wl);
        }
        if let Some(plate) = self.carry.surface_mut(wl) {
            return Some(plate);
        }
        self.screens.iter_mut().find_map(|s| s.surface_mut(wl))
    }

    pub fn compositor_empty_input(&self, surface: &wl_surface::WlSurface) {
        if let Ok(region) = smithay_client_toolkit::compositor::Region::new(&self.compositor) {
            surface.set_input_region(Some(region.wl_region()));
        }
    }

    /// Every screen shows it at its next frame.
    pub fn changed(&mut self) {
        for screen in &mut self.screens {
            screen.changed(&self.shell);
        }
    }

    /// Draws every surface that waits for a frame.
    pub fn draw(&mut self, qh: &QueueHandle<Self>) {
        if self.serving.dark {
            // The compositor waits for the first picture of the lock before it gives it the keys.
            self.locker.draw(&self.shell, &mut self.text, &mut self.renderer, self.display, qh);
            crate::idle::Idle::sync(self, qh);
            self.shell.tell_notes();
            self.shell.tell_plans();
            self.schedule();
            return;
        }
        {
            // What this computer has decides which parts there are.
            let shell = &mut self.shell;
            let has_gpu = shell.load.get_mut().stats.as_ref().is_none_or(|s| s.gpu.is_some());
            let panels = shell.panels.get_mut();
            panels.llama = shell.has_llama;
            panels.has_battery = shell.system.battery.is_some();
            panels.has_sink = shell.audio.sink.is_some();
            panels.has_gpu = has_gpu;
        }
        let now = Instant::now();
        self.dresser.update(&self.shell, now);
        let pen = &self.shell.config.pen;
        chili_services::hand::want(chili_services::hand::Want {
            only: pen.only,
            rest: pen.fingers,
            swipe: self.shell.config.tablet.desks && !self.locker.active,
            hold: self.shell.tablet() && (crate::hands::holds(&self.shell) || self.screens.iter().any(|s| self.shell.deserted(&s.name))),
            trail: pen.trail && self.shell.theme.motion() > 0.0 && !self.locker.active,
        });
        let dt = now.saturating_duration_since(self.degauss_at).as_secs_f32();
        self.degauss_at = now;
        if self.shell.look.degauss > 0.0 {
            self.shell.look.step(dt.min(0.1));
            for screen in &mut self.screens {
                screen.changed(&self.shell);
            }
        }
        if std::mem::take(&mut self.shell.panels.get_mut().changed) {
            self.shell.report_panels();
            for screen in &mut self.screens {
                screen.changed(&self.shell);
            }
        }
        crate::capture::Captures::sift(self);
        let passes = crate::edges::passes(self, chili_ipc::link::Side::Right);
        for screen in &mut self.screens {
            screen.passes(&self.shell, passes.as_ref() == Some(&screen.name));
        }
        for screen in &mut self.screens {
            if let Err(error) = screen.draw(
                &self.shell,
                &mut self.text,
                &mut self.renderer,
                &self.compositor,
                self.grabs.as_ref(),
                self.display,
                qh,
            ) {
                log::error!("cannot draw: {error:#}");
            }
        }
        self.locker.lend(&self.screens);
        self.locker.draw(&self.shell, &mut self.text, &mut self.renderer, self.display, qh);
        self.asker.draw(&self.shell, &mut self.text, &mut self.renderer, self.display, qh);
        crate::keyboard::Keyboard::sync(self, qh);
        crate::idle::Idle::sync(self, qh);
        crate::trail::Trail::sync(self, qh);
        self.trail.draw(&self.shell.theme, self.shell.config.pen.dot, self.shell.links.drawn.is_some(), &mut self.text, &mut self.renderer, self.display, qh);
        crate::edges::Edges::sync(self, qh);
        self.edges.draw(&self.shell, &mut self.text, &mut self.renderer, self.display, qh);
        crate::carry::Carry::sync(self);
        self.carry.draw(&self.shell, &mut self.text, &mut self.renderer, self.display, qh);
        self.point();
        self.board.draw(&self.shell, &mut self.text, &mut self.renderer, &self.compositor, self.display, qh);
        self.text.trim();
        if self.shell.memos.get_mut().forgets() {
            self.text.forget();
        }
        self.shell.tell_notes();
        self.shell.tell_plans();
        self.inhibit(qh);
        crate::capture::Captures::start(self, qh);
        // They are needed until the overview is gone, and not only until it is told to go.
        let looking = self.shell.panels.get_mut().open == "overview" || self.screens.iter().any(|s| s.looking());
        if !looking && !self.captures.busy() && !self.shell.shots.get_mut().pictures.is_empty() {
            crate::capture::Captures::clear(self);
        }
        self.schedule();
    }

    /// New pictures of windows came.
    pub fn shots_arrived(&mut self) {
        for screen in &mut self.screens {
            screen.changed(&self.shell);
        }
    }

    /// Keeps the computer awake through the first output while the shell wants it.
    fn inhibit(&mut self, qh: &QueueHandle<Self>) {
        // Hands that work on another computer are not seen here.
        let want = self.shell.awake.get() || self.shell.links.away.is_some() || self.shell.links.watcher.is_some();
        if want == self.inhibitor.is_some() {
            return;
        }
        if let Some(inhibitor) = self.inhibitor.take() {
            inhibitor.destroy();
        }
        if want
            && let (Some(idle), Some(screen)) = (&self.idle, self.screens.first())
        {
            self.inhibitor = Some(idle.create_inhibitor(screen.wl(), qh, Ignore));
        }
    }

    /// How often the clock of moving things ticks, while somebody watches it.
    fn ticking(&self) -> Option<std::time::Duration> {
        let shell = &self.shell;
        let watched = self.screens.iter().any(|s| s.watching()) || self.locker.deadline().is_some() || self.asker.asks();
        if !watched || shell.theme.motion() == 0.0 || shell.system.on_battery || self.idle_watch.resting {
            return None;
        }
        // Everything is smooth with the performance profile.
        let smooth = shell.system.profile == "performance";
        Some(std::time::Duration::from_millis(if smooth { 33 } else { 100 }))
    }

    /// The clock of moving things, when it is time.
    fn tick_look(&mut self, now: Instant) {
        let Some(every) = self.ticking() else {
            self.look_at = now;
            return;
        };
        let since = now.saturating_duration_since(self.look_at);
        // A little early is in time: the timer is not exact.
        if since + std::time::Duration::from_millis(3) < every {
            return;
        }
        let smooth = every.as_millis() < 50;
        self.shell.look.tick(since.as_secs_f32(), smooth);
        self.look_at = now;
        self.asker.wake();
        for screen in &mut self.screens {
            screen.ticked();
        }
    }

    /// Sets the timer to the nearest moment some view waits for.
    fn schedule(&mut self) {
        let look = self.ticking().map(|every| self.look_at + every);
        let degauss = (self.shell.look.degauss > 0.0).then(|| Instant::now() + std::time::Duration::from_millis(16));
        let dark = self.serving.dark;
        // What is only seen waits until the screens are on.
        let seen = self
            .screens
            .iter()
            .filter_map(|s| s.deadline())
            .chain(self.locker.deadline())
            .chain(self.board.deadline())
            .chain(self.shell.briefs.borrow().deadline())
            .chain(self.shell.parcels.borrow().deadline())
            .chain(self.shell.panels.borrow().silent_at())
            .chain(self.dresser.due)
            .chain(self.trail.deadline())
            .chain(self.edges.deadline())
            .chain(self.carry.deadline())
            .chain(self.captures.deadline())
            .chain(look)
            .chain(degauss)
            .filter(|_| !dark);
        let next = seen
            .chain(self.shell.agenda.borrow().deadline())
            .chain(self.shell.timers.borrow().deadline())
            .min()
            // What waits for a frame stays due as long as the output gives none, as when it is off.
            .map(|at| self.woke.map_or(at, |woke| at.max(woke + Duration::from_millis(8))));
        if self.wake.as_ref().map(|w| w.0) == next {
            return;
        }
        // One that is due comes at once, and plans the next one itself.
        if self.wake.as_ref().is_some_and(|w| w.0 <= Instant::now()) {
            return;
        }
        let Some(handle) = self.loop_handle.clone() else {
            return;
        };
        if let Some((_, token)) = self.wake.take() {
            handle.remove(token);
        }
        let Some(at) = next else {
            return;
        };
        let token = handle.insert_source(calloop::timer::Timer::from_deadline(at), |_, _, app| {
            app.wake = None;
            let now = Instant::now();
            app.woke = Some(now);
            let briefs = app.shell.briefs.borrow().deadline().into_iter().chain(app.shell.parcels.borrow().deadline()).any(|at| at <= now);
            for screen in &mut app.screens {
                screen.wake(now);
                if briefs {
                    screen.changed(&app.shell);
                }
            }
            app.shell.panels.get_mut().listen(now);
            app.remind();
            app.locker.wake();
            app.board.tick(&app.shell, now);
            app.tick_look(now);
            if let Some(qh) = app.qh.clone() {
                app.draw(&qh);
            }
            calloop::timer::TimeoutAction::Drop
        });
        if let Ok(token) = token {
            self.wake = Some((at, token));
        }
    }

    /// Tells about the events that are near and the timers that are over.
    fn remind(&mut self) {
        use crate::system::{agenda, notifications::{DONE, Note, OPEN, Told}, plans::Kind};
        let shell = &self.shell;
        let post = shell.post();
        let now = jiff::Timestamp::now();
        for event in shell.agenda.borrow_mut().due(now.as_second()) {
            let minutes = (event.start - now.as_second() + 30).div_euclid(60);
            let when = if minutes > 0 { format!("In {minutes} min") } else { "Now".to_owned() };
            let told: Vec<String> = [when, agenda::hours(&event), event.place.lines().next().unwrap_or_default().to_owned()].into_iter().filter(|t| !t.is_empty()).collect();
            let join = event.call.map(|link| (format!("{OPEN}{link}"), "Join".to_owned()));
            let note = Note::own("Calendar", "x-office-calendar", event.title, told.join(" \u{b7} "), join.into_iter().collect(), 60);
            post(Message::Notes(Told::Note(Box::new(note))));
        }
        let bells = shell.agenda.borrow_mut().bells(now.as_second());
        for bell in bells {
            let event = bell.event;
            let Some(plan) = &event.plan else { continue };
            let words = [agenda::when(&event, now.as_second()), event.place.clone()];
            let told: Vec<String> = words.into_iter().filter(|t| !t.is_empty()).collect();
            let done = (plan.kind == Kind::Todo).then(|| (format!("{DONE}{}", plan.id), "Done".to_owned()));
            let mut note = Note::own("Calendar", "x-office-calendar", event.title.clone(), told.join(" \u{b7} "), done.into_iter().collect(), 60);
            note.bell = bell.key;
            post(Message::Notes(Told::Note(Box::new(note))));
        }
        let over = shell.timers.borrow_mut().due(now.as_millisecond());
        for (id, seconds) in over {
            let (name, loud) = {
                let dash = &shell.panels.borrow().dash;
                (dash.setting(&id, "name"), dash.setting(&id, "sound") != "false")
            };
            if loud {
                let _ = shell.sound.send(crate::system::audio::Ask::Chime);
            }
            let title = if name.is_empty() { "Time is up".to_owned() } else { name };
            let note = Note::own("Timer", "alarm-clock", title, format!("{} are over", crate::parts::timer::span(seconds)), Vec::new(), 60);
            post(Message::Notes(Told::Note(Box::new(note))));
        }
    }

    pub fn message(&mut self, message: Message, qh: &QueueHandle<Self>) {
        match message {
            Message::Event(event) => self.event(*event),
            Message::Guess(crate::keyboard::Told::Word { count, word }) => self.board.guessed(count, word),
            Message::Guess(crate::keyboard::Told::Note(text, good)) => {
                let shell = &self.shell;
                shell.briefs.borrow_mut().model(shell, &text, good);
            }
            Message::Gripped(number, load) => crate::carry::Carry::gripped(self, number, *load),
            Message::Up(number) => crate::carry::Carry::up(self, number),
            Message::Haul(id) => {
                if let Some(qh) = self.qh.clone() {
                    crate::carry::Carry::haul(self, &qh, &id);
                }
            }
            Message::Apps(list) => self.shell.apps.get_mut().list = list,
            Message::Wallpaper(screen, path, picture) => {
                if let Some(name) = screen.strip_prefix("lock:") {
                    self.locker.wallpaper_arrived(&mut self.renderer, name, path, picture);
                } else if let Some(one) = self.screens.iter_mut().find(|one| one.name == screen) {
                    one.wallpaper_arrived(&mut self.renderer, path, picture);
                }
                self.text.trim();
            }
            Message::Layers(screen, path, layers) => {
                if let Some(one) = self.screens.iter_mut().find(|one| one.name == screen) {
                    one.layers_arrived(&mut self.renderer, path, *layers);
                }
            }
            Message::Audio(audio) => {
                if audio != self.shell.audio {
                    self.shell.audio = audio;
                    for screen in &mut self.screens {
                        screen.changed(&self.shell);
                    }
                }
            }
            Message::Auth(outcome, finger) => {
                let opens = self.shell.auth.get_mut().answered(outcome, finger);
                if opens && self.shell.greeter.is_some() {
                    // The session starts once the login screen and its compositor are gone.
                    log::info!("logged in");
                    let (post, goes) = (self.shell.post(), self.locker.close());
                    std::thread::spawn(move || {
                        std::thread::sleep(goes + Duration::from_millis(40));
                        post(Message::Quit);
                    });
                } else if opens && self.locker.active {
                    if self.serving.on() {
                        self.shell.ask(chili_ipc::Request::Server { server: chili_ipc::Switch::Off });
                    }
                    if let Some(goes) = self.locker.open() {
                        let post = self.shell.post();
                        std::thread::spawn(move || {
                            std::thread::sleep(goes);
                            post(Message::Opened);
                        });
                    }
                } else if finger && self.locker.active && !opens {
                    self.shell.auth.get_mut().finger();
                }
                self.locker.changed();
            }
            Message::Tray(told) => {
                match told {
                    crate::system::tray::Told::Items(items) => self.shell.tray = items,
                    crate::system::tray::Told::Menu(key, entries) => {
                        self.shell.tray_menu.get_mut().entries = Some((key, entries));
                    }
                }
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::Polkit(told) => {
                if let Some(qh) = self.qh.clone() {
                    crate::asker::Asker::told(self, &qh, told);
                }
            }
            Message::Llama(value) => {
                self.shell.llama.get_mut().receive(value);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::Look(change) => {
                let theme = &mut self.shell.theme;
                let tube = theme.saved.tube;
                match change {
                    LookChange::Next => theme.pick((tube + 1) % crate::ui::theme::TUBES.len()),
                    LookChange::Pick(index) => theme.pick(index),
                    LookChange::Effects => {
                        theme.toggle();
                        self.shell.look.shake(0.5);
                    }
                    LookChange::Strength(name, percent) => theme.strengthen(name, percent),
                }
                if self.shell.theme.saved.tube != tube {
                    self.shell.look.shake(1.0);
                    self.ink();
                }
                self.degauss_at = Instant::now();
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::Hand(told, pointer) => {
                self.hand(qh, told, pointer);
                return;
            }
            Message::Click(screen, at) => {
                self.right_click(qh, &screen, at);
                return;
            }
            Message::Opened => crate::lock::Locker::opened(self),
            Message::Quit => self.exit = true,
            Message::Health(output) => self.shell.health.get_mut().read(&output),
            Message::Mended(code, lines) => {
                let shell = &self.shell;
                shell.health.borrow_mut().finish(shell, code, &lines);
            }
            Message::Inks(count) => {
                // A shell under test leaves the colours of the programs alone.
                if std::env::var_os("CHILI_KEEP_PROGRAMS").is_some() {
                    log::info!("the colours of the programs are kept");
                } else if count == self.inks {
                    let colours = self.shell.theme.colors().map(|c| {
                        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                        format!("{:02x}{:02x}{:02x}", byte(c[0]), byte(c[1]), byte(c[2]))
                    });
                    self.shell.ask(chili_ipc::Request::Tube { colours });
                }
            }
            Message::Measure => {
                self.shell.load.get_mut().measure();
                self.shell.ask(chili_ipc::Request::Stats);
            }
            Message::Players(all) => {
                self.shell.players.get_mut().set(all);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::Art(address, picture) => {
                let texture = picture.and_then(|p| {
                    let texture = self.renderer.texture(p.width, p.height, chili_gfx::renderer::FORMAT, false).ok()?;
                    self.renderer.write(texture, [0, 0, p.width, p.height], &p.pixels).ok()?;
                    Some(texture)
                });
                self.shell.covers.get_mut().insert(address, texture);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::Vision(told) => {
                crate::system::vision::told(&mut self.shell, told);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::Map(want, picture) => {
                let texture = picture.and_then(|p| {
                    let texture = self.renderer.texture(p.width, p.height, chili_gfx::renderer::FORMAT, false).ok()?;
                    self.renderer.write(texture, [0, 0, p.width, p.height], &p.pixels).ok()?;
                    Some(texture)
                });
                if let Some(old) = self.shell.maps.get_mut().arrived(want, texture) {
                    self.renderer.remove(old);
                }
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::Place(id, place, point) => {
                crate::system::map::placed(&mut self.shell, &id, place, point);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::Pasted(text) => {
                let panels = self.shell.panels.get_mut();
                if std::mem::take(&mut panels.awaits) {
                    panels.pasted = Some(text);
                } else {
                    self.shell.memos.get_mut().arrived(text);
                }
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::Unlocked(told) => {
                self.shell.memos.get_mut().unlocked(told);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::Picture(widget, shown) => {
                self.shell.pictures.get_mut().insert(widget, shown);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::Agenda(found) => {
                self.shell.agenda.get_mut().found(found);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::Rates(pairs, quotes) => {
                self.shell.rates.get_mut().told(&pairs, quotes);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::Weather(city, report) => {
                self.shell.weather.get_mut().told(&city, report);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::Notes(mut told) => {
                if let crate::system::notifications::Told::Note(note) = &mut told {
                    // Another computer may not have the program.
                    note.icon = crate::views::toasts::icon(&self.shell, note);
                }
                self.shell.notes.get_mut().told(told);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::Icon(name, px, picture) => {
                self.shell
                    .icons
                    .get_mut()
                    .arrived(&mut self.renderer, name, px, picture);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::System(system) => {
                self.shell.system = *system;
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            Message::Hypr(hypr) => {
                self.shell.hypr = *hypr;
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
        }
        self.draw(qh);
    }

    /// Tells the new colours to the other programs, a little later: somebody who looks through the
    /// phosphors or the wallpapers does not repaint everything at each.
    fn ink(&mut self) {
        self.inks += 1;
        let (post, count) = (self.shell.post(), self.inks);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            post(Message::Inks(count));
        });
    }

    /// About the other computers.
    fn linked(&mut self, event: chili_ipc::link::LinkEvent) {
        use chili_ipc::link::{Act, LinkAsk, LinkEvent, Told};
        if let Some(qh) = self.qh.clone() {
            use crate::carry::Carry;
            match event {
                LinkEvent::Enter { side, part, load } => {
                    if let Some(at) = crate::edges::Edges::enter(self, side, part) {
                        crate::crossing::Crossing::enter(self, &qh, at);
                    }
                    if let Some(load) = load {
                        Carry::begin(self, &qh, load);
                    }
                    return;
                }
                LinkEvent::Loaded { id, part } => return Carry::loaded(self, &qh, &id, part),
                LinkEvent::Lost { id } => return Carry::lost(self, &id),
                LinkEvent::Parcel { parcel } => {
                    Carry::parcel(self, &qh, &parcel);
                    if let Some(id) = self.shell.parcels.get_mut().told(parcel) {
                        self.shell.ask(chili_ipc::Request::Link { link: LinkAsk::Release { id } });
                    }
                    return;
                }
                LinkEvent::Forgotten { id } => {
                    Carry::forgotten(self, &id);
                    self.shell.parcels.get_mut().forgotten(&id);
                    return;
                }
                LinkEvent::Drop { here } => return Carry::let_go(self, &qh, here),
                _ => {}
            }
        }
        let shell = &mut self.shell;
        match event {
            LinkEvent::Enter { .. } | LinkEvent::Loaded { .. } | LinkEvent::Lost { .. } | LinkEvent::Drop { .. } | LinkEvent::Parcel { .. } | LinkEvent::Forgotten { .. } => {}
            LinkEvent::Links { links } => {
                let shares = |m: &chili_ipc::link::Machine| m.paired && m.online && m.rights.notes;
                let plans = |m: &chili_ipc::link::Machine| m.paired && m.online && m.rights.plans;
                let hears = |m: &chili_ipc::link::Machine| m.paired && m.online && m.rights.notices;
                let old = std::mem::replace(&mut shell.links, links);
                let mates = |m: &chili_ipc::link::Machine| m.paired && m.rights.notices && !m.phone;
                let machines = &shell.links.machines;
                shell.notes.get_mut().forget(|mate| !machines.iter().any(|m| m.id == mate.id && mates(m)));
                for machine in machines.iter().filter(|m| hears(m)) {
                    // What was closed while it was away is not kept there.
                    if !old.machines.iter().any(|o| o.id == machine.id && hears(o)) {
                        shell.notes.borrow().tell_living(Some(machine.id.clone()));
                    }
                }
                for machine in shell.links.machines.iter().filter(|m| plans(m)) {
                    if !old.machines.iter().any(|o| o.id == machine.id && plans(o)) {
                        let (all, keys) = {
                            let agenda = shell.agenda.borrow();
                            (agenda.plans.all(), agenda.plans.closed())
                        };
                        for plans in [all, Vec::new()] {
                            shell.ask(chili_ipc::Request::Link { link: LinkAsk::Plans { id: Some(machine.id.clone()), plans } });
                        }
                        if !keys.is_empty() {
                            shell.ask(chili_ipc::Request::Link { link: LinkAsk::Seen { id: Some(machine.id.clone()), keys } });
                        }
                    }
                }
                // Whoever has just come hears of everything.
                for machine in shell.links.machines.iter().filter(|m| shares(m)) {
                    if !old.machines.iter().any(|o| o.id == machine.id && shares(o)) {
                        let notes = shell.memos.borrow().all();
                        // It may have been here all the time, and only its notes were not wanted.
                        for notes in [notes, Vec::new()] {
                            shell.ask(chili_ipc::Request::Link { link: LinkAsk::Notes { id: Some(machine.id.clone()), notes } });
                        }
                    }
                }
            }
            LinkEvent::Plans { plans } => {
                shell.agenda.get_mut().plan(|all| all.receive(plans));
                shell.tell_plans();
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            LinkEvent::Read { id, number, data } => crate::system::vision::asked(shell, id, number, data),
            LinkEvent::Found { id, found } => {
                crate::system::vision::found(shell, &id, found);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            LinkEvent::Seen { keys } => {
                shell.agenda.get_mut().plans.seen(&keys);
                shell.notes.get_mut().seen(&keys);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            LinkEvent::Notes { notes } => {
                shell.memos.get_mut().receive(notes);
                shell.tell_notes();
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            LinkEvent::Notice { id, name, notice } => {
                shell.notes.get_mut().mate(id, name, notice);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            LinkEvent::Living { id, living } => {
                shell.notes.get_mut().living(&id, &living);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            LinkEvent::Deed { mark, done } => {
                shell.notes.get_mut().done(mark, done);
                for screen in &mut self.screens {
                    screen.changed(&self.shell);
                }
            }
            LinkEvent::Asked => {
                let battery = shell.system.battery.as_ref();
                let players = shell.players.borrow();
                let player = players.active();
                let told = Told {
                    battery: battery.map(|b| b.percent.min(100) as u8),
                    charging: battery.is_some_and(|b| b.charging),
                    title: player.map(|p| p.title.clone()).unwrap_or_default(),
                    artist: player.map(|p| p.artist.clone()).unwrap_or_default(),
                    playing: player.is_some_and(|p| p.playing),
                };
                drop(players);
                shell.ask(chili_ipc::Request::Link { link: LinkAsk::Tell { told } });
            }
            LinkEvent::Knock => crate::views::found::start(shell, &crate::views::found::Act::Settings("devices".into())),
            LinkEvent::Keys { keys } => {
                for key in keys {
                    shell.ask(chili_ipc::Request::Key(key));
                }
            }
            LinkEvent::Player { act } => {
                let bus = shell.players.borrow().active().map(|p| p.bus.clone());
                if let Some(bus) = bus {
                    let _ = match act {
                        Act::Next => shell.music.send(crate::system::mpris::Ask::Next(bus)),
                        Act::Previous => shell.music.send(crate::system::mpris::Ask::Previous(bus)),
                        _ => shell.music.send(crate::system::mpris::Ask::Toggle(bus)),
                    };
                }
            }
            LinkEvent::Said { title, detail, wrong } => shell.briefs.borrow_mut().link(shell, &title, &detail, wrong),
        }
    }

    fn event(&mut self, event: chili_ipc::Event<chili_services::config::Config>) {
        use chili_ipc::Event;
        match event {
            Event::State(state) => {
                if (&state.scheme, state.scheme_count) != (&self.shell.state.scheme, self.shell.state.scheme_count) {
                    let before = self.shell.theme.colors();
                    self.shell.theme.read_scheme(state.scheme.as_deref());
                    if self.shell.theme.colors() != before {
                        self.ink();
                    }
                }
                crate::serving::Serving::sync(self, state.server);
                let tablet = self.shell.tablet();
                if state.keyboard_visible != self.shell.state.keyboard_visible {
                    hyprland::look_again();
                }
                self.shell.state = state;
                // The shade, the launcher and the popups belong to their own modes.
                if self.shell.tablet() != tablet {
                    let panels = self.shell.panels.get_mut();
                    panels.release();
                    if matches!(panels.open.as_str(), "shade" | "notes" | "board" | "launcher" | "ring") || !panels.parts.is_empty() {
                        panels.clear();
                    }
                }
            }
            Event::Config { config } => {
                self.shell.config = config;
                self.board.configured(&self.shell);
            }
            Event::Error { message } => {
                log::warn!("{message}");
                let shell = &self.shell;
                shell.briefs.borrow_mut().error(shell, &message);
            }
            Event::Stats(stats) => {
                self.shell.load.get_mut().take(stats);
            }
            Event::Link(event) => self.linked(event),
            Event::Results { kind, text, items } => {
                self.shell.answers.insert(kind, (text, items));
            }
            Event::Pull { panel, amount, swipe, at } => {
                let name = serde_json::to_value(panel).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
                let screen = self.shell.focused_screen();
                let tablet = self.shell.tablet();
                self.shell.panels.get_mut().pull(&name, amount, swipe, at, &screen, tablet);
                self.shell.report_panels();
            }
            Event::Drop { speed, swipe, .. } => {
                let screen = self.shell.focused_screen();
                let tablet = self.shell.tablet();
                self.shell.panels.get_mut().drop_swipe(speed, swipe, &screen, tablet);
                self.shell.report_panels();
            }
            Event::Panel { panel, action } => {
                let name = serde_json::to_value(panel)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default();
                let screen = self.shell.focused_screen();
                let tablet = self.shell.tablet();
                let panels = self.shell.panels.get_mut();
                match action {
                    chili_ipc::Visibility::Toggle => panels.toggle(&name, &screen, tablet),
                    chili_ipc::Visibility::Show => panels.show(&name, &screen, tablet),
                    chili_ipc::Visibility::Hide => panels.close(),
                }
                self.shell.report_panels();
            }
            Event::Defaults { openers, programs } => {
                self.shell.openers = openers;
                self.shell.programs = programs;
            }
            Event::Screenshot { area } => {
                self.shell.panels.get_mut().close();
                crate::system::tools::screenshot(area, self.shell.focused_screen());
            }
            Event::Plan { from } => crate::system::vision::take(&self.shell, from),
            Event::Lock { locked } => {
                if let Some(qh) = self.qh.clone() {
                    if locked {
                        crate::lock::Locker::start(self, &qh);
                    } else {
                        crate::lock::Locker::unlock(self);
                    }
                }
            }
        }
        self.locker.changed();
        self.asker.wake();
        for screen in &mut self.screens {
            screen.changed(&self.shell);
        }
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        factor: i32,
    ) {
        let fractional = self.fractional.is_some();
        if let Some(s) = self.surface_mut(surface)
            && !fractional
        {
            s.scale = factor as f64;
            s.damage_all();
        }
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }

    fn frame(&mut self, _: &Connection, qh: &QueueHandle<Self>, surface: &wl_surface::WlSurface, _: u32) {
        if let Some(s) = self.surface_mut(surface) {
            s.waiting = false;
        }
        self.draw(qh);
    }

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        let name = self
            .outputs
            .info(&output)
            .and_then(|i| i.name)
            .unwrap_or_default();
        log::info!("screen {name}");
        // Before the login there is nothing but the lock.
        if self.shell.greeter.is_none() {
            let mut screen = Screen::new(self, qh, output.clone(), name);
            screen.changed(&self.shell);
            self.screens.push(screen);
        }
        crate::lock::Locker::cover(self, qh, &output);
        crate::serving::Serving::arrived(self, qh);
    }

    /// Hyprland has no event for a screen that was turned.
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        crate::system::hyprland::look_again();
    }

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        crate::lock::Locker::uncover(self, &output);
        if let Some(index) = self.screens.iter().position(|s| s.output == output) {
            let mut screen = self.screens.remove(index);
            screen.destroy(&mut self.renderer);
        }
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        for screen in &mut self.screens {
            screen.closed(layer, &mut self.renderer);
        }
        if self.trail.owns(layer.wl_surface()) {
            self.trail.close(&mut self.renderer);
        }
        self.edges.closed(layer.wl_surface(), &mut self.renderer);
        self.serving.closed(layer.wl_surface());
    }

    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        if self.serving.owns(layer.wl_surface()) {
            crate::serving::Serving::configure(self);
        } else if self.locker.owns(layer.wl_surface()) {
            self.locker.configure(layer.wl_surface(), configure.new_size);
        } else if self.asker.owns(layer.wl_surface()) {
            self.asker.configure(layer.wl_surface(), configure.new_size);
        } else if self.board.owns(layer.wl_surface()) {
            self.board.configure(layer.wl_surface(), configure.new_size);
        } else if self.edges.owns(layer.wl_surface()) {
            crate::edges::Edges::configure(self, layer.wl_surface(), configure.new_size);
        } else if self.trail.owns(layer.wl_surface()) {
            if let Some(surface) = self.trail.surface_mut() {
                surface.configure(configure.new_size);
            }
        } else if let Some(screen) = self
            .screens
            .iter_mut()
            .find(|s| s.owns(layer.wl_surface()))
        {
            screen.configure(layer.wl_surface(), configure.new_size, &self.blank);
        }
        self.draw(qh);
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        log::debug!("seat has {capability:?}");
        self.carry.seat(qh, &seat);
        if self.pens.is_none() {
            self.pens = self.tablets.as_ref().map(|t| t.get_tablet_seat(&seat, qh, crate::pen::Tablets));
        }
        if capability == Capability::Pointer && self.pointer.is_none() {
            self.pointer = self
                .seats
                .get_pointer(qh, &seat)
                .inspect_err(|error| log::warn!("no pointer: {error}"))
                .ok();
        }
        if capability == Capability::Touch && self.touch.is_none() {
            self.touch = self.seats.get_touch(qh, &seat).ok();
        }
        if capability == Capability::Keyboard
            && self.keyboard.is_none()
            && let Some(handle) = self.loop_handle.clone()
        {
            self.keyboard = self
                .seats
                .get_keyboard_with_repeat(
                    qh,
                    &seat,
                    None,
                    handle,
                    Box::new(|app, _, event| app.key(event)),
                )
                .inspect_err(|error| log::warn!("no keyboard: {error}"))
                .ok();
        }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer
            && let Some(pointer) = self.pointer.take()
        {
            pointer.release();
        }
        if capability == Capability::Touch
            && let Some(touch) = self.touch.take()
        {
            touch.release();
        }
        if capability == Capability::Keyboard
            && let Some(keyboard) = self.keyboard.take()
        {
            keyboard.release();
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl App {
    /// A key went down or repeats: it goes to the screen that has the keyboard.
    fn key(&mut self, event: KeyEvent) {
        if crate::serving::Serving::key(self) {
            return;
        }
        let Some(focus) = self.keyboard_focus.clone() else {
            return;
        };
        let key = crate::ui::input::Key {
            sym: event.keysym,
            text: event.utf8.filter(|t| t.chars().all(|c| !c.is_control())),
            ctrl: self.modifiers.ctrl,
            shift: self.modifiers.shift,
            alt: self.modifiers.alt,
        };
        if self.locker.owns(&focus) {
            self.locker.key(&self.shell, &focus, &key);
        }
        if self.asker.owns(&focus) {
            self.asker.key(&self.shell, &key);
        }
        for screen in &mut self.screens {
            if screen.owns(&focus) {
                screen.key(&self.shell, &key);
            }
        }
        if let Some(qh) = self.qh.clone() {
            self.draw(&qh);
        }
    }
}

impl KeyboardHandler for App {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        surface: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        log::debug!("keyboard enters {}", surface.id());
        self.keyboard_focus = Some(surface.clone());
    }

    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        surface: &wl_surface::WlSurface,
        _: u32,
    ) {
        log::debug!("keyboard leaves {}", surface.id());
        if self.keyboard_focus.as_ref() == Some(surface) {
            self.keyboard_focus = None;
        }
    }

    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key(event);
    }

    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key(event);
    }

    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }

    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        modifiers: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.modifiers = modifiers;
    }
}

impl PointerHandler for App {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        pointer: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            if let PointerEventKind::Enter { serial } = event.kind {
                if self.edges.crossing.veils(&event.surface) {
                    pointer.set_cursor(serial, None, 0, 0);
                    self.veiled = true;
                } else if std::mem::take(&mut self.veiled)
                    && let Some(shapes) = &self.shapes
                {
                    // Nobody else gives the pointer its look back over the surfaces of the shell.
                    let shape = shapes.get_pointer(pointer, qh, Ignore);
                    shape.set_shape(serial, Shape::Default);
                    shape.destroy();
                }
            }
        }
        self.route_pointer(events);
        self.draw(qh);
    }
}

impl App {
    /// Pointer events to whatever surface they are on: those of the touches as well.
    pub fn route_pointer(&mut self, events: &[PointerEvent]) {
        if events.iter().any(|e| matches!(e.kind, PointerEventKind::Press { .. })) {
            self.felt = Some(Instant::now());
        }
        for event in events {
            if self.locker.owns(&event.surface) {
                self.locker.pointer(&self.shell, event);
                if self.finger.is_none() {
                    crate::edges::Edges::knock(self, event);
                }
                continue;
            }
            if self.asker.owns(&event.surface) {
                self.asker.pointer(&self.shell, event);
                let whole = self.screens.iter().find(|s| self.asker.on(&s.name).is_some_and(|a| a.is(&event.surface)));
                if let Some(screen) = whole {
                    self.edges.brush(&screen.name, screen.size(), event, self.finger.is_some() || self.carry.rests());
                }
                continue;
            }
            if self.board.owns(&event.surface) {
                self.board.pointer(&self.shell, event);
                continue;
            }
            if self.edges.owns(&event.surface) {
                self.edges.pointer(event, self.finger.is_some() || self.carry.rests());
                continue;
            }
            for screen in &mut self.screens {
                screen.pointer(&self.shell, event);
            }
            if let Some(screen) = self.screens.iter().find(|s| s.front() == &event.surface) {
                self.edges.brush(&screen.name, screen.size(), event, self.finger.is_some() || self.carry.rests());
            }
        }
    }

    /// A touch as the left button: only the newest finger is followed.
    fn touch_events(&mut self, qh: &QueueHandle<Self>, surface: wl_surface::WlSurface, position: (f64, f64), kinds: Vec<PointerEventKind>) {
        let events: Vec<PointerEvent> = kinds
            .into_iter()
            .map(|kind| PointerEvent { surface: surface.clone(), position, kind })
            .collect();
        self.route_pointer(&events);
        self.draw(qh);
    }

    pub fn finger_down(&mut self, qh: &QueueHandle<Self>, surface: wl_surface::WlSurface, id: i32, position: (f64, f64), time: u32, serial: u32) {
        // Two thumbs type one after the other: the first key is done when the second is touched.
        if let Some((_, old, at)) = self.finger.take()
            && old == surface
            && (self.board.owns(&old) || self.asker.owns(&old) || self.locker.owns(&old))
        {
            self.touch_events(qh, old, at, vec![PointerEventKind::Release { time, button: crate::ui::input::LEFT, serial }]);
        }
        self.finger = Some((id, surface.clone(), position));
        let kinds = vec![
            PointerEventKind::Enter { serial },
            PointerEventKind::Motion { time },
            PointerEventKind::Press { time, button: crate::ui::input::LEFT, serial },
        ];
        self.touch_events(qh, surface, position, kinds);
    }

    pub fn finger_moved(&mut self, qh: &QueueHandle<Self>, id: i32, position: (f64, f64), time: u32) {
        let Some(finger) = self.finger.as_mut().filter(|f| f.0 == id) else {
            return;
        };
        finger.2 = position;
        let surface = finger.1.clone();
        self.touch_events(qh, surface, position, vec![PointerEventKind::Motion { time }]);
    }

    pub fn finger_up(&mut self, qh: &QueueHandle<Self>, id: i32, time: u32, serial: u32) {
        let Some((_, surface, position)) = self.finger.take_if(|f| f.0 == id) else {
            return;
        };
        let kinds = vec![
            PointerEventKind::Release { time, button: crate::ui::input::LEFT, serial },
            PointerEventKind::Leave { serial },
        ];
        self.touch_events(qh, surface, position, kinds);
    }
}

impl TouchHandler for App {
    fn down(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        serial: u32,
        time: u32,
        surface: wl_surface::WlSurface,
        id: i32,
        position: (f64, f64),
    ) {
        // The way for the mouse lies over the bar, and is not there for a finger.
        let under = self.edges.under(&self.screens, &surface);
        let (surface, from) = under.unwrap_or((surface, (0.0, 0.0)));
        self.finger_from = from;
        self.finger_down(qh, surface, id, (position.0 + from.0, position.1 + from.1), time, serial);
    }

    fn up(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_touch::WlTouch, serial: u32, time: u32, id: i32) {
        self.finger_up(qh, id, time, serial);
    }

    fn motion(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        time: u32,
        id: i32,
        position: (f64, f64),
    ) {
        let from = self.finger_from;
        self.finger_moved(qh, id, (position.0 + from.0, position.1 + from.1), time);
    }

    fn shape(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_touch::WlTouch, _: i32, _: f64, _: f64) {}

    fn orientation(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_touch::WlTouch, _: i32, _: f64) {}

    fn cancel(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_touch::WlTouch) {
        if let Some((_, surface, position)) = self.finger.take() {
            let kinds = vec![
                PointerEventKind::Release { time: 0, button: crate::ui::input::LEFT, serial: 0 },
                PointerEventKind::Leave { serial: 0 },
            ];
            self.touch_events(qh, surface, position, kinds);
        }
    }
}

impl smithay_client_toolkit::dispatch2::Dispatch2<wp_fractional_scale_v1::WpFractionalScaleV1, App>
    for ScaleOf
{
    fn event(
        &self,
        state: &mut App,
        _: &wp_fractional_scale_v1::WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && let Some(surface) = state.surface_mut(&self.0)
        {
            surface.scale = scale as f64 / 120.0;
            surface.damage_all();
        }
    }
}

/// For objects whose events nobody needs.
/// The focus grab of a screen.
pub struct Grab;

impl smithay_client_toolkit::dispatch2::Dispatch2<HyprlandFocusGrabV1, App> for Grab {
    fn event(
        &self,
        app: &mut App,
        _: &HyprlandFocusGrabV1,
        event: hyprland_focus_grab_v1::Event,
        _: &Connection,
        qh: &QueueHandle<App>,
    ) {
        // Its only event: the grab was cleared by a click elsewhere.
        let hyprland_focus_grab_v1::Event::Cleared = event;
        app.shell.panels.get_mut().close();
        app.draw(qh);
    }
}

pub struct Ignore;

impl<I: Proxy> smithay_client_toolkit::dispatch2::Dispatch2<I, App> for Ignore {
    fn event(&self, _: &mut App, _: &I, _: I::Event, _: &Connection, _: &QueueHandle<App>) {}
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_registry!(App);

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

smithay_client_toolkit::delegate_dispatch2!(App);

impl smithay_client_toolkit::session_lock::SessionLockHandler for App {
    fn locked(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: smithay_client_toolkit::session_lock::SessionLock) {
        crate::lock::Locker::locked(self);
        self.draw(qh);
    }

    fn finished(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: smithay_client_toolkit::session_lock::SessionLock) {
        crate::lock::Locker::finished(self);
        self.draw(qh);
    }

    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        surface: smithay_client_toolkit::session_lock::SessionLockSurface,
        configure: smithay_client_toolkit::session_lock::SessionLockSurfaceConfigure,
        _: u32,
    ) {
        self.locker.configure(surface.wl_surface(), configure.new_size);
        self.draw(qh);
    }
}
