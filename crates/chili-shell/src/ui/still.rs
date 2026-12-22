//! Something that moves as a whole: its picture goes over the screen in every frame, and what is
//! in it is drawn anew only a few times in a second. Nobody sees that while it moves.

use std::time::{Duration, Instant};

use chili_gfx::{Output, Pass, Scene, renderer::Renderer};

use super::{paint::Paint, tube::Canvas};

/// The picture grows by steps of so many pixels, so that a new height does not need a new one.
const STEP: u32 = 64;

/// So long the picture stays as it is.
const REST: Duration = Duration::from_millis(50);

/// What the picture was drawn from.
struct Kept {
    scene: Scene,
    /// The pictures inside of it.
    passes: Vec<Pass>,
    scale: f32,
    lost: u64,
    written: u64,
    pixels: (u32, u32),
    at: Instant,
}

#[derive(Default)]
pub struct Still {
    canvas: Canvas,
    kept: Option<Kept>,
}

impl Still {
    /// Draws `content`, which begins at 0, 0, in `rect` with a `margin` around it for its shadow.
    pub fn draw(
        &mut self,
        paint: &mut Paint,
        passes: &mut Vec<Pass>,
        rect: [f32; 4],
        margin: f32,
        content: impl FnOnce(&mut Paint, &mut Vec<Pass>),
    ) {
        let scale = paint.scale;
        let long = |v: f32| (((v + 2.0 * margin) * scale).ceil().max(1.0) as u32).next_multiple_of(STEP);
        let pixels = (long(rect[2]), long(rect[3]));
        let picture = self.canvas.ensure(paint.renderer, pixels.0, pixels.1);
        let size = [pixels.0 as f32 / scale, pixels.1 as f32 / scale];
        let put = |paint: &mut Paint| paint.image(picture, [rect[0] - margin, rect[1] - margin, size[0], size[1]], 0.0, 1.0);
        let lost = paint.renderer.lost;
        if self.kept.as_ref().is_some_and(|k| k.scale == scale && k.lost == lost && k.pixels == pixels && k.at.elapsed() < REST) {
            put(paint);
            return;
        }
        let mut scene = Scene::default();
        let mut inside = Vec::new();
        let mut inner = Paint { scene: &mut scene, text: paint.text, renderer: paint.renderer, scale, clip: None, origin: [0.0, 0.0] };
        content(&mut inner, &mut inside);
        let written = paint.renderer.written;
        let same = self.kept.as_ref().is_some_and(|k| {
            k.scale == scale && k.lost == lost && k.written == written && k.pixels == pixels && k.scene == scene && k.passes == inside
        });
        if let Some(kept) = self.kept.as_mut().filter(|_| same) {
            kept.at = Instant::now();
        } else {
            passes.extend(inside.iter().cloned());
            passes.push(Pass { output: Output::Texture(picture), size, origin: [-margin, -margin], clear: Some([0.0; 4]), scene: scene.clone() });
            self.kept = Some(Kept { scene, passes: inside, scale, lost, written, pixels, at: Instant::now() });
        }
        put(paint);
    }

    /// It stands: it is drawn right on the screen again.
    pub fn rest(&mut self) {
        self.kept = None;
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        self.kept = None;
        self.canvas.free(renderer);
    }
}
