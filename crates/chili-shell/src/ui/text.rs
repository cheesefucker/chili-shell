use std::{collections::HashMap, rc::Rc};

use anyhow::Result;
use chili_gfx::{MASK, NO_CLIP, PICTURE, Quad, Renderer, Scene, TextureId, vk};
use cosmic_text::{
    Attrs, Buffer, CacheKey, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, Weight,
    Wrap,
};
use zeroize::Zeroize;

pub const MONO: &str = "Chili Mono";
pub const ICONS: &str = "Chili Icons";

/// How a piece of text looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Font {
    pub family: &'static str,
    pub size: f32,
    pub bold: bool,
}

impl Font {
    pub const fn mono(size: f32) -> Self {
        Self {
            family: MONO,
            size,
            bold: false,
        }
    }

    pub const fn icons(size: f32) -> Self {
        Self {
            family: ICONS,
            size,
            bold: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct LayoutKey {
    text: String,
    family: &'static str,
    size: u32,
    bold: bool,
    width: Option<u32>,
    scale: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct Placed {
    key: CacheKey,
    /// In buffer pixels, from the top left corner of the text.
    x: i32,
    y: i32,
}

/// Text laid out at one scale.
#[derive(Debug)]
pub struct Layout {
    glyphs: Vec<Placed>,
    /// Logical size.
    pub width: f32,
    pub height: f32,
    scale: f32,
    /// The logical x of every byte boundary of every line, to place a cursor.
    pub lines: Vec<Line>,
}

#[allow(dead_code)] // kept for a part still to come
#[derive(Debug, Clone)]
pub struct Line {
    pub top: f32,
    pub height: f32,
    /// Byte index and logical x of every glyph start, and the end.
    pub stops: Vec<(usize, f32)>,
    /// The number of the paragraph, whose bytes these are.
    pub paragraph: usize,
}

impl Layout {
    /// Lines without glyphs.
    #[cfg(test)]
    pub fn of(lines: Vec<Line>) -> Self {
        Self { glyphs: Vec::new(), width: 0.0, height: 0.0, scale: 1.0, lines }
    }

    #[allow(dead_code)] // kept for a part still to come
    /// The byte index nearest to a logical x on the first line.
    pub fn index_at(&self, x: f32) -> usize {
        let Some(line) = self.lines.first() else {
            return 0;
        };
        line.stops
            .iter()
            .min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))
            .map_or(0, |s| s.0)
    }

    pub fn x_of(&self, index: usize) -> f32 {
        let Some(line) = self.lines.first() else {
            return 0.0;
        };
        line.stops
            .iter()
            .rev()
            .find(|s| s.0 <= index)
            .map_or(0.0, |s| s.1)
    }
}

#[derive(Debug, Clone, Copy)]
struct Glyph {
    color: bool,
    uv: [f32; 4],
    left: i32,
    top: i32,
    width: u32,
    height: u32,
}

/// Rows of glyphs packed into a texture.
struct Atlas {
    texture: TextureId,
    size: u32,
    x: u32,
    y: u32,
    row: u32,
    bytes: usize,
}

impl Atlas {
    fn new(renderer: &mut Renderer, size: u32, color: bool) -> Result<Self> {
        let format = if color {
            vk::Format::R8G8B8A8_UNORM
        } else {
            vk::Format::R8_UNORM
        };
        let texture = renderer.texture(size, size, format, false)?;
        let bytes = if color { 4 } else { 1 };
        renderer.write(texture, [0, 0, size, size], &vec![0; (size * size) as usize * bytes])?;
        Ok(Self {
            texture,
            size,
            x: 1,
            y: 1,
            row: 0,
            bytes,
        })
    }

    fn place(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        if self.x + width + 1 > self.size {
            self.x = 1;
            self.y += self.row + 1;
            self.row = 0;
        }
        if self.y + height + 1 > self.size || width + 2 > self.size {
            return None;
        }
        let at = (self.x, self.y);
        self.x += width + 1;
        self.row = self.row.max(height);
        Some(at)
    }
}

/// Lays out text and keeps the glyphs on the GPU.
pub struct Text {
    pub fonts: FontSystem,
    swash: SwashCache,
    layouts: HashMap<LayoutKey, Rc<Layout>>,
    glyphs: HashMap<CacheKey, Option<Glyph>>,
    mask: Option<Atlas>,
    color: Option<Atlas>,
    /// Layouts not asked for during the last frames go.
    used: Vec<LayoutKey>,
    pub generation: u64,
}

impl Text {
    /// `fonts` are pairs of a family and the bytes of its file. A family is given because the
    /// names of the icon font are not read by every library.
    pub fn new(fonts: &[(&str, &'static [u8])]) -> Self {
        use cosmic_text::fontdb::{FaceInfo, ID, Language, Source, Stretch, Style, Weight};
        let mut system = FontSystem::new();
        for (family, bytes) in fonts {
            system.db_mut().push_face_info(FaceInfo {
                id: ID::dummy(),
                source: Source::Binary(std::sync::Arc::new(*bytes)),
                index: 0,
                families: vec![((*family).to_owned(), Language::English_UnitedStates)],
                post_script_name: family.replace(' ', ""),
                style: Style::Normal,
                weight: Weight::NORMAL,
                stretch: Stretch::Normal,
                monospaced: true,
            });
        }
        let mut text = Self {
            fonts: system,
            swash: SwashCache::new(),
            layouts: HashMap::new(),
            glyphs: HashMap::new(),
            mask: None,
            color: None,
            used: Vec::new(),
            generation: 0,
        };
        // The first word of every face looks through all the fonts of the system, and would make
        // the first frame of a panel late.
        for font in [Font::mono(14.0), Font { bold: true, ..Font::mono(14.0) }, Font::icons(22.0)] {
            text.layout("0", font, None, 1.0);
        }
        text
    }

    pub fn layout(&mut self, text: &str, font: Font, width: Option<f32>, scale: f32) -> Rc<Layout> {
        let key = LayoutKey {
            text: text.to_owned(),
            family: font.family,
            size: (font.size * 64.0) as u32,
            bold: font.bold,
            width: width.map(|w| (w * 4.0) as u32),
            scale: (scale * 120.0) as u32,
        };
        if let Some(layout) = self.layouts.get(&key) {
            return layout.clone();
        }
        let size = font.size * scale;
        let metrics = Metrics::new(size, (size * 1.25).ceil());
        let mut buffer = Buffer::new(&mut self.fonts, metrics);
        buffer.set_wrap(if width.is_some() {
            Wrap::WordOrGlyph
        } else {
            Wrap::None
        });
        buffer.set_size(width.map(|w| w * scale), None);
        let attrs = Attrs::new().family(Family::Name(font.family)).weight(if font.bold {
            Weight::BOLD
        } else {
            Weight::NORMAL
        });
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        let mut glyphs = Vec::new();
        let mut lines = Vec::new();
        let mut max_w: f32 = 0.0;
        let mut bottom: f32 = 0.0;
        for run in buffer.layout_runs() {
            max_w = max_w.max(run.line_w);
            bottom = bottom.max(run.line_top + run.line_height);
            let mut stops = Vec::new();
            for glyph in run.glyphs {
                let physical = glyph.physical((0.0, run.line_y), 1.0);
                glyphs.push(Placed {
                    key: physical.cache_key,
                    x: physical.x,
                    y: physical.y,
                });
                stops.push((glyph.start, glyph.x / scale));
            }
            let end = run.glyphs.last().map_or(0, |g| g.end);
            stops.push((end, run.line_w / scale));
            lines.push(Line {
                top: run.line_top / scale,
                height: run.line_height / scale,
                stops,
                paragraph: run.line_i,
            });
        }
        if lines.is_empty() {
            lines.push(Line {
                top: 0.0,
                height: metrics.line_height / scale,
                stops: vec![(0, 0.0)],
                paragraph: 0,
            });
            bottom = metrics.line_height;
        }
        let layout = Rc::new(Layout {
            glyphs,
            width: max_w / scale,
            height: bottom / scale,
            scale,
            lines,
        });
        self.layouts.insert(key.clone(), layout.clone());
        self.used.push(key);
        layout
    }

    /// Forgets every text that was seen, also the secret ones.
    pub fn forget(&mut self) {
        for (mut key, _) in self.layouts.drain() {
            key.text.zeroize();
        }
        for mut key in self.used.drain(..) {
            key.text.zeroize();
        }
    }

    /// Forgets the layouts when there are too many; they are cheap to make again.
    pub fn trim(&mut self) {
        if self.layouts.len() > 4000 {
            self.layouts.clear();
            self.used.clear();
        }
    }

    fn glyph(&mut self, renderer: &mut Renderer, key: CacheKey) -> Option<(Glyph, TextureId)> {
        if let Some(glyph) = self.glyphs.get(&key) {
            let glyph = (*glyph)?;
            let atlas = if glyph.color { &self.color } else { &self.mask };
            return Some((glyph, atlas.as_ref()?.texture));
        }
        let image = self.swash.get_image_uncached(&mut self.fonts, key);
        let Some(image) = image else {
            self.glyphs.insert(key, None);
            return None;
        };
        let (width, height) = (image.placement.width, image.placement.height);
        if width == 0 || height == 0 {
            self.glyphs.insert(key, None);
            return None;
        }
        let color = matches!(image.content, SwashContent::Color);
        let pixels: Vec<u8> = match image.content {
            SwashContent::Mask | SwashContent::Color => image.data,
            SwashContent::SubpixelMask => image.data.chunks(4).map(|p| p[1]).collect(),
        };
        let slot = if color { &mut self.color } else { &mut self.mask };
        if slot.is_none() {
            *slot = Atlas::new(renderer, if color { 512 } else { 1024 }, color).ok();
        }
        let atlas = slot.as_mut()?;
        let (x, y) = match atlas.place(width, height) {
            Some(at) => at,
            None => {
                // Full: start again, bigger if it can be.
                let size = (atlas.size * 2).min(4096);
                renderer.remove(atlas.texture);
                *slot = Atlas::new(renderer, size, color).ok();
                self.glyphs.clear();
                self.generation += 1;
                return None;
            }
        };
        let atlas = slot.as_mut()?;
        let _ = renderer.write(atlas.texture, [x, y, width, height], &pixels);
        let _ = atlas.bytes;
        let s = atlas.size as f32;
        let glyph = Glyph {
            color,
            uv: [
                x as f32 / s,
                y as f32 / s,
                (x + width) as f32 / s,
                (y + height) as f32 / s,
            ],
            left: image.placement.left,
            top: image.placement.top,
            width,
            height,
        };
        let texture = atlas.texture;
        self.glyphs.insert(key, Some(glyph));
        Some((glyph, texture))
    }

    /// Words in a row on a plate with a border, as pixels for other surfaces: blue, green, red and
    /// alpha. With its size in pixels and on the screen.
    pub fn plate(&mut self, words: &[(&str, [f32; 4])], font: Font, scale: f32, fill: [f32; 4], line: [f32; 4]) -> (Vec<u8>, [u32; 2], [i32; 2]) {
        let layouts: Vec<_> = words.iter().map(|(word, color)| (self.layout(word, font, None, scale), *color)).collect();
        let high = layouts.iter().map(|(l, _)| l.height).fold(0.0, f32::max);
        let size = [layouts.iter().map(|(l, _)| l.width).sum::<f32>() + 16.0, high + 6.0].map(|v| v.ceil() as i32);
        let [w, h] = size.map(|v| (v as f32 * scale).round() as i32);
        let border = scale.round().max(1.0) as i32;
        let bytes = |color: [f32; 4]| [color[2], color[1], color[0], 1.0].map(|v| (v * 255.0).round() as u8);
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let edge = x < border || y < border || x >= w - border || y >= h - border;
                pixels.extend(bytes(if edge { line } else { fill }));
            }
        }
        let mut left = 8.0 * scale;
        for (layout, color) in &layouts {
            let ink = bytes(*color);
            for placed in &layout.glyphs {
                let Some(image) = self.swash.get_image_uncached(&mut self.fonts, placed.key).filter(|i| matches!(i.content, SwashContent::Mask)) else { continue };
                let x0 = left.round() as i32 + placed.x + image.placement.left;
                let y0 = (3.0 * scale).round() as i32 + placed.y - image.placement.top;
                for (i, cover) in image.data.iter().enumerate() {
                    let (x, y) = (x0 + i as i32 % image.placement.width as i32, y0 + i as i32 / image.placement.width as i32);
                    if (0..w).contains(&x) && (0..h).contains(&y) {
                        let at = ((y * w + x) * 4) as usize;
                        for (old, new) in pixels[at..at + 3].iter_mut().zip(ink) {
                            *old = (i32::from(*old) + (i32::from(new) - i32::from(*old)) * i32::from(*cover) / 255) as u8;
                        }
                    }
                }
            }
            left += layout.width * scale;
        }
        (pixels, [w as u32, h as u32], size)
    }

    /// Puts a layout at a logical point; colour is straight RGBA.
    pub fn draw(
        &mut self,
        renderer: &mut Renderer,
        scene: &mut Scene,
        layout: &Layout,
        x: f32,
        y: f32,
        color: [f32; 4],
        clip: Option<[f32; 4]>,
    ) {
        let scale = layout.scale;
        // Glyphs stand on whole buffer pixels.
        let ox = (x * scale).round();
        let oy = (y * scale).round();
        for placed in &layout.glyphs {
            let Some((glyph, texture)) = self.glyph(renderer, placed.key) else {
                continue;
            };
            let px = ox + (placed.x + glyph.left) as f32;
            let py = oy + (placed.y - glyph.top) as f32;
            let rect = [
                px / scale,
                py / scale,
                glyph.width as f32 / scale,
                glyph.height as f32 / scale,
            ];
            let (fill, kind) = if glyph.color {
                ([1.0, 1.0, 1.0, color[3]], PICTURE)
            } else {
                (color, MASK)
            };
            scene.quad(
                Some(texture),
                Quad {
                    rect,
                    uv: glyph.uv,
                    color: fill,
                    line: [0.0; 4],
                    shape: [0.0, 0.0, 0.0, kind],
                    clip: clip.map_or(NO_CLIP, |c| [c[0], c[1], c[0] + c[2], c[1] + c[3]]),
                },
            );
        }
    }
}
