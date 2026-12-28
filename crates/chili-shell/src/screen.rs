use std::{ffi::c_void, time::Instant};

use anyhow::Result;
use chili_gfx::{Output, Pass, Renderer, Scene};
use smithay_client_toolkit::{
    compositor::CompositorState,
    reexports::{
        client::{
            QueueHandle,
            protocol::{wl_buffer::WlBuffer, wl_output::WlOutput, wl_pointer::AxisSource, wl_surface::WlSurface},
        },
    },
    seat::pointer::{AxisScroll, PointerEvent, PointerEventKind},
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface},
    },
};

use crate::{
    app::App,
    shell::Shell,
    surface::Surface,
    ui::{input::Input, paint::Paint, text::Text},
    views::{frame::Frame, tablet::Rail},
};

/// A surface drawn by Vulkan.
pub struct Drawn {
    pub surface: Surface,
    scene: Scene,
    last: Option<Instant>,
    /// How it takes the keyboard.
    keys: KeyboardInteractivity,
}

impl Drawn {
    fn new(app: &App, qh: &QueueHandle<App>, output: &WlOutput, layer: Layer, namespace: &str, anchor: Anchor) -> Self {
        let surface = app.layer_surface(qh, output, layer, namespace, anchor);
        Self {
            surface,
            scene: Scene::default(),
            last: None,
            keys: KeyboardInteractivity::None,
        }
    }

    /// Seconds since the last frame, at most a tenth.
    fn tick(&mut self) -> f32 {
        let now = Instant::now();
        let dt = self
            .last
            .map_or(1.0 / 60.0, |l| now.duration_since(l).as_secs_f32())
            .min(0.1);
        self.last = Some(now);
        // To look at how things move.
        std::env::var("CHILI_SLOW").ok().and_then(|s| s.parse::<f32>().ok()).map_or(dt, |slow| dt / slow)
    }
}

/// A side of the screen kept free of windows by an empty surface.
struct Reserve {
    layer: LayerSurface,
    zone: i32,
    configured: bool,
}

/// Everything the shell shows on one output.
pub struct Screen {
    pub output: WlOutput,
    pub name: String,
    overlay: Drawn,
    /// The wallpaper, behind everything.
    back: Drawn,
    wallpaper: crate::views::wallpaper::Wallpaper,
    veil: crate::ui::veil::Veil,
    frame: Frame,
    popups: crate::views::popups::Popups,
    launcher: crate::views::launcher::Launcher,
    toasts: crate::views::toasts::Toasts,
    parcels: crate::views::parcels::ParcelsView,
    tablet: crate::views::tablet::Tablet,
    splits: crate::views::splits::Splits,
    shade: crate::views::shade::Shade,
    levels: crate::views::levels::Levels,
    power: crate::views::power::Power,
    pen: crate::views::power::Power,
    settings: crate::settings::Settings,
    overview: crate::views::overview::Overview,
    /// The workspace shown, and when the wallpaper looks again after it changed.
    workspace: i64,
    settle_at: Option<Instant>,
    /// The shell is over windows that take the whole screen.
    raised: bool,
    /// The wallpaper takes the pointer: it is behind the windows.
    back_input: bool,
    briefs: crate::views::briefs::BriefsView,
    alarm: crate::views::alarm::Alarm,
    tray_menu: crate::views::traymenu::TrayMenu,
    /// Around the pen or the fingers, over everything.
    radial: crate::views::radial::Radial,
    /// Clicks beside the popups close them.
    grab: Option<crate::protocols::focus_grab::hyprland_focus_grab_v1::HyprlandFocusGrabV1>,
    reserves: Vec<Reserve>,
    pointer: Option<(f64, f64)>,
    /// A finger over a panel of a tablet scrolls it, or pushes it away.
    flick: crate::ui::flick::Flick,
}

impl Screen {
    pub fn new(app: &App, qh: &QueueHandle<App>, output: WlOutput, name: String) -> Self {
        let name_of = name.clone();
        // Over another shell while both run, to try this one.
        let layer = if std::env::var_os("CHILI_ABOVE").is_some() {
            Layer::Overlay
        } else {
            Layer::Top
        };
        let overlay = Drawn::new(app, qh, &output, layer, "chili-shell", Anchor::all());
        let layer = &overlay.surface.layer();
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_exclusive_zone(-1);
        overlay.surface.set_input(&app.compositor, Some(&[]));
        layer.commit();
        // While another shell runs, the wallpaper is tried over everything, if it is asked for.
        let back_layer = if std::env::var_os("CHILI_WALLPAPER_ABOVE").is_some() {
            Layer::Overlay
        } else {
            Layer::Background
        };
        let back = Drawn::new(app, qh, &output, back_layer, "chili-wallpaper", Anchor::all());
        back.surface.layer().set_keyboard_interactivity(KeyboardInteractivity::None);
        back.surface.layer().set_exclusive_zone(-1);
        back.surface.set_input(&app.compositor, Some(&[]));
        back.surface.layer().commit();
        let reserves = [Anchor::LEFT, Anchor::TOP, Anchor::RIGHT, Anchor::BOTTOM]
            .into_iter()
            .map(|anchor| {
                let wl = app.compositor.create_surface(qh);
                let layer = app.layers.create_layer_surface(
                    qh,
                    wl,
                    Layer::Top,
                    Some("chili-reserve"),
                    Some(&output),
                );
                layer.set_anchor(anchor);
                layer.set_size(1, 1);
                layer.set_keyboard_interactivity(KeyboardInteractivity::None);
                layer.set_exclusive_zone(0);
                app.compositor_empty_input(layer.wl_surface());
                layer.commit();
                Reserve {
                    layer,
                    zone: 0,
                    configured: false,
                }
            })
            .collect();
        Self {
            output,
            name,
            overlay,
            back,
            wallpaper: crate::views::wallpaper::Wallpaper::new(),
            veil: crate::ui::veil::Veil::new(std::env::var_os("CHILI_FIRST").is_some() && app.started.elapsed().as_secs() < 5),
            frame: Frame::new(&app.shell, &name_of),
            popups: crate::views::popups::Popups::new(),
            launcher: crate::views::launcher::Launcher::new(),
            toasts: crate::views::toasts::Toasts::new(),
            parcels: crate::views::parcels::ParcelsView::new(),
            tablet: crate::views::tablet::Tablet::new(),
            splits: crate::views::splits::Splits::new(),
            shade: crate::views::shade::Shade::new(),
            levels: crate::views::levels::Levels::new(),
            power: crate::views::power::Power::new(),
            pen: crate::views::power::Power::pen(),
            settings: crate::settings::Settings::new(),
            overview: crate::views::overview::Overview::new(),
            workspace: 0,
            settle_at: None,
            raised: false,
            back_input: false,
            briefs: crate::views::briefs::BriefsView::new(),
            alarm: crate::views::alarm::Alarm::new(),
            tray_menu: crate::views::traymenu::TrayMenu::new(),
            radial: crate::views::radial::Radial::new(),
            grab: None,
            reserves,
            pointer: None,
            flick: Default::default(),
        }
    }

    /// The surface of the bar and the panels, which is as large as the screen.
    pub fn front(&self) -> &smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface {
        self.overlay.surface.wl()
    }

    /// The surface that is always there, under everything.
    pub fn wl(&self) -> &smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface {
        self.back.surface.wl()
    }

    pub fn owns(&self, wl: &WlSurface) -> bool {
        self.overlay.surface.is(wl) || self.back.surface.is(wl) || self.reserves.iter().any(|r| r.layer.wl_surface() == wl)
    }

    pub fn surface_mut(&mut self, wl: &WlSurface) -> Option<&mut Surface> {
        if self.back.surface.is(wl) {
            return Some(&mut self.back.surface);
        }
        self.overlay
            .surface
            .is(wl)
            .then_some(&mut self.overlay.surface)
    }

    pub fn wallpaper_arrived(
        &mut self,
        renderer: &mut Renderer,
        path: String,
        picture: Option<crate::system::icons::Picture>,
    ) {
        self.wallpaper.arrived(renderer, path, picture);
        self.back.surface.damage_all();
    }

    /// It was taken apart.
    pub fn layers_arrived(&mut self, renderer: &mut Renderer, path: String, layers: crate::system::layers::Layers) {
        self.wallpaper.cut(renderer, path, layers);
        self.back.surface.damage_all();
    }

    /// Nothing covers the wallpaper.
    fn empty(&self, shell: &Shell) -> bool {
        let Some(monitor) = shell.hypr.monitor(&self.name) else {
            return false;
        };
        monitor.special.is_none() && shell.hypr.windows_of(monitor.workspace).is_empty()
    }

    /// Draws the wallpaper if it changed.
    fn draw_back(
        &mut self,
        shell: &Shell,
        text: &mut Text,
        renderer: &mut Renderer,
        compositor: &CompositorState,
        display: *mut c_void,
        qh: &QueueHandle<App>,
    ) -> Result<()> {
        self.wallpaper.alive = self.empty(shell) && !shell.state.locked && !(shell.system.battery.is_some() && !shell.system.charging());
        // The windows of the new workspace are known a little later.
        let workspace = shell.hypr.monitor(&self.name).map_or(0, |m| m.workspace);
        if workspace != self.workspace {
            if self.workspace != 0 {
                self.settle_at = Some(Instant::now() + std::time::Duration::from_millis(60));
            }
            self.workspace = workspace;
        }
        if self.settle_at.is_some_and(|t| Instant::now() >= t) {
            self.settle_at = None;
            if self.empty(shell) {
                self.wallpaper.backdrop.change();
            }
        }
        let takes = shell.config.wallpaper.enabled && std::env::var_os("CHILI_WALLPAPER_ABOVE").is_none();
        if takes != self.back_input {
            self.back_input = takes;
            self.back.surface.set_input(compositor, if takes { None } else { Some(&[]) });
        }
        let drawn = &mut self.back;
        let size = drawn.surface.buffer_size();
        if let Some((path, size)) = self.wallpaper.wanted(shell, [size.0, size.1]) {
            let post = shell.post();
            let screen = self.name.clone();
            std::thread::spawn(move || {
                let picture = crate::system::picture::cover(std::path::Path::new(&path), size[0], size[1]);
                post(crate::shell::Message::Wallpaper(screen, path, picture));
            });
        }
        if let Some((path, size)) = self.wallpaper.uncut(shell, [size.0, size.1]) {
            let post = shell.post();
            let screen = self.name.clone();
            std::thread::spawn(move || match crate::system::layers::read(std::path::Path::new(&path), size) {
                Ok(layers) => post(crate::shell::Message::Layers(screen, path, Box::new(layers))),
                Err(error) => log::warn!("cannot take the wallpaper apart: {error:#}"),
            });
        }
        if self.wallpaper.recoloured(shell) {
            drawn.surface.damage_all();
        }
        if !drawn.surface.ready() {
            return Ok(());
        }
        let dt = drawn.tick();
        let w = drawn.surface.width as f32;
        let h = drawn.surface.height as f32;
        let there = self.wallpaper.texture().is_some() || !shell.config.wallpaper.enabled;
        let moving = self.wallpaper.update(shell, dt) | self.veil.update(there, dt);
        drawn.scene.clear();
        let mut passes = Vec::new();
        let mut done = Vec::new();
        {
            let mut paint = Paint {
                scene: &mut drawn.scene,
                text,
                renderer,
                scale: drawn.surface.scale as f32,
                clip: None,
                origin: [0.0, 0.0],
            };
            self.wallpaper.draw(shell, &mut paint, &mut passes, [w, h], &mut done);
            self.veil.draw(&mut paint, [w, h]);
        }
        for texture in done {
            renderer.remove(texture);
        }
        passes.push(Pass {
            output: Output::Screen,
            size: [w, h],
            origin: [0.0, 0.0],
            clear: Some([0.0; 4]),
            scene: std::mem::take(&mut drawn.scene),
        });
        let result = drawn.surface.present(renderer, display, qh, &mut passes);
        if let Some(last) = passes.last_mut() {
            drawn.scene = std::mem::take(&mut last.scene);
        }
        if moving {
            drawn.surface.damage_all();
        } else {
            drawn.last = None;
        }
        result
    }

    pub fn configure(&mut self, wl: &WlSurface, size: (u32, u32), blank: &WlBuffer) {
        if let Some(reserve) = self.reserves.iter_mut().find(|r| r.layer.wl_surface() == wl) {
            if !reserve.configured {
                reserve.configured = true;
                reserve.layer.wl_surface().attach(Some(blank), 0, 0);
                reserve.layer.commit();
            }
            return;
        }
        if let Some(surface) = self.surface_mut(wl) {
            surface.configure(size);
        }
    }

    pub fn closed(&mut self, layer: &LayerSurface, renderer: &mut Renderer) {
        if self.back.surface.is(layer.wl_surface()) {
            self.back.surface.destroy(renderer);
        }
        if self.overlay.surface.is(layer.wl_surface()) {
            self.overlay.surface.destroy(renderer);
        }
    }

    /// The surface of this screen a finger at this point is for.
    pub fn touched(&self, shell: &Shell, p: [f32; 2]) -> Option<&WlSurface> {
        // A window over the whole screen hides what is under it.
        let hidden = !self.raised && self.covered(shell);
        if !hidden && self.overlay.surface.takes(p) {
            return Some(self.overlay.surface.wl());
        }
        (self.back_input && self.empty(shell)).then(|| self.back.surface.wl())
    }

    /// A window takes the whole screen.
    fn covered(&self, shell: &Shell) -> bool {
        shell.hypr.monitor(&self.name).is_some_and(|m| shell.hypr.clients.iter().any(|c| c.workspace == m.workspace && c.covers))
    }

    /// The menu around the hand is open.
    pub fn calling(&self) -> bool {
        self.radial.open()
    }

    /// The open menu is the programs of a tablet.
    pub fn ringed(&self) -> bool {
        self.radial.ringed()
    }

    pub fn call_menu(&mut self, shell: &Shell, at: [f32; 2], under: Option<crate::views::radial::Under>, pen: bool) {
        // Nothing under it stays pressed or lit.
        if self.pointer.is_some() && !self.radial.open() {
            let surface = self.overlay.surface.wl().clone();
            for kind in [PointerEventKind::Leave { serial: 0 }, PointerEventKind::Release { time: 0, button: crate::ui::input::LEFT, serial: 0 }] {
                self.pointer(shell, &PointerEvent { surface: surface.clone(), position: (at[0] as f64, at[1] as f64), kind });
            }
        }
        self.radial.call(shell, &self.name, at, self.size(), under, pen);
        self.overlay.surface.damage_all();
    }

    /// What a finger has begun at an edge is not meant any more.
    pub fn forget(&mut self, shell: &Shell) {
        self.tablet.forget(shell);
        self.overlay.surface.damage_all();
    }

    /// Three fingers are here, or have gone. None of them pulls anything by itself.
    pub fn crowd(&mut self, shell: &Shell, crowd: bool) {
        self.tablet.crowd = crowd;
        if crowd {
            self.forget(shell);
        }
    }

    /// Three fingers have gone so far to the side, and the desks go with them.
    pub fn swipe(&mut self, phase: chili_services::hand::Phase, far: f32) {
        self.overview.swipe(phase, far);
        self.overlay.surface.damage_all();
    }

    /// The fingers that called the menu go on.
    pub fn menu_drag(&mut self, shell: &Shell, at: [f32; 2]) {
        if self.radial.open() {
            self.radial.input(shell, &self.name, Input::Move(at));
            self.overlay.surface.damage_all();
        }
    }

    /// They have left the screen, and point at nothing any more.
    pub fn menu_lift(&mut self, shell: &Shell) {
        self.menu_let_go(shell);
        if self.radial.open() {
            self.radial.input(shell, &self.name, Input::Leave);
        }
    }

    /// Only the wallpaper is at this point of a tablet: no window, no edge and no card.
    pub fn bare(&self, shell: &Shell, at: [f32; 2]) -> bool {
        self.empty(shell) && self.tablet.bare(shell, &self.name, at) && !self.toasts.input_region().iter().any(|r| crate::ui::input::inside(r.map(|v| v as f32), at))
    }

    /// The button that called the menu was let go.
    pub fn menu_let_go(&mut self, shell: &Shell) {
        self.radial.let_go(shell, &self.name);
        self.overlay.surface.damage_all();
    }

    pub fn close_menu(&mut self) {
        self.radial.close();
        self.overlay.surface.damage_all();
    }

    pub fn pointer(&mut self, shell: &Shell, event: &PointerEvent) {
        if self.back.surface.is(&event.surface) {
            let at = [event.position.0 as f32, event.position.1 as f32];
            let empty = self.empty(shell);
            let backdrop = &mut self.wallpaper.backdrop;
            match event.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } if empty => backdrop.pointer(Some(at)),
                PointerEventKind::Leave { .. } | PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => backdrop.pointer(None),
                PointerEventKind::Release { button: crate::ui::input::LEFT, .. } => {
                    backdrop.touch(at, shell.theme.breaks());
                    backdrop.change();
                }
                _ => return,
            }
            self.back.surface.damage_all();
            return;
        }
        if !self.overlay.surface.is(&event.surface) {
            return;
        }
        let at = [event.position.0 as f32, event.position.1 as f32];
        log::debug!("pointer {:?} at {at:?}", event.kind);
        let touchpad = |vertical: &AxisScroll, source: Option<AxisSource>| {
            matches!(source, Some(AxisSource::Finger)) || vertical.discrete == 0 && vertical.value120 == 0
        };
        let input = match event.kind {
            PointerEventKind::Leave { .. } => {
                self.pointer = None;
                Input::Leave
            }
            PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                self.pointer = Some(event.position);
                Input::Move(at)
            }
            PointerEventKind::Press { button, .. } => Input::Press(button),
            PointerEventKind::Release { button, .. } => Input::Release(button),
            PointerEventKind::Axis { vertical, source, .. } => Input::Scroll {
                dy: if vertical.discrete != 0 {
                    vertical.discrete as f32
                } else if vertical.value120 != 0 {
                    vertical.value120 as f32 / 120.0
                } else {
                    vertical.absolute as f32 / crate::ui::input::FINGER
                },
                fingers: touchpad(&vertical, source),
            },
        };
        // Nothing turned: two fingers were lifted, or it only tells that somebody is here.
        let still = matches!(&event.kind, PointerEventKind::Axis { horizontal, vertical, .. } if still(horizontal, vertical));
        let lifted = matches!(&event.kind, PointerEventKind::Axis { horizontal, vertical, source, .. } if lifted(horizontal, vertical, *source));
        if still && !lifted {
            return;
        }
        // What lies over the cards takes the pointer from them, and they do not wait for it.
        let covered = self.radial.open() || self.shade.open() || self.power.open() || self.pen.open() || self.settings.open() || self.overview.open() || self.launcher.open() && !shell.tablet();
        if covered || matches!(input, Input::Leave) {
            self.toasts.input(shell, Input::Leave);
            if self.parcels.seen() {
                self.parcels.input(shell, Input::Leave);
                self.overlay.surface.damage_all();
            }
        }
        if self.radial.open() {
            self.radial.input(shell, &self.name, input);
            self.overlay.surface.damage_all();
            return;
        }
        // Two fingers turn what is under them; the lists scroll as with a wheel.
        if let PointerEventKind::Axis { horizontal, vertical, .. } = &event.kind
            && matches!(input, Input::Scroll { fingers: true, .. })
        {
            let way = if shell.hypr.unnatural { 1.0 } else { -1.0 };
            let delta = [horizontal.absolute as f32 * way, vertical.absolute as f32 * way];
            let fingers = Input::Fingers((!lifted).then_some(delta));
            if self.overview.open() {
                if self.overview.input(shell, &self.name, fingers) {
                    self.overlay.surface.damage_all();
                }
                return;
            }
            if self.frame.fingers(shell, fingers) || self.fingers(shell, (!lifted).then_some(delta)) {
                self.overlay.surface.damage_all();
                return;
            }
        }
        // The end of a swipe turns nothing.
        if lifted {
            return;
        }
        // The files that are sent here lie over everything but what covers the screen.
        if !covered && self.parcels.seen() && !matches!(input, Input::Leave) {
            let was = self.parcels.hovered();
            self.parcels.input(shell, input);
            if was || self.parcels.hovered() {
                self.overlay.surface.damage_all();
            }
            if self.parcels.hovered() {
                self.toasts.input(shell, Input::Leave);
                let _ = self.popups.input(shell, Input::Leave);
                let _ = self.frame.input(shell, Input::Leave);
                return;
            }
        }
        // Swipes from the edges of a tablet go over everything.
        if self.tablet.input(shell, &self.name, input, &self.toasts.input_region()) {
            self.overlay.surface.damage_all();
            return;
        }
        if shell.tablet() && (self.shade.open() || self.settings.open()) && !self.power.open() {
            let (shade, settings) = (&mut self.shade, &self.settings);
            let shaded = shade.open();
            let told = if shaded {
                let (away, pushes) = (shade.away(), self.flick.from().is_some_and(|p| shade.pushes(p)));
                self.flick.feed_to(input, away, |p| shade.scrolls(shell, p), |_| pushes)
            } else {
                self.flick.feed(input, |p| settings.scrolls(p))
            };
            for told in told {
                self.pushed(shell, told);
            }
            self.overlay.surface.damage_all();
            return;
        }
        // What came last is over the programs of a tablet.
        if shell.tablet() && self.launcher.open() && self.toasts.input(shell, input) && self.toasts.hovered() && !matches!(input, Input::Leave) {
            self.overlay.surface.damage_all();
            return;
        }
        if self.shade.open() {
            if self.shade.input(shell, input) {
                self.overlay.surface.damage_all();
            }
            return;
        }
        if self.power.open() {
            if self.power.input(shell, input) {
                self.overlay.surface.damage_all();
            }
            return;
        }
        if self.pen.open() {
            if self.pen.input(shell, input) {
                self.overlay.surface.damage_all();
            }
            return;
        }
        if self.settings.open() {
            if self.settings.input(shell, input) {
                self.overlay.surface.damage_all();
            }
            return;
        }
        if self.overview.open() {
            if self.overview.input(shell, &self.name, input) {
                self.overlay.surface.damage_all();
            }
            return;
        }
        if self.launcher.open() {
            if self.launcher.input(shell, input) {
                self.overlay.surface.damage_all();
            }
            return;
        }
        if self.popups.carrying() {
            if self.popups.input(shell, input) {
                self.overlay.surface.damage_all();
            }
            return;
        }
        let toasts = self.toasts.input(shell, input) && (self.toasts.hovered() || self.toasts.any());
        if self.toasts.hovered() && !matches!(input, Input::Leave) {
            let _ = self.popups.input(shell, Input::Leave);
            if self.frame.input(shell, Input::Leave) || toasts {
                self.overlay.surface.damage_all();
            }
            return;
        }
        let menu = self.tray_menu.input(shell, input);
        if self.tray_menu.hovered() && !matches!(input, Input::Leave) {
            let _ = self.popups.input(shell, Input::Leave);
            let _ = self.frame.input(shell, Input::Leave);
            if menu {
                self.overlay.surface.damage_all();
            }
            return;
        }
        // A tablet has nothing at its sides but the way back, and the handles between the windows.
        if shell.tablet() {
            if self.splits.input(shell, input) || toasts {
                self.overlay.surface.damage_all();
            }
            return;
        }
        let levels = self.levels.input(shell, &self.name, input);
        if self.levels.hovered() && !matches!(input, Input::Leave) {
            let _ = self.popups.input(shell, Input::Leave);
            if self.frame.input(shell, Input::Leave) || toasts || levels {
                self.overlay.surface.damage_all();
            }
            return;
        }
        let popups = self.popups.input(shell, input) || toasts || levels;
        let frame = if (self.popups.hovered() || self.popups.takes_all(shell)) && !matches!(input, Input::Leave) {
            self.frame.input(shell, Input::Leave)
        } else {
            self.frame.input(shell, input)
        };
        if popups || frame {
            self.overlay.surface.damage_all();
        }
    }

    /// What a finger does to the shade or to the settings of a tablet.
    fn pushed(&mut self, shell: &Shell, told: crate::ui::flick::Told) {
        use crate::ui::flick::Told;
        match told {
            Told::Input(input) if self.shade.open() => {
                self.shade.input(shell, input);
            }
            Told::Input(input) => {
                self.settings.input(shell, input);
            }
            Told::Push(far) if self.shade.open() => {
                shell.panels.borrow_mut().push(self.shade.which(), &self.name, 1.0 - far / self.shade.reach(self.shade.which()));
            }
            Told::Pushed(far, speed) if self.shade.open() => {
                let mut panels = shell.panels.borrow_mut();
                if speed > 500.0 || far > (self.shade.reach(self.shade.which()) * 0.3).min(160.0) && speed > -200.0 {
                    panels.close();
                } else {
                    panels.release();
                }
            }
            Told::Push(_) | Told::Pushed(..) => {}
        }
    }

    /// Two fingers over what is open. They stay with what they hold, also when it has run out from
    /// under them; returns whether they are for something here.
    fn fingers(&mut self, shell: &Shell, delta: Option<[f32; 2]>) -> bool {
        if shell.tablet() || self.shade.open() || self.power.open() || self.pen.open() || self.settings.open() {
            return false;
        }
        if self.launcher.open() {
            return self.launcher.fingers(shell, delta);
        }
        let held = self.toasts.going() || self.levels.going() || self.popups.going();
        if self.toasts.going() || !held && self.toasts.hovered() {
            self.toasts.fingers(shell, delta)
        } else if self.levels.going() || !held && self.levels.hovered() {
            self.levels.fingers(shell, &self.name, delta)
        } else {
            self.popups.fingers(shell, delta)
        }
    }

    /// A key for this screen.
    pub fn key(&mut self, shell: &Shell, key: &crate::ui::input::Key) {
        let changed = if self.toasts.typing() {
            self.toasts.key(shell, key)
        } else if self.shade.open() && self.shade.key(shell, key) {
            true
        } else if self.settings.open() {
            self.settings.key(shell, key)
        } else if self.overview.open() {
            self.overview.key(shell, &self.name, key)
        } else if key.sym == crate::ui::input::Keysym::Escape {
            if !self.popups.escape(shell) {
                shell.panels.borrow_mut().escape();
            }
            true
        } else if self.radial.ringed() {
            self.radial.key(shell, &self.name, key)
        } else {
            (self.power.open() && self.power.key(shell, key)) || (self.pen.open() && self.pen.key(shell, key)) || self.launcher.key(shell, key) || self.popups.key(shell, key)
        };
        if changed {
            self.overlay.surface.damage_all();
        }
    }

    /// How much of the bottom the keys of the screen take here.
    fn board(name: &str, shell: &Shell, size: [f32; 2]) -> f32 {
        if shell.state.keyboard_visible && shell.focused_screen() == name {
            crate::keyboard::room(shell, size)
        } else {
            0.0
        }
    }

    /// The shell changed: everything that follows it looks again.
    pub fn changed(&mut self, shell: &Shell) {
        self.reserve(shell);
        self.overlay.surface.damage_all();
    }

    /// Whether the pointer goes over the right edge to another computer.
    pub fn passes(&mut self, shell: &Shell, passes: bool) {
        if self.levels.passes != passes {
            self.levels.passes = passes;
            self.changed(shell);
        }
    }

    /// Keeps the windows off what stands at the edges.
    fn reserve(&mut self, shell: &Shell) {
        let keyboard_open = shell.state.keyboard_visible && shell.focused_screen() == self.name;
        let [left, top, right] = Rail::taken(shell, self.size());
        let zones = [
            if !shell.tablet() && shell.state.bar_visible {
                shell.bar_edge()
            } else {
                shell.thickness().max(left)
            },
            shell.thickness().max(top),
            shell.thickness().max(right),
            if keyboard_open { 0.0 } else { shell.floor() },
        ];
        for (reserve, zone) in self.reserves.iter_mut().zip(zones) {
            let zone = zone as i32;
            if reserve.zone != zone {
                reserve.zone = zone;
                reserve.layer.set_exclusive_zone(zone);
                reserve.layer.commit();
            }
        }
    }

    pub fn draw(
        &mut self,
        shell: &Shell,
        text: &mut Text,
        renderer: &mut Renderer,
        compositor: &CompositorState,
        grabs: Option<&crate::protocols::focus_grab::hyprland_focus_grab_manager_v1::HyprlandFocusGrabManagerV1>,
        display: *mut c_void,
        qh: &QueueHandle<App>,
    ) -> Result<()> {
        if let Err(error) = self.draw_back(shell, text, renderer, compositor, display, qh) {
            log::error!("cannot draw the wallpaper: {error:#}");
        }
        // A window over the whole screen hides what is on the layer below, and what is hidden
        // gets no frames. The overview comes by such windows on its way.
        let raised = self.radial.seen() || self.tablet.calling() || self.overview.seen() || {
            let panels = shell.panels.borrow();
            panels.open == "overview" && panels.screen == self.name || panels.pulled("overview", &self.name).is_some()
        };
        // The alarm of the battery comes over such a window too, but without the rest of the shell.
        let alarm = self.alarm.seen() || shell.system.battery_empty();
        let alone = alarm && !raised && self.covered(shell);
        let raised = raised || alone;
        if raised != self.raised && std::env::var_os("CHILI_ABOVE").is_none() {
            self.raised = raised;
            let layer = self.overlay.surface.layer();
            layer.set_layer(if raised { Layer::Overlay } else { Layer::Top });
            layer.commit();
        }
        if !self.overlay.surface.ready() {
            return Ok(());
        }
        let dt = self.overlay.tick();
        for input in self.flick.step(dt) {
            self.pushed(shell, crate::ui::flick::Told::Input(input));
        }
        // The screen may have been turned.
        self.reserve(shell);
        let drawn = &mut self.overlay;
        let w = drawn.surface.width as f32;
        let h = drawn.surface.height as f32;
        // The keys of the screen take the bottom: what lives there stands over them.
        let board = Self::board(&self.name, shell, [w, h]);
        let low = self.frame.bottom_inset().max(board);
        let insets = Rail::taken(shell, [w, h]);
        let [left, _, right] = insets;
        let mut moving = shell.panels.borrow_mut().follow(&self.name, dt);
        moving |= self.flick.moving();
        moving |= self.frame.update(shell, &self.name, [w, h], dt);
        self.popups.room = crate::views::popups::Room {
            width: w,
            height: h,
            top: self.frame.top_inset(),
            bottom: low,
        };
        self.popups.island = self.levels.island();
        moving |= self.popups.update(shell, &self.name, dt);
        moving |= self.launcher.update(shell, &self.name, [w, h - if shell.tablet() { low } else { board }], dt);
        moving |= self.power.update(shell, &self.name, [w, h], low.max(shell.floor()), dt);
        moving |= self.pen.update(shell, &self.name, [w, h], low.max(shell.floor()), dt);
        moving |= self.settings.update(shell, &self.name, [w - left - right, h], [left, self.frame.top_inset()], low.max(shell.floor()), dt);
        moving |= self.tray_menu.update(
            shell,
            &self.name,
            [w, h],
            [self.frame.top_inset().max(shell.thickness()), low.max(shell.floor())],
            dt,
        );
        moving |= self.toasts.update(shell, &self.name, [w - right, h], self.frame.top_inset(), dt);
        moving |= self.parcels.update(shell, &self.name, [w, h], self.frame.top_inset(), dt);
        moving |= self.shade.update(shell, &self.name, [w, h], low, dt);
        shell.panels.borrow_mut().reach = crate::panels::CARDS.map(|name| self.shade.reach(name));
        let bare = self.launcher.covers() || self.overview.seen() || shell.deserted(&self.name);
        moving |= self.tablet.update(shell, &self.name, [w, h], bare, dt);
        moving |= self.overview.update(shell, &self.name, [w, h], dt);
        moving |= self.splits.update(shell, &self.name, dt);
        moving |= self.briefs.update(shell, &self.name, dt);
        moving |= self.alarm.update(shell, dt);
        if shell.state.locked {
            self.radial.leave(shell);
        }
        moving |= self.radial.update(shell, &self.name, [w, h], dt);
        moving |= self.levels.update(
            shell,
            &self.name,
            [w - right, h],
            [self.frame.top_inset().max(shell.thickness()), low.max(shell.floor())],
            dt,
        );
        let grabbed = self.popups.open() && !shell.panels.borrow().hovering;
        // The keys come here only while something here may want them.
        let keys = if self.launcher.open() || self.power.open() || self.pen.open() || self.settings.open() || self.overview.open() || self.radial.ringed() || self.toasts.typing() || self.shade.typing(shell) {
            KeyboardInteractivity::Exclusive
        } else if self.popups.open() {
            KeyboardInteractivity::OnDemand
        } else {
            KeyboardInteractivity::None
        };
        if keys != drawn.keys {
            drawn.keys = keys;
            drawn.surface.layer().set_keyboard_interactivity(keys);
        }
        if grabbed && self.grab.is_none()
            && let Some(grabs) = grabs
        {
            let grab = grabs.create_grab(qh, crate::app::Grab);
            grab.add_surface(&drawn.surface.layer().wl_surface().clone());
            grab.commit();
            self.grab = Some(grab);
        } else if !grabbed && let Some(grab) = self.grab.take() {
            grab.destroy();
        }
        drawn.scene.clear();
        let mut passes = Vec::new();
        {
            let mut paint = Paint {
                scene: &mut drawn.scene,
                text,
                renderer,
                scale: drawn.surface.scale as f32,
                clip: None,
                origin: [0.0, 0.0],
            };
            if !alone {
                self.frame.draw(shell, &mut paint, &mut passes, w, h, &self.name);
                self.splits.draw(shell, &self.name, &mut paint);
                if self.overview.seen() {
                    let wallpaper = self.wallpaper.texture().filter(|_| shell.config.wallpaper.enabled);
                    self.overview.draw(shell, &self.name, &mut paint, &mut passes, wallpaper);
                }
                // The programs of a tablet are under everything else.
                if self.launcher.seen() && self.launcher.tablet() {
                    self.launcher.behind(self.wallpaper.texture().filter(|_| shell.config.wallpaper.enabled), [w, h], insets);
                    self.launcher.draw(shell, &mut paint, &mut passes, [w, h - low]);
                }
                self.popups.draw(shell, &mut paint, &mut passes);
                self.levels.draw(shell, &self.name, &mut paint, &mut passes);
                self.tray_menu.draw(shell, &mut paint, &mut passes);
                self.toasts.draw(shell, &mut paint, &mut passes);
                self.parcels.draw(shell, &mut paint, &mut passes);
                self.briefs.draw(shell, &mut paint, [w - right, h], self.frame.bottom_inset().max(shell.thickness()));
                if self.launcher.seen() && !self.launcher.tablet() {
                    let board = Self::board(&self.name, shell, [w, h]);
                    self.launcher.draw(shell, &mut paint, &mut passes, [w, h - board]);
                }
                if self.power.seen() {
                    self.power.draw(shell, &mut paint, &mut passes);
                }
                if self.pen.seen() {
                    self.pen.draw(shell, &mut paint, &mut passes);
                }
                if self.settings.seen() {
                    self.settings.draw(shell, &mut paint, &mut passes, [w - left - right, h], [left, self.frame.top_inset()]);
                }
                self.shade.draw(shell, &mut paint, &mut passes);
                self.tablet.draw(shell, &mut paint);
                self.radial.draw(shell, &mut paint);
            }
            self.alarm.draw(&mut paint, left + (w - left - right) / 2.0, w - left - right, if alone { 0.0 } else { insets[1].max(self.frame.top_inset()) });
        }
        let mut region = self.frame.input_region(shell, w, h);
        region.extend(self.popups.input_region(shell));
        if shell.tablet() {
            region.clear();
            region.extend(self.splits.input_region(shell, &self.name, [w, h]));
        } else {
            region.extend(self.levels.input_region(shell, &self.name));
            region.extend(self.tray_menu.input_region());
        }
        region.extend(self.toasts.input_region());
        region.extend(self.parcels.input_region());
        if self.launcher.open() || self.power.open() || self.pen.open() || self.shade.open() || self.settings.open() || self.overview.open() || self.radial.open() {
            region = vec![[0, 0, w as i32, h as i32]];
        }
        region.extend(self.tablet.input_region(shell, &self.name));
        if alone {
            region.clear();
        }
        drawn.surface.set_input(compositor, Some(&region));
        passes.push(Pass {
            output: Output::Screen,
            size: [w, h],
            origin: [0.0, 0.0],
            clear: Some([0.0; 4]),
            scene: std::mem::take(&mut drawn.scene),
        });
        let result = drawn.surface.present(renderer, display, qh, &mut passes);
        if let Some(last) = passes.last_mut() {
            drawn.scene = std::mem::take(&mut last.scene);
        }
        if moving {
            drawn.surface.damage_all();
        } else {
            drawn.last = None;
        }
        result
    }

    pub fn deadline(&self) -> Option<Instant> {
        [
            self.frame.deadline(),
            self.popups.deadline(),
            self.launcher.deadline(),
            self.toasts.deadline(),
            self.levels.deadline(),
            self.power.deadline(),
            self.pen.deadline(),
            self.settings.deadline(),
            self.tray_menu.deadline(),
            self.shade.deadline(),
            self.overview.deadline(),
            self.tablet.deadline(),
            self.splits.deadline(),
            self.radial.deadline(),
            self.settle_at,
            self.wallpaper.deadline(),
        ]
            .into_iter()
            .flatten()
            .min()
    }

    pub fn wake(&mut self, now: Instant) {
        let popups = [self.popups.deadline(), self.launcher.deadline(), self.toasts.deadline(), self.levels.deadline(), self.tray_menu.deadline(), self.shade.deadline(), self.overview.deadline(), self.tablet.deadline(), self.splits.deadline(), self.radial.deadline()]
            .into_iter()
            .flatten()
            .any(|at| at <= now);
        if self.frame.wake(now) || popups {
            self.overlay.surface.damage_all();
        }
        let back = [self.wallpaper.deadline(), self.settle_at].into_iter().flatten().any(|at| at <= now);
        if back {
            self.back.surface.damage_all();
        }
    }

    /// The size of the output, in logical pixels.
    pub fn size(&self) -> [f32; 2] {
        [self.overlay.surface.width as f32, self.overlay.surface.height as f32]
    }

    /// The overview of the windows is on the screen, or still on its way out.
    pub fn looking(&self) -> bool {
        self.overview.seen()
    }

    /// The wallpaper it shows.
    pub fn picture(&self) -> Option<chili_gfx::TextureId> {
        self.wallpaper.texture()
    }

    /// Something here moves with the clock of moving things.
    pub fn watching(&self) -> bool {
        self.frame.watching()
            || self.popups.any()
            || self.launcher.open()
            || self.toasts.any()
            || self.parcels.seen()
            || self.power.open()
            || self.pen.open()
            || self.settings.seen()
            || self.shade.seen()
            || self.overview.seen()
            || self.radial.open()
    }

    /// The clock of moving things ticked: what follows it draws again.
    pub fn ticked(&mut self) {
        if self.watching() {
            self.overlay.surface.damage_all();
        }
    }

    pub fn destroy(&mut self, renderer: &mut Renderer) {
        if let Some(grab) = self.grab.take() {
            grab.destroy();
        }
        self.popups.free(renderer);
        self.launcher.free(renderer);
        self.toasts.free(renderer);
        self.parcels.free(renderer);
        self.shade.free(renderer);
        self.levels.free(renderer);
        self.power.free(renderer);
        self.pen.free(renderer);
        self.settings.free(renderer);
        self.overview.free(renderer);
        self.tray_menu.free(renderer);
        self.wallpaper.free(renderer);
        self.back.surface.destroy(renderer);
        self.overlay.surface.destroy(renderer);
    }
}

/// Neither axis went anywhere.
fn still(horizontal: &AxisScroll, vertical: &AxisScroll) -> bool {
    [horizontal, vertical].iter().all(|a| a.absolute == 0.0 && a.discrete == 0 && a.value120 == 0)
}

/// Two fingers have left the touchpad. `App::present` ends scrolls that never were, but not with fingers.
fn lifted(horizontal: &AxisScroll, vertical: &AxisScroll, source: Option<AxisSource>) -> bool {
    still(horizontal, vertical) && (horizontal.stop || vertical.stop) && !matches!(source, Some(AxisSource::Continuous))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_fingers_that_leave_end_a_swipe() {
        let none = AxisScroll::default();
        let stop = AxisScroll { stop: true, ..none };
        let moved = AxisScroll { absolute: 3.0, ..none };
        assert!(lifted(&none, &stop, Some(AxisSource::Finger)));
        assert!(lifted(&stop, &none, None));
        assert!(!lifted(&none, &stop, Some(AxisSource::Continuous)), "somebody is here");
        assert!(!lifted(&moved, &stop, Some(AxisSource::Finger)), "one axis goes on");
        assert!(!lifted(&none, &none, Some(AxisSource::Finger)));
    }
}
