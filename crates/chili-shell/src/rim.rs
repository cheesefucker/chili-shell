//! The rim of a screen that is seen on another computer: whoever sits here knows of it. It lies above
//! everything, also above a film, and the video leaves out just as much of the screen as it takes.

use std::ffi::c_void;

use chili_gfx::{Output, Pass, Renderer, Scene};
use chili_ipc::link::{Links, RIM};
use smithay_client_toolkit::{
    reexports::client::{QueueHandle, protocol::wl_surface::WlSurface},
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer},
    },
};

use crate::{
    app::App,
    surface::Surface,
    ui::{
        paint::Paint,
        text::Text,
        theme::{Theme, mix},
    },
};

#[derive(Default)]
pub struct Rim {
    /// The four sides, or none.
    sides: Vec<Surface>,
    output: String,
    /// The other computer works here, and does not only look.
    held: bool,
}

/// Whether the hands of the one who sees this screen are here.
fn held(links: &Links) -> bool {
    links.watcher.as_ref().is_some_and(|w| links.guest.as_ref() == Some(&w.id))
}

impl Rim {
    pub fn surface_mut(&mut self, wl: &WlSurface) -> Option<&mut Surface> {
        self.sides.iter_mut().find(|s| s.is(wl))
    }

    pub fn owns(&self, wl: &WlSurface) -> bool {
        self.sides.iter().any(|s| s.is(wl))
    }

    pub fn closed(&mut self, wl: &WlSurface, renderer: &mut Renderer) {
        self.sides.extract_if(.., |s| s.is(wl)).for_each(|mut s| s.destroy(renderer));
    }

    pub fn sync(app: &mut App, qh: &QueueHandle<App>) {
        let wanted = app.shell.links.watcher.as_ref().map(|w| w.screen.clone()).unwrap_or_default();
        if app.edges.rim.output != wanted {
            app.edges.rim.sides.drain(..).for_each(|mut s| s.destroy(&mut app.renderer));
            app.edges.rim.output.clear();
            if let Some(output) = app.screens.iter().find(|s| s.name == wanted).map(|s| s.output.clone()) {
                let (across, down) = (Anchor::LEFT | Anchor::RIGHT, Anchor::TOP | Anchor::BOTTOM);
                let sides = [(Anchor::TOP | across, (0, RIM)), (Anchor::BOTTOM | across, (0, RIM)), (Anchor::LEFT | down, (RIM, 0)), (Anchor::RIGHT | down, (RIM, 0))];
                for (anchor, size) in sides {
                    let surface = app.layer_surface(qh, &output, Layer::Overlay, "chili-rim", anchor);
                    surface.layer().set_size(size.0, size.1);
                    surface.layer().set_exclusive_zone(-1);
                    surface.layer().set_keyboard_interactivity(KeyboardInteractivity::None);
                    surface.set_input(&app.compositor, Some(&[]));
                    surface.layer().commit();
                    app.edges.rim.sides.push(surface);
                }
                app.edges.rim.output = wanted;
            }
        }
        let held = held(&app.shell.links);
        if app.edges.rim.held != held {
            app.edges.rim.held = held;
            app.edges.rim.sides.iter_mut().for_each(Surface::damage_all);
        }
    }

    pub fn draw(&mut self, theme: &Theme, text: &mut Text, renderer: &mut Renderer, display: *mut c_void, qh: &QueueHandle<App>) {
        let color = if self.held { theme.accent } else { mix(theme.surface, theme.accent, 0.45) };
        for side in self.sides.iter_mut().filter(|s| s.ready()) {
            let size = [side.width as f32, side.height as f32];
            let mut scene = Scene::default();
            let mut paint = Paint { scene: &mut scene, text, renderer, scale: side.scale as f32, clip: None, origin: [0.0; 2] };
            paint.rect([0.0, 0.0, size[0], size[1]], color, 0.0);
            let mut passes = [Pass { output: Output::Screen, size, origin: [0.0; 2], clear: Some([0.0; 4]), scene }];
            if let Err(error) = side.present(renderer, display, qh, &mut passes) {
                log::error!("cannot draw the rim: {error:#}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use chili_ipc::link::Watcher;

    use super::*;

    #[test]
    fn only_the_hands_of_who_sees_it_count() {
        let mut links = Links { guest: Some("a".into()), ..Links::default() };
        assert!(!held(&links));
        links.watcher = Some(Watcher { id: "b".into(), screen: "DP-1".into() });
        assert!(!held(&links));
        links.guest = Some("b".into());
        assert!(held(&links));
    }
}
