//! The picture behind the windows, on an old screen of its own that never moves by itself.

use chili_gfx::{Pass, TextureId, renderer::Renderer, shaders};

use crate::{
    shell::Shell,
    system::{icons::Picture, layers::Layers},
    ui::{
        motion::{Curve, Tween},
        paint::{Paint, Uniforms},
        tube::Tube,
    },
};

/// `Easing.InOutSine`.
const IN_OUT_SINE: Curve = Curve([0.37, 0.0, 0.63, 1.0]);

pub struct Wallpaper {
    tube: Tube,
    /// The picture in front, and the one it covers while it comes.
    front: Option<TextureId>,
    old: Option<TextureId>,
    /// The picture of somebody else, shown instead of its own. It is told anew before every frame.
    pub lent: Option<TextureId>,
    reveal: Tween,
    /// The front one taken apart: its map and what is behind its things.
    layers: Option<[TextureId; 2]>,
    cut: Option<(String, [u32; 2])>,
    /// The file shown, and the one being read, with the size it is read for.
    shown: Option<String>,
    asked: Option<(String, [u32; 2])>,
    /// The colours it was drawn with, and how strong its lines and frames were.
    drawn: ([[f32; 4]; 2], [f32; 2]),
    pub backdrop: super::backdrop::Backdrop,
    /// Somebody may see what lives on it, and it may spend the power.
    pub alive: bool,
    size: [f32; 2],
}

impl Wallpaper {
    pub fn new() -> Self {
        let mut tube = Tube::plain();
        tube.margin = 0.0;
        tube.strong = 1.0;
        tube.fault = 0.0;
        tube.old = false;
        tube.wall = true;
        Self {
            tube,
            front: None,
            old: None,
            lent: None,
            layers: None,
            cut: None,
            reveal: Tween::new(1.0, 1.1, IN_OUT_SINE),
            shown: None,
            asked: None,
            drawn: ([[0.0; 4]; 2], [0.0; 2]),
            backdrop: super::backdrop::Backdrop::new(),
            alive: false,
            size: [0.0; 2],
        }
    }

    /// The file it should show, at the size of the screen in pixels; `Some` when it has to be read.
    pub fn wanted(&mut self, shell: &Shell, size: [u32; 2]) -> Option<(String, [u32; 2])> {
        let path = shell.state.wallpaper.clone()?;
        if size[0] == 0 || size[1] == 0 {
            return None;
        }
        let want = (path, size);
        if self.asked.as_ref() == Some(&want) {
            return None;
        }
        self.asked = Some(want.clone());
        Some(want)
    }

    /// The file to take apart, if an effect needs it.
    pub fn uncut(&mut self, shell: &Shell, size: [u32; 2]) -> Option<(String, [u32; 2])> {
        let theme = &shell.theme;
        if theme.breaks() == 0.0 || size[0] == 0 || size[1] == 0 {
            return None;
        }
        let want = (self.shown.clone()?, size);
        if self.cut.as_ref() == Some(&want) {
            return None;
        }
        self.cut = Some(want.clone());
        Some(want)
    }

    /// It was taken apart.
    pub fn cut(&mut self, renderer: &mut Renderer, path: String, mut layers: Layers) {
        if self.shown.as_ref() != Some(&path) || self.cut.as_ref().map(|c| &c.0) != Some(&path) {
            return;
        }
        let mut load = |pixels: &[u8], [width, height]: [u32; 2]| {
            let texture = renderer.texture(width, height, chili_gfx::renderer::FORMAT, false).ok()?;
            if renderer.write(texture, [0, 0, width, height], pixels).is_err() {
                renderer.remove(texture);
                return None;
            }
            Some(texture)
        };
        // The large one is only for the shader.
        let map = load(&std::mem::take(&mut layers.map), [layers.across, layers.down]);
        let rest = load(&layers.rest(), [layers.width as u32, layers.height as u32]);
        self.drop_layers(renderer);
        match (map, rest) {
            (Some(map), Some(rest)) => {
                self.layers = Some([map, rest]);
                self.backdrop.cut(layers);
            }
            (one, other) => {
                for texture in [one, other].into_iter().flatten() {
                    renderer.remove(texture);
                }
            }
        }
    }

    fn drop_layers(&mut self, renderer: &mut Renderer) {
        for texture in self.layers.take().into_iter().flatten() {
            renderer.remove(texture);
        }
        self.backdrop.uncut();
    }

    /// The palette or the strength of what stands on it changed since it was drawn.
    pub fn recoloured(&mut self, shell: &Shell) -> bool {
        let now = ([shell.theme.surface, shell.theme.accent], [shell.theme.wall_crt(), shell.theme.vision()]);
        if now == self.drawn {
            return false;
        }
        self.drawn = now;
        true
    }

    /// A picture was read.
    pub fn arrived(&mut self, renderer: &mut Renderer, path: String, picture: Option<Picture>) {
        if self.asked.as_ref().map(|a| &a.0) != Some(&path) {
            return;
        }
        let Some(p) = picture else {
            return;
        };
        let Ok(texture) = renderer.texture(p.width, p.height, chili_gfx::renderer::FORMAT, false) else {
            return;
        };
        if renderer.write(texture, [0, 0, p.width, p.height], &p.pixels).is_err() {
            renderer.remove(texture);
            return;
        }
        if let Some(old) = self.old.take() {
            renderer.remove(old);
        }
        let first = self.front.is_none();
        if self.shown.as_ref() != Some(&path) {
            self.drop_layers(renderer);
        }
        self.old = self.front.replace(texture);
        let same = self.shown.as_ref() == Some(&path);
        self.shown = Some(path);
        if first || same {
            // A new size of the same picture, or the first one: no show.
            if let Some(old) = self.old.take() {
                renderer.remove(old);
            }
            self.reveal.jump(1.0);
        } else {
            self.reveal.jump(0.0);
            self.reveal.set(1.0);
        }
    }

    /// The picture shown now.
    pub fn texture(&self) -> Option<TextureId> {
        self.lent.or(self.front)
    }

    pub fn deadline(&self) -> Option<std::time::Instant> {
        self.backdrop.due
    }

    pub fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        let busy = self.reveal.step(dt);
        if self.size[0] > 0.0 {
            self.backdrop.update(shell, self.size, self.alive);
        }
        self.tube.step(dt, &shell.theme) || busy
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, size: [f32; 2], renderer_done: &mut Vec<TextureId>) {
        if !self.reveal.moving()
            && let Some(old) = self.old.take()
        {
            renderer_done.push(old);
        }
        let theme = &shell.theme;
        let front = self.lent.or(self.front);
        let old = self.old;
        let progress = self.reveal.value;
        let moving = self.reveal.moving();
        self.size = size;
        let backdrop = &self.backdrop;
        let layers = self.layers;
        self.tube.draw(paint, passes, theme, &shell.look, [0.0, 0.0, size[0], size[1]], |paint, _| {
            let all = [0.0, 0.0, size[0], size[1]];
            paint.rect(all, theme.surface, 0.0);
            if moving {
                if let Some(old) = old {
                    paint.image(old, all, 0.0, 1.0);
                }
                if let Some(front) = front {
                    let mut u = Uniforms::new(1.0);
                    u.float(progress).vec2(size).vec4(theme.accent);
                    paint.effect("reveal", shaders::REVEAL_FRAG, all, &mut u, [Some(front), None, None, None]);
                }
            } else if let Some(front) = front {
                match layers.filter(|_| backdrop.apart()) {
                    Some(layers) => backdrop.draw_layers(theme, paint, front, layers),
                    None => paint.image(front, all, 0.0, 1.0),
                }
            }
            if !moving {
                backdrop.draw(theme, paint, front);
            }
        });
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        self.drop_layers(renderer);
        for texture in [self.front.take(), self.old.take()].into_iter().flatten() {
            renderer.remove(texture);
        }
        self.tube.free(renderer);
    }
}
