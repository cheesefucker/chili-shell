//! The logo as a BMP of 24 bits on black: the only picture that the stub of systemd can show, so
//! that the first frame here is the same as what is on the screen already.

use anyhow::{Result, ensure};
use image::{RgbaImage, imageops};

const HEADER: usize = 54;
/// One wave of the breath and of the light, in seconds.
const PERIOD: f32 = 2.8;

#[derive(Debug, PartialEq)]
pub struct Logo {
    pub width: usize,
    pub height: usize,
    /// Red, green and blue, from the top.
    pub pixels: Vec<[u8; 3]>,
}

impl Logo {
    pub fn from_png(png: &[u8], height: u32) -> Result<Self> {
        let picture = image::load_from_memory_with_format(png, image::ImageFormat::Png)?.into_rgba8();
        ensure!(picture.height() > 0 && height > 0, "the picture is empty");
        let width = (picture.width() * height).div_ceil(picture.height()).max(1);
        let picture: RgbaImage = if picture.height() == height {
            picture
        } else {
            imageops::resize(&picture, width, height, imageops::FilterType::Lanczos3)
        };
        let pixels = picture
            .pixels()
            .map(|pixel| {
                let [r, g, b, a] = pixel.0.map(u32::from);
                [r, g, b].map(|c| ((c * a + 127) / 255) as u8)
            })
            .collect();
        Ok(Self { width: picture.width() as usize, height: picture.height() as usize, pixels })
    }

    pub fn from_bmp(bytes: &[u8]) -> Result<Self> {
        let number = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize;
        ensure!(bytes.len() > HEADER && bytes.starts_with(b"BM"), "not a BMP");
        let (offset, width, height) = (number(10), number(18), number(22));
        ensure!(bytes[28] == 24 && number(30) == 0, "not a BMP of 24 bits");
        ensure!((1..=8192).contains(&width) && (1..=8192).contains(&height), "the size is wrong");
        let stride = (width * 3).next_multiple_of(4);
        ensure!(bytes.len() >= offset + stride * height, "the BMP is cut");
        let pixels = (0..height)
            .rev()
            .flat_map(|y| bytes[offset + y * stride..][..width * 3].chunks_exact(3))
            .map(|c| [c[2], c[1], c[0]])
            .collect();
        Ok(Self { width, height, pixels })
    }

    pub fn to_bmp(&self) -> Vec<u8> {
        let stride = (self.width * 3).next_multiple_of(4);
        let size = stride * self.height;
        let mut bytes = Vec::with_capacity(HEADER + size);
        bytes.extend(b"BM");
        for number in [(HEADER + size) as u32, 0, HEADER as u32, 40, self.width as u32, self.height as u32] {
            bytes.extend(number.to_le_bytes());
        }
        bytes.extend([1, 0, 24, 0]);
        for number in [0, size as u32, 2835, 2835, 0, 0] {
            bytes.extend(number.to_le_bytes());
        }
        for row in self.pixels.chunks_exact(self.width).rev() {
            bytes.extend(row.iter().flat_map(|[r, g, b]| [*b, *g, *r]));
            bytes.resize(HEADER + (bytes.len() - HEADER).next_multiple_of(stride), 0);
        }
        bytes
    }

    /// The logo at a time after the start: it breathes, and a light goes over it from the left.
    /// With less of `strength` it is darker, down to black.
    pub fn frame(&self, seconds: f32, strength: f32) -> Vec<[u8; 3]> {
        let phase = (seconds / PERIOD).fract();
        let breath = 0.78 + 0.22 * (phase * std::f32::consts::TAU).cos();
        let strength = strength.clamp(0.0, 1.0);
        let light = -0.4 + 2.2 * phase;
        let (width, height) = (self.width as f32, self.height as f32);
        self.pixels
            .iter()
            .enumerate()
            .map(|(i, pixel)| {
                if *pixel == [0; 3] {
                    return *pixel;
                }
                let (x, y) = ((i % self.width) as f32 / width, (i / self.width) as f32 / height);
                let away = (x + 0.35 * y - light) / 0.13;
                let bright = pixel.iter().max().map_or(0.0, |c| f32::from(*c) / 255.0);
                let shine = 0.65 * (-away * away).exp() * bright;
                pixel.map(|c| {
                    let c = f32::from(c) * breath;
                    ((c + (255.0 - c) * shine) * strength).round() as u8
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn logo(width: usize, height: usize) -> Logo {
        let pixels = (0..width * height).map(|i| [i as u8, (2 * i) as u8, 200]).collect();
        Logo { width, height, pixels }
    }

    #[test]
    fn bmp_comes_back() {
        for width in 1..=9 {
            let logo = logo(width, 5);
            let bytes = logo.to_bmp();
            assert_eq!(bytes.len(), HEADER + (width * 3).next_multiple_of(4) * 5);
            assert_eq!(Logo::from_bmp(&bytes).unwrap(), logo);
        }
    }

    #[test]
    fn broken_bmp_is_refused() {
        let bytes = logo(4, 4).to_bmp();
        assert!(Logo::from_bmp(&bytes[..bytes.len() - 1]).is_err());
        assert!(Logo::from_bmp(b"BM").is_err());
    }

    #[test]
    fn begins_as_the_picture_and_stays_black_around() {
        let mut logo = logo(40, 40);
        logo.pixels[0] = [0; 3];
        for (was, is) in logo.pixels.iter().zip(logo.frame(0.0, 1.0)) {
            assert!(was.iter().zip(is).all(|(a, b)| a.abs_diff(b) <= 2), "{was:?} {is:?}");
        }
        for step in 0..30 {
            assert_eq!(logo.frame(step as f32 / 10.0, 1.0)[0], [0; 3]);
        }
        assert!(logo.frame(1.0, 0.0).iter().all(|pixel| *pixel == [0; 3]));
    }
}
