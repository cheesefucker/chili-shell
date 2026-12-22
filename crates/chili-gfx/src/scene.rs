use bytemuck::{Pod, Zeroable};

/// A texture known to the renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureId(pub u32);

/// A shader effect known to the renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EffectId(pub u32);

pub const PLATE: f32 = 0.0;
pub const MASK: f32 = 1.0;
pub const PICTURE: f32 = 2.0;
pub const SHADOW: f32 = 3.0;

pub const NO_CLIP: [f32; 4] = [-1e9, -1e9, 1e9, 1e9];

/// One instance of the plain pipeline. Colours are straight, not premultiplied.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Quad {
    pub rect: [f32; 4],
    pub uv: [f32; 4],
    pub color: [f32; 4],
    pub line: [f32; 4],
    /// Radius, width of the edge, softness of a shadow, kind.
    pub shape: [f32; 4],
    pub clip: [f32; 4],
}

impl Quad {
    pub fn plate(rect: [f32; 4], color: [f32; 4], radius: f32) -> Self {
        Self {
            rect,
            uv: [0.0, 0.0, 1.0, 1.0],
            color,
            line: [0.0; 4],
            shape: [radius, 0.0, 0.0, PLATE],
            clip: NO_CLIP,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Quads {
        texture: Option<TextureId>,
        start: u32,
        count: u32,
    },
    Effect {
        effect: EffectId,
        /// Where the item is, in the coordinates of the pass.
        rect: [f32; 4],
        /// The bytes of the block at binding 0; its matrix is filled in by the renderer.
        uniforms: std::ops::Range<u32>,
        textures: [Option<TextureId>; 4],
        clip: Option<[f32; 4]>,
    },
}

/// What one pass draws, in logical pixels.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Scene {
    pub quads: Vec<Quad>,
    pub commands: Vec<Command>,
    pub bytes: Vec<u8>,
}

impl Scene {
    pub fn clear(&mut self) {
        self.quads.clear();
        self.commands.clear();
        self.bytes.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    pub fn quad(&mut self, texture: Option<TextureId>, quad: Quad) {
        let index = self.quads.len() as u32;
        self.quads.push(quad);
        if let Some(Command::Quads {
            texture: last,
            start,
            count,
        }) = self.commands.last_mut()
            && *last == texture
            && *start + *count == index
        {
            *count += 1;
            return;
        }
        self.commands.push(Command::Quads {
            texture,
            start: index,
            count: 1,
        });
    }

    /// `uniforms` starts with Qt's `mat4 qt_Matrix; float qt_Opacity;`.
    pub fn effect(
        &mut self,
        effect: EffectId,
        rect: [f32; 4],
        uniforms: &[u8],
        textures: [Option<TextureId>; 4],
        clip: Option<[f32; 4]>,
    ) {
        let start = self.bytes.len() as u32;
        self.bytes.extend_from_slice(uniforms);
        self.commands.push(Command::Effect {
            effect,
            rect,
            uniforms: start..self.bytes.len() as u32,
            textures,
            clip,
        });
    }
}

/// Where a pass draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Screen,
    Texture(TextureId),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pass {
    pub output: Output,
    /// Logical size and the origin of the area that is drawn.
    pub size: [f32; 2],
    pub origin: [f32; 2],
    pub clear: Option<[f32; 4]>,
    pub scene: Scene,
}

/// Rectangles of a frame that changed, in logical pixels; `None` means everything.
pub type Damage = Option<Vec<[f32; 4]>>;
