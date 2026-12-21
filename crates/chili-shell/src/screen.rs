use std::ffi::c_void;

use anyhow::Result;
use chili_gfx::{Output, Pass, Quad, Renderer, Scene};
use smithay_client_toolkit::{
    reexports::{
        client::{
            QueueHandle,
            protocol::{wl_output::WlOutput, wl_surface::WlSurface},
        },
        protocols::wp::{
            fractional_scale::v1::client::wp_fractional_scale_v1::WpFractionalScaleV1,
            viewporter::client::wp_viewport::WpViewport,
        },
    },
    seat::pointer::{PointerEvent, PointerEventKind},
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface},
    },
};

use crate::{app::App, surface::Surface};

/// Everything the shell shows on one output.
pub struct Screen {
    pub output: WlOutput,
    pub name: String,
    overlay: Surface,
    viewport: Option<WpViewport>,
    _scale: Option<WpFractionalScaleV1>,
    pointer: Option<(f64, f64)>,
    scene: Scene,
}

impl Screen {
    pub fn new(app: &App, qh: &QueueHandle<App>, output: WlOutput, name: String) -> Self {
        let (overlay, viewport, scale) =
            app.layer_surface(qh, &output, Layer::Overlay, "chili-shell", Anchor::all());
        overlay.layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        overlay.layer.set_exclusive_zone(-1);
        overlay.set_input(&app.compositor, Some(&[]));
        overlay.layer.commit();
        Self {
            output,
            name,
            overlay,
            viewport,
            _scale: scale,
            pointer: None,
            scene: Scene::default(),
        }
    }

    pub fn owns(&self, wl: &WlSurface) -> bool {
        self.overlay.is(wl)
    }

    pub fn surface_mut(&mut self, wl: &WlSurface) -> Option<&mut Surface> {
        self.overlay.is(wl).then_some(&mut self.overlay)
    }

    pub fn configure(&mut self, wl: &WlSurface, size: (u32, u32)) {
        let viewport = self.viewport.clone();
        if let Some(surface) = self.surface_mut(wl) {
            surface.width = size.0;
            surface.height = size.1;
            surface.configured = true;
            surface.damage_all();
            if let Some(viewport) = viewport {
                viewport.set_destination(size.0 as i32, size.1 as i32);
            }
        }
    }

    pub fn closed(&mut self, layer: &LayerSurface, renderer: &mut Renderer) {
        if self.overlay.is(layer.wl_surface()) {
            self.overlay.destroy(renderer);
        }
    }

    pub fn pointer(&mut self, event: &PointerEvent) {
        if !self.overlay.is(&event.surface) {
            return;
        }
        match event.kind {
            PointerEventKind::Leave { .. } => self.pointer = None,
            _ => self.pointer = Some(event.position),
        }
        self.overlay.damage_all();
    }

    pub fn draw(
        &mut self,
        renderer: &mut Renderer,
        display: *mut c_void,
        qh: &QueueHandle<App>,
        time: f32,
    ) -> Result<()> {
        if !self.overlay.ready() {
            return Ok(());
        }
        let w = self.overlay.width as f32;
        let h = self.overlay.height as f32;
        self.scene.clear();
        let edge = [0.71, 0.93, 1.0, 1.0];
        let t = 8.0;
        let pulse = 0.5 + 0.5 * (time * 2.0).sin();
        self.scene.quad(None, Quad::plate([0.0, 0.0, w, t], edge, 0.0));
        self.scene.quad(None, Quad::plate([0.0, h - t, w, t], edge, 0.0));
        self.scene.quad(None, Quad::plate([0.0, 0.0, t, h], edge, 0.0));
        self.scene.quad(None, Quad::plate([w - t, 0.0, t, h], edge, 0.0));
        let mut plate = Quad::plate(
            [w / 2.0 - 200.0, h / 2.0 - 60.0, 400.0, 120.0],
            [0.02, 0.03, 0.05, 0.85],
            14.0,
        );
        plate.line = [1.0, 0.18, 0.49, pulse];
        plate.shape[1] = 2.0;
        self.scene.quad(None, plate);
        let mut passes = [Pass {
            output: Output::Screen,
            size: [w, h],
            origin: [0.0, 0.0],
            clear: Some([0.0; 4]),
            scene: std::mem::take(&mut self.scene),
        }];
        let result = self.overlay.present(renderer, display, qh, &mut passes);
        self.scene = std::mem::take(&mut passes[0].scene);
        // A test: the plate breathes.
        self.overlay.damage([w / 2.0 - 202.0, h / 2.0 - 62.0, 404.0, 124.0]);
        result
    }

    pub fn destroy(&mut self, renderer: &mut Renderer) {
        self.overlay.destroy(renderer);
    }
}
