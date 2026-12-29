//! The server mode: the screens are off and nothing is drawn, while the programs work on. A key
//! brings everything back, and no program gets that key.

use std::time::Duration;

use chili_ipc::{Request, Switch};
use smithay_client_toolkit::{
    reexports::client::{QueueHandle, protocol::wl_surface::WlSurface},
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface},
    },
};

use crate::{app::App, system::hyprland};

/// The panels close before the screens go out, and the key that asked for it is let go.
const CLOSING: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct Serving {
    on: bool,
    /// The screens are off, and nothing is drawn.
    pub dark: bool,
    /// Takes the keys, so that they do not go to a program that nobody sees.
    guard: Option<LayerSurface>,
}

impl Serving {
    pub fn on(&self) -> bool {
        self.on
    }

    /// Follows the state.
    pub fn sync(app: &mut App, on: bool) {
        if on == app.serving.on {
            return;
        }
        app.serving.on = on;
        log::info!("the server mode is {}", if on { "on" } else { "off" });
        if on {
            Self::begin(app);
        } else {
            Self::end(app);
        }
    }

    fn begin(app: &mut App) {
        // If the shell falls meanwhile, the next one goes on with it.
        if let Some(mark) = mark() {
            let _ = std::fs::write(mark, b"");
        }
        app.shell.panels.get_mut().close();
        if let Some(qh) = app.qh.clone() {
            Self::cover(app, &qh);
        }
        let Some(handle) = app.loop_handle.clone() else { return };
        let timer = calloop::timer::Timer::from_duration(CLOSING);
        let _ = handle.insert_source(timer, |_, _, app: &mut App| {
            if app.serving.on && !app.serving.dark {
                app.serving.dark = true;
                Self::darken();
            }
            calloop::timer::TimeoutAction::Drop
        });
    }

    fn end(app: &mut App) {
        if let Some(mark) = mark() {
            let _ = std::fs::remove_file(mark);
        }
        app.serving.guard = None;
        app.serving.dark = false;
        app.idle_watch.lit();
        chili_services::power::screens(false);
        hyprland::run(hyprland::Do::Screens(true));
    }

    fn darken() {
        chili_services::power::screens(true);
        hyprland::run(hyprland::Do::Screens(false));
    }

    /// Puts the guard on a screen, if it has none.
    fn cover(app: &mut App, qh: &QueueHandle<App>) {
        if !app.serving.on || app.serving.guard.is_some() {
            return;
        }
        let Some(output) = app.screens.first().map(|s| s.output.clone()) else { return };
        let wl = app.compositor.create_surface(qh);
        app.compositor_empty_input(&wl);
        let layer = app.layers.create_layer_surface(qh, wl, Layer::Overlay, Some("chili-server"), Some(&output));
        layer.set_anchor(Anchor::TOP | Anchor::LEFT);
        layer.set_size(1, 1);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.commit();
        app.serving.guard = Some(layer);
    }

    /// A screen has come: some go away when they are turned off, and come again.
    pub fn arrived(app: &mut App, qh: &QueueHandle<App>) {
        Self::cover(app, qh);
        if app.serving.dark {
            Self::darken();
        }
    }

    pub fn owns(&self, wl: &WlSurface) -> bool {
        self.guard.as_ref().is_some_and(|guard| guard.wl_surface() == wl)
    }

    pub fn configure(app: &App) {
        if let Some(guard) = &app.serving.guard {
            guard.wl_surface().attach(Some(&app.blank), 0, 0);
            guard.commit();
        }
    }

    /// The screen of the guard is gone.
    pub fn closed(&mut self, wl: &WlSurface) {
        if self.owns(wl) {
            self.guard = None;
        }
    }

    /// Whether the key is only for coming back.
    pub fn key(app: &App) -> bool {
        if app.serving.dark {
            app.shell.ask(Request::Server { server: Switch::Off });
        }
        app.serving.on
    }

    /// Goes on with the mode after a fall of the shell. A new session begins without it.
    pub fn resume(app: &App) {
        let Some(mark) = mark().filter(|m| m.exists()) else { return };
        if std::env::var_os("CHILI_FIRST").is_some() {
            let _ = std::fs::remove_file(mark);
        } else {
            app.shell.ask(Request::Server { server: Switch::On });
        }
    }
}

fn mark() -> Option<std::path::PathBuf> {
    // A second copy under test has a session of its own.
    let name = match std::env::var("WAYLAND_DISPLAY") {
        Ok(display) => format!("chili-shell-server-{}", display.replace('/', "_")),
        Err(_) => "chili-shell-server".to_owned(),
    };
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| std::path::PathBuf::from(dir).join(name))
}
