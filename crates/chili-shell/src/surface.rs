use std::ffi::c_void;

use anyhow::Result;
use chili_gfx::{Damage, Pass, Renderer, Target};
use smithay_client_toolkit::{
    compositor::{FrameCallbackData, Region},
    reexports::{
        client::{Proxy, QueueHandle, protocol::wl_surface::WlSurface},
        protocols::wp::{
            fractional_scale::v1::client::wp_fractional_scale_v1::WpFractionalScaleV1,
            viewporter::client::wp_viewport::WpViewport,
        },
    },
    session_lock::SessionLockSurface,
    shell::{WaylandSurface, wlr_layer::LayerSurface},
};

/// What the surface is to the compositor.
pub enum Role {
    Layer(LayerSurface),
    /// It covers an output while the session is locked.
    Lock(SessionLockSurface),
    /// It hangs on the pointer while something is dragged.
    Plain(WlSurface),
}

use crate::app::{App, Ignore, ScaleOf};

/// A layer surface drawn by Vulkan, which draws only when asked and only as fast as the
/// compositor shows the frames.
pub struct Surface {
    pub role: Role,
    pub target: Option<Target>,
    /// Logical size, as the compositor configured it.
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    /// Puts the pixels of its buffer into its logical size.
    viewport: Option<WpViewport>,
    /// Tells the scale of its output.
    fraction: Option<WpFractionalScaleV1>,
    pub configured: bool,
    /// A frame callback is on its way: the next frame waits for it.
    pub waiting: bool,
    /// Something changed and a frame is needed.
    pub dirty: bool,
    /// What changed since the last frame; `None` for everything.
    pub damage: Damage,
    /// Where it feels the pointer and fingers; `None` for everywhere.
    felt: std::cell::RefCell<Option<Vec<[i32; 4]>>>,
}

impl Surface {
    pub fn new(app: &App, qh: &QueueHandle<App>, layer: LayerSurface) -> Self {
        Self::with_role(app, qh, Role::Layer(layer))
    }

    pub fn lock(app: &App, qh: &QueueHandle<App>, surface: SessionLockSurface) -> Self {
        Self::with_role(app, qh, Role::Lock(surface))
    }

    pub fn plain(app: &App, qh: &QueueHandle<App>, surface: WlSurface) -> Self {
        Self::with_role(app, qh, Role::Plain(surface))
    }

    fn with_role(app: &App, qh: &QueueHandle<App>, role: Role) -> Self {
        let wl = match &role {
            Role::Layer(layer) => layer.wl_surface(),
            Role::Lock(lock) => lock.wl_surface(),
            Role::Plain(wl) => wl,
        };
        let viewport = app.viewporter.as_ref().map(|v| v.get_viewport(wl, qh, Ignore));
        let fraction = app.fractional.as_ref().map(|f| f.get_fractional_scale(wl, qh, ScaleOf(wl.clone())));
        Self {
            viewport,
            fraction,
            role,
            target: None,
            width: 0,
            height: 0,
            scale: 1.0,
            configured: false,
            waiting: false,
            dirty: true,
            damage: None,
            felt: Default::default(),
        }
    }

    pub fn wl(&self) -> &WlSurface {
        match &self.role {
            Role::Layer(layer) => layer.wl_surface(),
            Role::Lock(lock) => lock.wl_surface(),
            Role::Plain(wl) => wl,
        }
    }

    /// The layer surface; every surface but those of the lock and of the pointer is one.
    pub fn layer(&self) -> &LayerSurface {
        match &self.role {
            Role::Layer(layer) => layer,
            Role::Lock(_) | Role::Plain(_) => panic!("this surface is not a layer"),
        }
    }

    pub fn is(&self, surface: &WlSurface) -> bool {
        self.wl() == surface
    }

    /// The compositor gave it this size.
    pub fn configure(&mut self, size: (u32, u32)) {
        self.width = size.0;
        self.height = size.1;
        self.configured = true;
        self.damage_all();
        if let Some(viewport) = self.viewport.as_ref().filter(|_| size.0 > 0 && size.1 > 0) {
            viewport.set_destination(size.0 as i32, size.1 as i32);
        }
    }

    pub fn buffer_size(&self) -> (u32, u32) {
        (
            (self.width as f64 * self.scale).round() as u32,
            (self.height as f64 * self.scale).round() as u32,
        )
    }

    /// Marks a logical rectangle as changed.
    pub fn damage(&mut self, rect: [f32; 4]) {
        self.dirty = true;
        if let Some(rects) = self.damage.as_mut() {
            rects.push(rect);
        }
    }

    pub fn damage_all(&mut self) {
        self.dirty = true;
        self.damage = None;
    }

    /// Where the pointer and fingers are felt; `None` for everywhere.
    pub fn set_input(&self, compositor: &smithay_client_toolkit::compositor::CompositorState, rects: Option<&[[i32; 4]]>) {
        *self.felt.borrow_mut() = rects.map(<[_]>::to_vec);
        match rects {
            None => self.wl().set_input_region(None),
            Some(rects) => {
                if let Ok(region) = Region::new(compositor) {
                    for r in rects {
                        region.add(r[0], r[1], r[2], r[3]);
                    }
                    self.wl().set_input_region(Some(region.wl_region()));
                }
            }
        }
    }

    /// Whether a finger at this point is for it.
    pub fn takes(&self, [x, y]: [f32; 2]) -> bool {
        let rects = self.felt.borrow();
        let within = |r: &[i32; 4]| x >= r[0] as f32 && y >= r[1] as f32 && x < (r[0] + r[2]) as f32 && y < (r[1] + r[3]) as f32;
        self.configured && within(&[0, 0, self.width as i32, self.height as i32]) && rects.as_ref().is_none_or(|rects| rects.iter().any(within))
    }

    pub fn ready(&self) -> bool {
        self.configured && self.dirty && !self.waiting && self.width > 0 && self.height > 0
    }

    /// Draws the passes, the last one on the surface itself.
    pub fn present(
        &mut self,
        renderer: &mut Renderer,
        display: *mut c_void,
        qh: &QueueHandle<App>,
        passes: &mut [Pass],
    ) -> Result<()> {
        if self.target.is_none() {
            let surface = self.wl().id().as_ptr() as *mut c_void;
            self.target = Some(Target::new(renderer, display, surface)?);
        }
        let (width, height) = self.buffer_size();
        let scale = self.scale as f32;
        let damage = self.damage.take();
        self.damage = Some(Vec::new());
        self.dirty = false;
        let surface = self.wl().clone();
        let target = self.target.as_mut().expect("made above");
        target.resize(width, height);
        // The callback goes with the commit that the present makes.
        surface.frame(qh, FrameCallbackData(surface.clone()));
        let came = target.render(renderer, passes, scale, &damage);
        if !matches!(came, Ok(true)) {
            renderer.lost += 1;
        }
        if came? {
            self.waiting = true;
        } else {
            self.dirty = true;
            self.damage = None;
        }
        Ok(())
    }

    pub fn destroy(&mut self, renderer: &mut Renderer) {
        if let Some(target) = self.target.take() {
            target.destroy(renderer);
        }
        if let Some(viewport) = self.viewport.take() {
            viewport.destroy();
        }
        if let Some(fraction) = self.fraction.take() {
            fraction.destroy();
        }
    }
}
