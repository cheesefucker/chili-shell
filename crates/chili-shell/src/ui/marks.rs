use chili_gfx::{TextureId, shaders};

use super::{
    paint::{Paint, Uniforms},
    theme::{Color, DOT, Theme},
};

/// A field of dots drawn by a shader of `chili-gfx/shaders`, with the block every such shader has.
pub struct Marks {
    pub shader: &'static str,
    pub dot: f32,
    pub opacity: f32,
    pub back: Color,
    pub low: Color,
    pub dim: Color,
    pub ink: Color,
    pub fill: Color,
    pub hot: Color,
    pub textures: [Option<TextureId>; 4],
}

impl Marks {
    pub fn new(theme: &Theme, shader: &'static str) -> Self {
        Self {
            shader,
            dot: DOT,
            opacity: 1.0,
            back: theme.surface,
            low: theme.low,
            dim: theme.text_dim,
            ink: theme.text,
            fill: theme.text,
            hot: theme.accent,
            textures: [None; 4],
        }
    }

    pub fn dot(mut self, dot: f32) -> Self {
        self.dot = dot;
        self
    }

    pub fn fill(mut self, fill: Color) -> Self {
        self.fill = fill;
        self
    }

    pub fn ink(mut self, ink: Color) -> Self {
        self.ink = ink;
        self
    }

    #[allow(dead_code)] // kept for a part still to come
    pub fn dim(mut self, dim: Color) -> Self {
        self.dim = dim;
        self
    }

    #[allow(dead_code)] // kept for a part still to come
    pub fn hot(mut self, hot: Color) -> Self {
        self.hot = hot;
        self
    }

    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    pub fn texture(mut self, binding: usize, texture: TextureId) -> Self {
        self.textures[binding - 1] = Some(texture);
        self
    }

    /// Draws over `rect`; `extra` writes the shader's own fields, in the order of its block.
    pub fn draw(&self, paint: &mut Paint, rect: [f32; 4], extra: impl FnOnce(&mut Uniforms)) {
        if rect[2] <= 0.0 || rect[3] <= 0.0 || self.opacity <= 0.0 {
            return;
        }
        let Some(code) = shaders::by_name(&format!("{}.frag", self.shader)) else {
            log::error!("no shader {}", self.shader);
            return;
        };
        let mut u = Uniforms::new(self.opacity);
        u.float(self.dot)
            .vec2([rect[2], rect[3]])
            .vec4(self.back)
            .vec4(self.low)
            .vec4(self.dim)
            .vec4(self.ink)
            .vec4(self.fill)
            .vec4(self.hot);
        extra(&mut u);
        paint.effect(self.shader, code, rect, &mut u, self.textures);
    }
}

/// The plate of everything that floats over the windows: a lattice and a shadow.
#[derive(Debug, Clone, Copy)]
pub struct Plate {
    pub bright: bool,
    /// Lifts it from what is behind.
    pub raised: bool,
    /// Without the lattice and the waves.
    pub quiet: bool,
    pub corner: Option<f32>,
    pub opacity: f32,
}

impl Default for Plate {
    fn default() -> Self {
        Self {
            bright: false,
            raised: true,
            quiet: false,
            corner: None,
            opacity: 1.0,
        }
    }
}

impl Plate {
    pub fn quiet() -> Self {
        Self {
            quiet: true,
            ..Self::default()
        }
    }

    pub fn draw(&self, paint: &mut Paint, theme: &Theme, drift: f32, rect: [f32; 4]) {
        let corner = self.corner.unwrap_or(super::theme::CORNER.min(rect[3] / 3.0));
        if self.raised {
            let room = 44.0;
            Marks::new(theme, "shade").dot(1.0).opacity(self.opacity).draw(
                paint,
                [rect[0] - room, rect[1] - room, rect[2] + 2.0 * room, rect[3] + 2.0 * room],
                |u| {
                    u.float(corner).float(room);
                },
            );
        }
        Marks::new(theme, "plate").dot(1.0).opacity(self.opacity).draw(paint, rect, |u| {
            u.float(if self.quiet { 0.0 } else { drift })
                .float(if self.bright { 1.0 } else { 0.0 })
                .float(corner)
                .float(if self.raised { 2.0 } else { 1.0 })
                .float(if self.quiet { 1.0 } else { 0.0 });
        });
    }
}

/// The plane of what is chosen or works now. Contours run through it.
pub fn charge(paint: &mut Paint, theme: &Theme, drift: f32, rect: [f32; 4], corner: f32) {
    charge_with(paint, theme, theme.pick_color(), drift, rect, corner);
}

/// The charge in another colour.
pub fn charge_with(paint: &mut Paint, theme: &Theme, tone: Color, drift: f32, rect: [f32; 4], corner: f32) {
    Marks::new(theme, "charge")
        .fill(tone)
        .draw(paint, rect, |u| {
            u.float(corner).float(drift);
        });
}

/// The icon of a program in its own colours, on the screen of the shell.
pub fn phosphor(paint: &mut Paint, theme: &Theme, texture: TextureId, rect: [f32; 4], opacity: f32) {
    // Its light needs room around it.
    let room = (rect[2] / 8.0).round();
    let crt = theme.crt().min(1.5);
    Marks::new(theme, "phosphor")
        .dot(1.0)
        .opacity(opacity)
        .texture(1, texture)
        .draw(paint, [rect[0] - room, rect[1] - room, rect[2] + 2.0 * room, rect[3] + 2.0 * room], |u| {
            u.float(room).float(crt);
        });
}
