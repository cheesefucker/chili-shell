//! The lock of the session: a surface on every output that the compositor shows instead of
//! everything else, until the password or the finger opens it.
//!
//! With `CHILI_LOCK_PREVIEW` the screens are ordinary layer surfaces above everything, so the
//! lock screen can be looked at without locking the session.

use std::{
    ffi::c_void,
    time::{Duration, Instant},
};

use anyhow::Result;
use chili_gfx::{Output, Pass, Renderer, Scene};
use smithay_client_toolkit::{
    reexports::{
        client::{QueueHandle, protocol::{wl_output::WlOutput, wl_surface::WlSurface}},
    },
    seat::pointer::{PointerEvent, PointerEventKind},
    session_lock::{SessionLock, SessionLockState},
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer},
    },
};

use crate::{
    app::App,
    shell::Shell,
    surface::Surface,
    ui::{input::{Input, Key}, paint::Paint, text::Text, veil::Veil},
    views::lock::LockView,
};

#[allow(dead_code)] // kept for a part still to come
pub struct LockScreen {
    pub output: WlOutput,
    /// The name of the output.
    pub name: String,
    wallpaper: crate::views::wallpaper::Wallpaper,
    veil: Veil,
    pub surface: Surface,
    view: LockView,
    scene: Scene,
    last: Option<Instant>,
}

impl LockScreen {
    fn draw(&mut self, shell: &Shell, text: &mut Text, renderer: &mut Renderer, display: *mut c_void, qh: &QueueHandle<App>) -> Result<()> {
        if !self.surface.ready() {
            return Ok(());
        }
        let now = Instant::now();
        let dt = self.last.map_or(1.0 / 60.0, |l| now.duration_since(l).as_secs_f32()).min(0.1);
        self.last = Some(now);
        let size = [self.surface.width as f32, self.surface.height as f32];
        let buffer = self.surface.buffer_size();
        if self.wallpaper.lent.is_none()
            && let Some((path, wanted)) = self.wallpaper.wanted(shell, [buffer.0, buffer.1])
        {
            let post = shell.post();
            let name = format!("lock:{}", self.name);
            std::thread::spawn(move || {
                let picture = crate::system::picture::cover(std::path::Path::new(&path), wanted[0], wanted[1]);
                post(crate::shell::Message::Wallpaper(name, path, picture));
            });
        }
        // It stands still while nobody is there, and does not drain the battery.
        self.wallpaper.alive = !(shell.system.battery.is_some() && !shell.system.charging());
        let there = self.wallpaper.texture().is_some();
        let moving = self.view.update(shell, size, dt) | self.wallpaper.update(shell, dt) | self.veil.update(there, dt);
        self.scene.clear();
        let mut passes = Vec::new();
        let mut done = Vec::new();
        {
            let mut paint = Paint {
                scene: &mut self.scene,
                text,
                renderer,
                scale: self.surface.scale as f32,
                clip: None,
                origin: [0.0, 0.0],
            };
            self.wallpaper.draw(shell, &mut paint, &mut passes, size, &mut done);
            self.view.draw(shell, &mut paint, &mut passes, size);
            self.veil.draw(&mut paint, size);
        }
        for texture in done {
            renderer.remove(texture);
        }
        passes.push(Pass {
            output: Output::Screen,
            size,
            origin: [0.0, 0.0],
            clear: Some(shell.theme.surface),
            scene: std::mem::take(&mut self.scene),
        });
        let result = self.surface.present(renderer, display, qh, &mut passes);
        if let Some(last) = passes.last_mut() {
            self.scene = std::mem::take(&mut last.scene);
        }
        if moving {
            self.surface.damage_all();
        } else {
            self.last = None;
        }
        result
    }

    fn free(&mut self, renderer: &mut Renderer) {
        self.view.free(renderer);
        self.wallpaper.free(renderer);
        self.surface.destroy(renderer);
    }
}

pub struct Locker {
    state: SessionLockState,
    lock: Option<SessionLock>,
    pub screens: Vec<LockScreen>,
    preview: bool,
    /// The login screen: there is no session to lock yet, so its screens are layers too.
    greets: bool,
    /// The gate opens, and the lock after it.
    leaving: bool,
    /// The password came before the compositor had locked.
    opened: bool,
    /// The shell holds the lock, or asked for it.
    pub active: bool,
    /// Nobody is here to hear the next lock.
    pub quiet: bool,
}

impl Locker {
    pub fn new(state: SessionLockState) -> Self {
        Self {
            state,
            lock: None,
            screens: Vec::new(),
            greets: crate::system::greetd::greets(),
            preview: std::env::var_os("CHILI_LOCK_PREVIEW").is_some(),
            leaving: false,
            opened: false,
            active: false,
            quiet: false,
        }
    }

    /// How large the lock on this output is, if this is its surface.
    pub fn size_on(&self, output: &str, wl: &WlSurface) -> Option<[f32; 2]> {
        let screen = self.screens.iter().find(|s| s.name == output && s.surface.is(wl))?;
        Some([screen.surface.width as f32, screen.surface.height as f32])
    }

    pub fn owns(&self, wl: &WlSurface) -> bool {
        self.screens.iter().any(|s| s.surface.is(wl))
    }

    pub fn surface_mut(&mut self, wl: &WlSurface) -> Option<&mut Surface> {
        self.screens.iter_mut().find(|s| s.surface.is(wl)).map(|s| &mut s.surface)
    }

    pub fn configure(&mut self, wl: &WlSurface, size: (u32, u32)) {
        if let Some(screen) = self.screens.iter_mut().find(|s| s.surface.is(wl)) {
            screen.surface.configure(size);
        }
    }

    /// The wallpaper of a lock screen was read.
    pub fn wallpaper_arrived(&mut self, renderer: &mut Renderer, name: &str, path: String, picture: Option<crate::system::icons::Picture>) {
        if let Some(screen) = self.screens.iter_mut().find(|s| s.name == name) {
            screen.wallpaper.arrived(renderer, path, picture);
            screen.surface.damage_all();
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        if self.screens.is_empty() {
            return None;
        }
        // The clock changes with the second.
        let since = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let second = Instant::now() + Duration::from_millis(1000 - since.subsec_millis() as u64 + 5);
        self.screens.iter().filter_map(|s| s.wallpaper.deadline()).fold(Some(second), |a, b| a.map(|a| a.min(b)))
    }

    pub fn wake(&mut self) {
        for screen in &mut self.screens {
            screen.surface.damage_all();
        }
    }

    /// The login screen opens its gate and goes into the dark. Says how long that takes.
    pub fn close(&mut self) -> Duration {
        self.leave(true);
        self.screens.iter_mut().map(|screen| screen.veil.close()).max().unwrap_or_default().max(crate::views::lock::OPENS)
    }

    fn leave(&mut self, leaves: bool) {
        self.leaving = leaves;
        for screen in &mut self.screens {
            screen.view.leave(leaves);
        }
        self.wake();
    }

    /// The password was right: the gate opens before the lock does. Says how long to wait with
    /// `opened`, or nothing if it is on its way already.
    pub fn open(&mut self) -> Option<Duration> {
        if self.leaving {
            return None;
        }
        self.leave(true);
        Some(crate::views::lock::OPENS)
    }

    /// The gate is open. If the session was locked again in the meantime, it stays locked.
    pub fn opened(app: &mut App) {
        if app.locker.leaving {
            Self::unlock(app);
        }
    }

    pub fn changed(&mut self) {
        self.wake();
    }

    /// The desktop has its picture ready: the lock shows the same one, and does not wait until it is
    /// read again.
    pub fn lend(&mut self, screens: &[crate::screen::Screen]) {
        for screen in &mut self.screens {
            screen.wallpaper.lent = screens.iter().find(|one| one.name == screen.name).and_then(|one| one.picture());
        }
    }

    pub fn draw(&mut self, shell: &Shell, text: &mut Text, renderer: &mut Renderer, display: *mut c_void, qh: &QueueHandle<App>) {
        for screen in &mut self.screens {
            if let Err(error) = screen.draw(shell, text, renderer, display, qh) {
                log::error!("cannot draw the lock: {error:#}");
            }
        }
    }

    pub fn pointer(&mut self, shell: &Shell, event: &PointerEvent) {
        let Some(screen) = self.screens.iter_mut().find(|s| s.surface.is(&event.surface)) else {
            return;
        };
        let at = [event.position.0 as f32, event.position.1 as f32];
        let input = match event.kind {
            PointerEventKind::Leave { .. } => Input::Leave,
            PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => Input::Move(at),
            PointerEventKind::Press { button, .. } => Input::Press(button),
            PointerEventKind::Release { button, .. } => Input::Release(button),
            PointerEventKind::Axis { .. } => return,
        };
        if matches!(input, Input::Move(_)) {
            screen.wallpaper.backdrop.stir();
            screen.surface.damage_all();
        }
        if screen.view.input(shell, input) {
            for screen in &mut self.screens {
                screen.surface.damage_all();
            }
        }
    }

    pub fn key(&mut self, shell: &Shell, focus: &WlSurface, key: &Key) {
        if let Some(screen) = self.screens.iter_mut().find(|s| s.surface.is(focus))
            && screen.view.key(shell, key)
        {
            for screen in &mut self.screens {
                screen.surface.damage_all();
            }
        }
    }

    fn screen(app: &App, output: &WlOutput, surface: Surface) -> LockScreen {
        let name = app.screens.iter().find(|s| &s.output == output).map(|s| s.name.clone());
        let name = name.or_else(|| app.outputs.info(output)?.name).unwrap_or_default();
        LockScreen {
            output: output.clone(),
            name,
            wallpaper: crate::views::wallpaper::Wallpaper::new(),
            veil: Veil::new(app.locker.greets),
            surface,
            view: LockView::new(),
            scene: Scene::default(),
            last: None,
        }
    }

    /// Locks, or shows the preview.
    pub fn start(app: &mut App, qh: &QueueHandle<App>) {
        if app.locker.active {
            if app.locker.leaving && !app.locker.greets {
                app.locker.leave(false);
                app.locker.opened = false;
                if app.shell.config.lock.fingerprint {
                    app.shell.auth.borrow_mut().finger();
                }
            }
            return;
        }
        app.locker.leaving = false;
        app.shell.panels.borrow_mut().close();
        app.shell.memos.borrow_mut().leave();
        app.shell.auth.borrow_mut().reset();
        app.locker.active = true;
        let quiet = std::mem::take(&mut app.locker.quiet);
        log::info!("locking{}", if app.locker.preview { " (preview)" } else { "" });
        if app.locker.greets {
            Self::secured(app);
            return;
        }
        if app.locker.preview {
            let outputs: Vec<WlOutput> = app.screens.iter().map(|s| s.output.clone()).collect();
            for output in outputs {
                Self::lay(app, qh, &output);
            }
            Self::secured(app);
            Self::latch(app, true);
            return;
        }
        match app.locker.state.lock(qh) {
            Ok(lock) => {
                app.locker.lock = Some(lock);
                if !quiet {
                    Self::latch(app, true);
                }
                app.locker.opened = false;
                // The compositor says that it is locked only after the screens are there.
                let outputs: Vec<WlOutput> = app.screens.iter().map(|s| s.output.clone()).collect();
                for output in outputs {
                    Self::cover(app, qh, &output);
                }
            }
            Err(error) => {
                log::warn!("cannot lock: {error}");
                app.locker.active = false;
            }
        }
    }

    /// A screen as an ordinary layer above everything.
    fn lay(app: &mut App, qh: &QueueHandle<App>, output: &WlOutput) {
        let wl = app.compositor.create_surface(qh);
        let layer = app.layers.create_layer_surface(qh, wl, Layer::Overlay, Some("chili-lock"), Some(output));
        layer.set_anchor(Anchor::all());
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.commit();
        let screen = Self::screen(app, output, Surface::new(app, qh, layer));
        app.locker.screens.push(screen);
    }

    /// Puts the lock on an output, also on one that comes while the session is locked.
    pub fn cover(app: &mut App, qh: &QueueHandle<App>, output: &WlOutput) {
        if app.locker.greets {
            Self::lay(app, qh, output);
            return;
        }
        let Some(lock) = &app.locker.lock else {
            return;
        };
        let wl = app.compositor.create_surface(qh);
        let surface = lock.create_lock_surface(wl.clone(), output, qh);
        let screen = Self::screen(app, output, Surface::lock(app, qh, surface));
        app.locker.screens.push(screen);
    }

    /// The output is gone, and its screen with it.
    pub fn uncover(app: &mut App, output: &WlOutput) {
        if let Some(index) = app.locker.screens.iter().position(|s| &s.output == output) {
            let mut screen = app.locker.screens.remove(index);
            screen.free(&mut app.renderer);
        }
    }

    /// The compositor locked the session.
    pub fn locked(app: &mut App) {
        Self::secured(app);
        if app.locker.opened {
            Self::unlock(app);
        }
    }

    fn latch(app: &App, shut: bool) {
        let loud = app.shell.config.lock.sound.clamp(0.0, 1.0) as f32;
        if loud > 0.0 {
            let _ = app.shell.sound.send(crate::system::audio::Ask::Latch { shut, loud });
        }
    }

    fn secured(app: &mut App) {
        app.shell.ask(chili_ipc::Request::Locked { locked: true });
        app.shell.answers.remove(&chili_ipc::SearchKind::Clipboard);
        // If the shell falls while it is locked, the next one locks again.
        if !app.locker.preview
            && !app.locker.greets
            && let Some(mark) = mark()
        {
            let _ = std::fs::write(mark, b"");
        }
        if app.shell.config.lock.fingerprint {
            app.shell.auth.borrow_mut().finger();
        }
    }

    /// The compositor refused the lock, or took it away.
    pub fn finished(app: &mut App) {
        log::warn!("the session lock is finished");
        Self::clear(app);
    }

    fn clear(app: &mut App) {
        for mut screen in app.locker.screens.drain(..) {
            screen.free(&mut app.renderer);
        }
        app.locker.lock = None;
        app.locker.leaving = false;
        if let Some(mark) = mark().filter(|_| !app.locker.preview) {
            let _ = std::fs::remove_file(mark);
        }
        if app.locker.active {
            app.locker.active = false;
            app.shell.ask(chili_ipc::Request::Locked { locked: false });
        }
    }

    pub fn unlock(app: &mut App) {
        // Only greetd lets anybody in, see `App::message`.
        if app.locker.greets {
            return;
        }
        if app.locker.lock.as_ref().is_some_and(|lock| !lock.is_locked()) {
            // A lock cannot be opened before the compositor has closed it.
            app.locker.opened = true;
            return;
        }
        if let Some(lock) = app.locker.lock.take() {
            lock.unlock();
        }
        if app.locker.active {
            Self::latch(app, false);
        }
        Self::clear(app);
    }
}

/// Tells the next start of the shell that the session was locked.
fn mark() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| std::path::PathBuf::from(dir).join("chili-shell-locked"))
}

/// The shell fell while the session was locked: Hyprland keeps it locked when
/// `misc:allow_session_lock_restore` lets a new client take the lock.
pub fn was_locked() -> bool {
    std::env::var_os("CHILI_LOCK_PREVIEW").is_none() && mark().is_some_and(|m| m.exists())
}
