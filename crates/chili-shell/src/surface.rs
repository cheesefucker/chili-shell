use std::ffi::c_void;

use anyhow::Result;
use chili_gfx::{Damage, Pass, Renderer, Target};
use smithay_client_toolkit::{
    compositor::{FrameCallbackData, Region},
    reexports::client::{Proxy, QueueHandle, protocol::wl_surface::WlSurface},
    session_lock::SessionLockSurface,
    shell::{WaylandSurface, wlr_layer::LayerSurface},
};

/// What the surface is to the compositor.
pub enum Role {
    Layer(LayerSurface),
    /// It covers an output while the session is locked.
    Lock(SessionLockSurface),
}

use crate::app::App;

/// A layer surface drawn by Vulkan, which draws only when asked and only as fast as the
/// compositor shows the frames.
pub struct Surface {
    pub role: Role,
    pub target: Option<Target>,
    /// Logical size, as the compositor configured it.
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub configured: bool,
    /// A frame callback is on its way: the next frame waits for it.
    pub waiting: bool,
    /// Something changed and a frame is needed.
    pub dirty: bool,
    /// What changed since the last frame; `None` for everything.
    pub damage: Damage,
}

impl Surface {
    pub fn new(layer: LayerSurface) -> Self {
        Self::with_role(Role::Layer(layer))
    }

    pub fn lock(surface: SessionLockSurface) -> Self {
        Self::with_role(Role::Lock(surface))
    }

    fn with_role(role: Role) -> Self {
        Self {
            role,
            target: None,
            width: 0,
            height: 0,
            scale: 1.0,
            configured: false,
            waiting: false,
            dirty: true,
            damage: None,
        }
    }

    pub fn wl(&self) -> &WlSurface {
        match &self.role {
            Role::Layer(layer) => layer.wl_surface(),
            Role::Lock(lock) => lock.wl_surface(),
        }
    }

    /// The layer surface; every surface but those of the lock is one.
    pub fn layer(&self) -> &LayerSurface {
        match &self.role {
            Role::Layer(layer) => layer,
            Role::Lock(_) => panic!("a surface of the lock is not a layer"),
        }
    }

    pub fn is(&self, surface: &WlSurface) -> bool {
        self.wl() == surface
    }

    pub fn buffer_size(&self) -> (u32, u32) {
        (
            (self.width as f64 * self.scale).round() as u32,
            (self.height as f64 * self.scale).round() as u32,
        )
    }

    #[allow(dead_code)] // kept for a part still to come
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
        if target.render(renderer, passes, scale, &damage)? {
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
    }
}
