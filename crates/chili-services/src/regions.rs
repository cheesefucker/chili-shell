//! Finds the things on the wallpaper, for the frames that the shell draws around them.
//!
//! The picture is cut into patches of alike colours, coarse and fine, the way Felzenszwalb and
//! Huttenlocher do it. The patches that stand out from what is around them win.

use image::{DynamicImage, imageops::FilterType};
use material_colors::color::{Lab, Rgb};

/// The longer side of the picture that is searched.
const SAMPLE: u32 = 200;
const MOST: usize = 36;
/// How easily patches grow together.
const SCALES: [f64; 3] = [40.0, 140.0, 420.0];

/// A box in parts of the picture: left, top, width, height.
pub type Region = [f64; 4];

struct Patch {
    from: [usize; 2],
    to: [usize; 2],
    sum: [f64; 3],
    count: f64,
}

struct Patches {
    parent: Vec<usize>,
    size: Vec<f64>,
    /// The largest step of colour inside.
    rough: Vec<f64>,
}

impl Patches {
    fn find(&mut self, mut at: usize) -> usize {
        while self.parent[at] != at {
            self.parent[at] = self.parent[self.parent[at]];
            at = self.parent[at];
        }
        at
    }
}

/// The boxes, the most notable first.
pub fn find(picture: &DynamicImage) -> Vec<Region> {
    let small = picture
        .resize(SAMPLE, SAMPLE, FilterType::Triangle)
        .blur(0.7)
        .into_rgb8();
    let (width, height) = (small.width() as usize, small.height() as usize);
    let pixels: Vec<[f64; 3]> = small
        .pixels()
        .map(|pixel| {
            let lab = Lab::from(Rgb::new(pixel[0], pixel[1], pixel[2]));
            [lab.l, lab.a, lab.b]
        })
        .collect();

    let mut steps = Vec::with_capacity(pixels.len() * 4);
    for y in 0..height {
        for x in 0..width {
            let at = y * width + x;
            let mut join = |other: usize| steps.push((apart(pixels[at], pixels[other]), at, other));
            if x + 1 < width {
                join(at + 1);
            }
            if y + 1 < height {
                join(at + width);
                if x + 1 < width {
                    join(at + width + 1);
                }
                if x > 0 {
                    join(at + width - 1);
                }
            }
        }
    }
    steps.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut rated: Vec<(f64, [f64; 4])> = SCALES
        .iter()
        .flat_map(|scale| cut(&pixels, width, height, &steps, *scale))
        .filter_map(|patch| rate(&patch, &pixels, width, height))
        .collect();
    rated.sort_by(|a, b| b.0.total_cmp(&a.0));

    let mut chosen: Vec<[f64; 4]> = Vec::new();
    for (_, found) in rated {
        if chosen.len() == MOST {
            break;
        }
        if chosen.iter().all(|other| overlap(found, *other) < 0.35) {
            chosen.push(found);
        }
    }
    let part = |size: f64, whole: usize| (size / whole as f64 * 1e4).round() / 1e4;
    chosen
        .into_iter()
        .map(|[x, y, w, h]| {
            // The soft rim of a thing is a patch of its own.
            let (right, bottom) = (
                (x + w + 1.0).min(width as f64),
                (y + h + 1.0).min(height as f64),
            );
            let (x, y) = ((x - 1.0).max(0.0), (y - 1.0).max(0.0));
            [
                part(x, width),
                part(y, height),
                part(right - x, width),
                part(bottom - y, height),
            ]
        })
        .collect()
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn cut(
    pixels: &[[f64; 3]],
    width: usize,
    height: usize,
    steps: &[(f64, usize, usize)],
    scale: f64,
) -> Vec<Patch> {
    let mut patches = Patches {
        parent: (0..pixels.len()).collect(),
        size: vec![1.0; pixels.len()],
        rough: vec![0.0; pixels.len()],
    };
    for (step, a, b) in steps {
        let (a, b) = (patches.find(*a), patches.find(*b));
        if a == b {
            continue;
        }
        let limit = |at: usize| patches.rough[at] + scale / patches.size[at];
        if *step <= limit(a).min(limit(b)) {
            patches.parent[b] = a;
            patches.size[a] += patches.size[b];
            patches.rough[a] = *step;
        }
    }
    let mut found: Vec<Option<Patch>> = (0..pixels.len()).map(|_| None).collect();
    for y in 0..height {
        for x in 0..width {
            let at = y * width + x;
            let patch = found[patches.find(at)].get_or_insert(Patch {
                from: [x, y],
                to: [x, y],
                sum: [0.0; 3],
                count: 0.0,
            });
            patch.from = [patch.from[0].min(x), patch.from[1].min(y)];
            patch.to = [patch.to[0].max(x), patch.to[1].max(y)];
            patch.count += 1.0;
            for (sum, part) in patch.sum.iter_mut().zip(pixels[at]) {
                *sum += part;
            }
        }
    }
    found.into_iter().flatten().collect()
}

/// The box of the patch and how much it stands out, if it is of a good size.
fn rate(
    patch: &Patch,
    pixels: &[[f64; 3]],
    width: usize,
    height: usize,
) -> Option<(f64, [f64; 4])> {
    let [left, top] = patch.from;
    let [right, bottom] = patch.to;
    let (w, h) = ((right - left + 1) as f64, (bottom - top + 1) as f64);
    let side = width.min(height) as f64;
    let fill = patch.count / (w * h);
    if w.min(h) < side * 0.035 || w.max(h) > side * 0.6 || w.max(h) / w.min(h) > 5.0 || fill < 0.25
    {
        return None;
    }
    let own = patch.sum.map(|sum| sum / patch.count);
    // What is just outside of the box.
    let rim = 2;
    let (mut far, mut count) = (0.0, 0.0);
    for y in top.saturating_sub(rim)..(bottom + rim + 1).min(height) {
        for x in left.saturating_sub(rim)..(right + rim + 1).min(width) {
            if x < left || x > right || y < top || y > bottom {
                far += apart(own, pixels[y * width + x]);
                count += 1.0;
            }
        }
    }
    let contrast = if count > 0.0 { far / count } else { 0.0 };
    let size = (w * h).sqrt() / side;
    // Things at the rim of the picture are cut off.
    let cut = left == 0 || top == 0 || right + 1 == width || bottom + 1 == height;
    let rating = contrast * fill.sqrt() * size.powf(0.35) * if cut { 0.5 } else { 1.0 };
    Some((rating, [left as f64, top as f64, w, h]))
}

/// The common part of two boxes, of all that they cover.
fn overlap(a: [f64; 4], b: [f64; 4]) -> f64 {
    let along =
        |axis: usize| (a[axis] + a[axis + 2]).min(b[axis] + b[axis + 2]) - a[axis].max(b[axis]);
    let common = along(0).max(0.0) * along(1).max(0.0);
    common / (a[2] * a[3] + b[2] * b[3] - common)
}

#[cfg(test)]
mod tests {
    use image::{Rgb as Pixel, RgbImage};

    use super::*;

    #[test]
    fn finds_a_thing_where_it_is() {
        let picture = RgbImage::from_fn(400, 200, |x, y| {
            if (100..160).contains(&x) && (60..100).contains(&y) {
                Pixel([230, 90, 20])
            } else {
                Pixel([20, 40, 90])
            }
        });
        let found = find(&DynamicImage::ImageRgb8(picture));
        assert_eq!(found.len(), 1);
        for (part, wanted) in found[0].iter().zip([0.25, 0.3, 0.15, 0.2]) {
            assert!((part - wanted).abs() < 0.03, "{found:?}");
        }
    }

    #[test]
    fn an_empty_picture_has_nothing() {
        let picture = RgbImage::from_pixel(300, 200, Pixel([128, 128, 128]));
        assert!(find(&DynamicImage::ImageRgb8(picture)).is_empty());
        assert!(find(&DynamicImage::ImageRgb8(RgbImage::new(1, 1))).is_empty());
    }
}
