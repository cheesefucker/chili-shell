//! Big pictures, as the wallpaper: read, cut to cover the screen and scaled away from it.

use std::path::Path;

use image::{DynamicImage, imageops::FilterType};

use super::icons::Picture;

/// The picture scaled and cut to cover `width` × `height`, as `PreserveAspectCrop` does.
pub fn cover(path: &Path, width: u32, height: u32) -> Option<Picture> {
    let image = match image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode() {
        Ok(image) => image,
        Err(error) => {
            log::warn!("cannot read {}: {error}", path.display());
            return None;
        }
    };
    Some(fit(image, width.max(1), height.max(1)))
}

/// Scales and cuts it to cover `width` × `height`.
pub fn cut(image: DynamicImage, width: u32, height: u32) -> DynamicImage {
    let (w, h) = (image.width().max(1), image.height().max(1));
    let scale = (width as f32 / w as f32).max(height as f32 / h as f32);
    let (sw, sh) = (
        ((w as f32 * scale).round() as u32).max(width),
        ((h as f32 * scale).round() as u32).max(height),
    );
    let scaled = image.resize_exact(sw, sh, FilterType::Triangle);
    scaled.crop_imm((sw - width) / 2, (sh - height) / 2, width, height)
}

fn fit(image: DynamicImage, width: u32, height: u32) -> Picture {
    let mut pixels = cut(image, width, height).into_rgba8().into_raw();
    for px in pixels.chunks_exact_mut(4) {
        let a = px[3] as u32;
        let (r, g, b) = (px[0] as u32, px[1] as u32, px[2] as u32);
        px[0] = ((b * a + 127) / 255) as u8;
        px[1] = ((g * a + 127) / 255) as u8;
        px[2] = ((r * a + 127) / 255) as u8;
    }
    Picture {
        width,
        height,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_the_screen() {
        let image = DynamicImage::new_rgba8(400, 100);
        let picture = fit(image, 100, 100);
        assert_eq!((picture.width, picture.height), (100, 100));
        assert_eq!(picture.pixels.len(), 100 * 100 * 4);
    }
}
