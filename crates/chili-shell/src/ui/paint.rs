use chili_gfx::{NO_CLIP, PICTURE, Quad, Renderer, SHADOW, Scene, TextureId};

use super::{
    text::{Font, Layout, Text},
    theme::Color,
};

/// The block of a Qt shader effect, written by the rules of std140.
pub struct Uniforms {
    pub bytes: Vec<u8>,
}

impl Uniforms {
    /// Starts with `qt_Matrix`, filled in by the renderer, and `qt_Opacity`.
    pub fn new(opacity: f32) -> Self {
        let mut u = Self {
            bytes: vec![0; 64],
        };
        u.float(opacity);
        u
    }

    fn align(&mut self, to: usize) {
        while self.bytes.len() % to != 0 {
            self.bytes.push(0);
        }
    }

    pub fn float(&mut self, v: f32) -> &mut Self {
        self.align(4);
        self.bytes.extend_from_slice(&v.to_ne_bytes());
        self
    }

    pub fn vec2(&mut self, v: [f32; 2]) -> &mut Self {
        self.align(8);
        for x in v {
            self.bytes.extend_from_slice(&x.to_ne_bytes());
        }
        self
    }

    pub fn vec4(&mut self, v: [f32; 4]) -> &mut Self {
        self.align(16);
        for x in v {
            self.bytes.extend_from_slice(&x.to_ne_bytes());
        }
        self
    }

    /// Column by column.
    pub fn mat4(&mut self, m: [f32; 16]) -> &mut Self {
        self.align(16);
        for x in m {
            self.bytes.extend_from_slice(&x.to_ne_bytes());
        }
        self
    }

    pub fn finish(&mut self) -> &[u8] {
        self.align(16);
        &self.bytes
    }
}

/// Draws into a scene, in logical pixels.
pub struct Paint<'a> {
    pub scene: &'a mut Scene,
    pub text: &'a mut Text,
    pub renderer: &'a mut Renderer,
    pub scale: f32,
    /// `[x, y, w, h]`, on the surface.
    pub clip: Option<[f32; 4]>,
    /// Where the point 0, 0 of what is drawn now is on the surface.
    pub origin: [f32; 2],
}

impl Paint<'_> {
    fn clip_bounds(&self) -> [f32; 4] {
        self.clip
            .map_or(NO_CLIP, |c| [c[0], c[1], c[0] + c[2], c[1] + c[3]])
    }

    fn at(&self, rect: [f32; 4]) -> [f32; 4] {
        [rect[0] + self.origin[0], rect[1] + self.origin[1], rect[2], rect[3]]
    }

    /// Draws with the point 0, 0 moved to a point.
    pub fn with_origin<R>(&mut self, at: [f32; 2], draw: impl FnOnce(&mut Self) -> R) -> R {
        let old = self.origin;
        self.origin = [old[0] + at[0], old[1] + at[1]];
        let result = draw(self);
        self.origin = old;
        result
    }

    pub fn with_clip<R>(&mut self, clip: [f32; 4], draw: impl FnOnce(&mut Self) -> R) -> R {
        let clip = self.at(clip);
        let old = self.clip;
        self.clip = Some(match old {
            Some(o) => {
                let x0 = o[0].max(clip[0]);
                let y0 = o[1].max(clip[1]);
                let x1 = (o[0] + o[2]).min(clip[0] + clip[2]);
                let y1 = (o[1] + o[3]).min(clip[1] + clip[3]);
                [x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)]
            }
            None => clip,
        });
        let result = draw(self);
        self.clip = old;
        result
    }

    pub fn rect(&mut self, rect: [f32; 4], color: Color, radius: f32) {
        if color[3] <= 0.0 {
            return;
        }
        let mut quad = Quad::plate(self.at(rect), color, radius);
        quad.clip = self.clip_bounds();
        self.scene.quad(None, quad);
    }

    /// A plate with an edge drawn inside it.
    pub fn outline(&mut self, rect: [f32; 4], fill: Color, line: Color, width: f32, radius: f32) {
        let mut quad = Quad::plate(self.at(rect), fill, radius);
        quad.line = line;
        quad.shape[1] = width;
        quad.clip = self.clip_bounds();
        self.scene.quad(None, quad);
    }

    #[allow(dead_code)] // kept for a part still to come
    pub fn shadow(&mut self, rect: [f32; 4], color: Color, radius: f32, soft: f32) {
        let mut quad = Quad::plate(self.at(rect), color, radius);
        quad.shape[2] = soft;
        quad.shape[3] = SHADOW;
        quad.clip = self.clip_bounds();
        self.scene.quad(None, quad);
    }

    pub fn image(&mut self, texture: TextureId, rect: [f32; 4], radius: f32, opacity: f32) {
        self.image_part(texture, rect, [0.0, 0.0, 1.0, 1.0], radius, opacity);
    }

    pub fn image_part(
        &mut self,
        texture: TextureId,
        rect: [f32; 4],
        uv: [f32; 4],
        radius: f32,
        opacity: f32,
    ) {
        let quad = Quad {
            rect: self.at(rect),
            uv,
            color: [1.0, 1.0, 1.0, opacity],
            line: [0.0; 4],
            shape: [radius, 0.0, 0.0, PICTURE],
            clip: self.clip_bounds(),
        };
        self.scene.quad(Some(texture), quad);
    }

    pub fn layout(&mut self, text: &str, font: Font, width: Option<f32>) -> std::rc::Rc<Layout> {
        self.text.layout(text, font, width, self.scale)
    }

    pub fn measure(&mut self, text: &str, font: Font) -> [f32; 2] {
        let layout = self.layout(text, font, None);
        [layout.width, layout.height]
    }

    pub fn draw_layout(&mut self, layout: &Layout, x: f32, y: f32, color: Color) {
        let clip = self.clip;
        self.text
            .draw(self.renderer, self.scene, layout, x + self.origin[0], y + self.origin[1], color, clip);
    }

    /// Writes text with its top left corner at a point and returns its size.
    pub fn label(&mut self, text: &str, font: Font, x: f32, y: f32, color: Color) -> [f32; 2] {
        let layout = self.layout(text, font, None);
        self.draw_layout(&layout, x, y, color);
        [layout.width, layout.height]
    }

    #[allow(dead_code)] // kept for a part still to come
    /// Text wrapped to a width.
    pub fn paragraph(
        &mut self,
        text: &str,
        font: Font,
        x: f32,
        y: f32,
        width: f32,
        color: Color,
    ) -> [f32; 2] {
        let layout = self.layout(text, font, Some(width));
        self.draw_layout(&layout, x, y, color);
        [layout.width, layout.height]
    }

    /// Text centred in a rectangle.
    /// The text cut with an ellipsis so that it fits into `width`.
    pub fn elided(&mut self, text: &str, font: Font, width: f32) -> String {
        if self.measure(text, font)[0] <= width {
            return text.to_owned();
        }
        let chars: Vec<char> = text.chars().collect();
        let (mut low, mut high) = (0, chars.len());
        while low < high {
            let mid = (low + high).div_ceil(2);
            let cut: String = chars[..mid].iter().collect::<String>() + "…";
            if self.measure(&cut, font)[0] <= width {
                low = mid;
            } else {
                high = mid - 1;
            }
        }
        chars[..low].iter().collect::<String>().trim_end().to_owned() + "…"
    }

    pub fn centered(&mut self, text: &str, font: Font, rect: [f32; 4], color: Color) {
        let layout = self.layout(text, font, None);
        let x = rect[0] + (rect[2] - layout.width) / 2.0;
        let y = rect[1] + (rect[3] - layout.height) / 2.0;
        self.draw_layout(&layout, x, y, color);
    }

    /// An effect with its own vertex shader over a grid of columns and rows.
    pub fn grid(
        &mut self,
        name: &'static str,
        shaders: (&[u8], &[u8]),
        cells: (u32, u32),
        rect: [f32; 4],
        uniforms: &mut Uniforms,
    ) {
        match self.renderer.grid_effect(name, shaders.0, shaders.1, cells) {
            Ok(effect) => {
                let clip = self.clip;
                let rect = self.at(rect);
                self.scene.effect(effect, rect, uniforms.finish(), [None; 4], clip);
            }
            Err(error) => log::error!("{error:#}"),
        }
    }

    pub fn effect(
        &mut self,
        name: &'static str,
        code: &[u8],
        rect: [f32; 4],
        uniforms: &mut Uniforms,
        textures: [Option<TextureId>; 4],
    ) {
        match self.renderer.effect(name, code) {
            Ok(effect) => {
                let clip = self.clip;
                let rect = self.at(rect);
                self.scene
                    .effect(effect, rect, uniforms.finish(), textures, clip);
            }
            Err(error) => log::error!("{error:#}"),
        }
    }
}
