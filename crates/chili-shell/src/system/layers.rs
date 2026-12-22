//! What is near and what is far on the wallpaper, and which things stand on it. A small network
//! guesses the depth of the picture, and the picture is cut into things where the depth jumps.

use std::{
    env, fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use anyhow::{Context, Result, ensure};
use rten::Model;
use rten_tensor::{NdTensor, prelude::*};

/// The short side of what the network sees. It takes squares of 14 pixels.
const SHORT: usize = 518;
const SQUARE: usize = 14;
/// What it has guessed is kept for so many pictures.
const KEPT: usize = 60;

/// A thing on the picture, or a whole layer of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thing {
    /// Left, top, right, bottom, from 0 to 1.
    pub edges: [f32; 4],
    /// Its part of the picture.
    pub share: f32,
    /// 1 is the nearest.
    pub depth: f32,
}

/// The picture taken apart, smaller than the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Layers {
    pub width: usize,
    pub height: usize,
    /// How near every point is.
    pub depth: Vec<u8>,
    /// Which thing every point belongs to.
    pub labels: Vec<u8>,
    pub things: Vec<Thing>,
    /// The picture as it would be without the thing at every point, red, green, blue.
    pub behind: Vec<u8>,
}

impl Layers {
    /// For the shader, in the order of `B8G8R8A8`: how near a point is and the number of its thing.
    pub fn map(&self) -> Vec<u8> {
        self.depth.iter().zip(&self.labels).flat_map(|(depth, label)| [0, *label, *depth, 255]).collect()
    }

    /// The same for what is behind.
    pub fn rest(&self) -> Vec<u8> {
        self.behind.chunks_exact(3).flat_map(|p| [p[2], p[1], p[0], 255]).collect()
    }

    /// The thing at a point, which goes from 0 to 1.
    pub fn at(&self, [x, y]: [f32; 2]) -> Option<usize> {
        let place = |v: f32, len: usize| ((v.max(0.0) * len as f32) as usize).min(len - 1);
        self.labels.get(place(y, self.height) * self.width + place(x, self.width)).map(|label| *label as usize)
    }
}

/// No more things than this.
const MOST: usize = 40;
/// The least part of the picture that is a thing.
const LEAST: f32 = 0.003;
/// Thinner than this part of the picture it is only an edge of something.
const THIN: f32 = 0.009;
/// How large a jump of the depth a thing may have inside: the larger this is, the fewer there are.
const EASE: f32 = 0.0005;
/// What a difference in colour means beside one in depth.
const COLOR: f32 = 0.05;

/// Depth Anything V2, which the package brings.
fn model() -> Option<PathBuf> {
    let home = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".local/share")));
    env::var_os("CHILI_DEPTH_MODEL")
        .map(PathBuf::from)
        .into_iter()
        .chain(home.map(|dir| dir.join("chili-shell/depth.onnx")))
        .chain([PathBuf::from("/usr/share/chili-shell/depth.onnx")])
        .find(|path| path.is_file())
}

/// Takes a picture apart as it is seen on a screen of this size. It takes about a second, and less
/// if the picture is known.
pub fn read(path: &Path, screen: [u32; 2]) -> Result<Layers> {
    let [across, down] = screen.map(|v| v.max(1) as f32);
    let scale = SHORT as f32 / across.min(down);
    // A very long screen is seen smaller, or it would take too long.
    let side = |v: f32| (((v * scale).min(SHORT as f32 * 2.4) / SQUARE as f32).round() as usize).max(1) * SQUARE;
    let (width, height) = (side(across), side(down));
    let image = image::ImageReader::open(path)?.with_guessed_format()?.decode()?;
    let rgb = super::picture::cut(image, screen[0], screen[1])
        .resize_exact(width as u32, height as u32, image::imageops::FilterType::Triangle)
        .into_rgb8()
        .into_raw();
    let kept = keep(path, width, height);
    let known = kept.as_ref().and_then(|file| fs::read(file).ok()).filter(|depth| depth.len() == width * height);
    let depth = match known {
        Some(depth) => depth,
        None => {
            let depth = guess(&rgb, width, height)?;
            if let Some(file) = kept {
                store(&file, &depth);
            }
            depth
        }
    };
    let depth: Vec<f32> = depth.into_iter().map(|v| v as f32 / 255.0).collect();
    Ok(cut(&rgb, &depth, width, height))
}

/// Where the depth of this picture is kept.
fn keep(path: &Path, width: usize, height: usize) -> Option<PathBuf> {
    let dir = env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".cache")))?;
    let about = fs::metadata(path).ok()?;
    let changed = about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
    let mut hasher = DefaultHasher::new();
    (path, about.len(), changed, width, height).hash(&mut hasher);
    Some(dir.join("chili-shell/depth").join(format!("{:016x}", hasher.finish())))
}

fn store(file: &Path, depth: &[u8]) {
    let Some(dir) = file.parent() else { return };
    if let Err(error) = fs::create_dir_all(dir).and_then(|()| fs::write(file, depth)) {
        log::warn!("cannot keep the depth of the wallpaper: {error}");
        return;
    }
    // The oldest ones go.
    let mut all: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    all.sort();
    for (_, old) in all.iter().take(all.len().saturating_sub(KEPT)) {
        let _ = fs::remove_file(old);
    }
}

/// Asks the network how near every point is: 255 is the nearest.
fn guess(rgb: &[u8], width: usize, height: usize) -> Result<Vec<u8>> {
    let model = Model::load_file(model().context("the model of the depth is not installed")?)?;
    // What it was taught with.
    let (mean, spread) = ([0.485, 0.456, 0.406], [0.229, 0.224, 0.225]);
    let input = NdTensor::<f32, 4>::from_fn([1, 3, height, width], |[_, c, y, x]| {
        (rgb[(y * width + x) * 3 + c] as f32 / 255.0 - mean[c]) / spread[c]
    });
    let output = model.run_one((&input).into(), None)?;
    let output: NdTensor<f32, 3> = output.try_into().map_err(|_| anyhow::anyhow!("the model answers with something else"))?;
    ensure!(output.shape() == [1, height, width], "the model answers in another size");
    let depth: Vec<f32> = output.iter().copied().collect();
    let (low, high) = depth.iter().fold((f32::MAX, f32::MIN), |(low, high), v| (low.min(*v), high.max(*v)));
    let range = (high - low).max(1e-6);
    Ok(depth.iter().map(|v| ((v - low) / range * 255.0).round() as u8).collect())
}

/// Sums over squares, in the same time for any square.
fn blur(from: &[f32], width: usize, height: usize, radius: usize) -> Vec<f32> {
    let mut rows = vec![0.0; from.len()];
    let mut out = vec![0.0; from.len()];
    let line = |len: usize, get: &dyn Fn(usize) -> f32, put: &mut dyn FnMut(usize, f32)| {
        let mut sum: f32 = (0..radius.min(len)).map(get).sum();
        for i in 0..len {
            if i + radius < len {
                sum += get(i + radius);
            }
            if i > radius {
                sum -= get(i - radius - 1);
            }
            let count = (i + radius + 1).min(len) - i.saturating_sub(radius);
            put(i, sum / count as f32);
        }
    };
    for y in 0..height {
        line(width, &|x| from[y * width + x], &mut |x, v| rows[y * width + x] = v);
    }
    for x in 0..width {
        line(height, &|y| rows[y * width + x], &mut |y, v| out[y * width + x] = v);
    }
    out
}

/// Brings the edges of the depth to the edges of the picture: a guided filter.
fn guided(depth: &[f32], guide: &[f32], width: usize, height: usize) -> Vec<f32> {
    let mean = |v: &[f32]| blur(v, width, height, 5);
    let both = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).collect::<Vec<f32>>();
    let (d, g) = (mean(depth), mean(guide));
    let (gd, gg) = (mean(&both(guide, depth)), mean(&both(guide, guide)));
    let a: Vec<f32> = (0..d.len()).map(|i| (gd[i] - g[i] * d[i]) / (gg[i] - g[i] * g[i] + 0.002)).collect();
    let b: Vec<f32> = (0..d.len()).map(|i| d[i] - a[i] * g[i]).collect();
    let (a, b) = (mean(&a), mean(&b));
    (0..d.len()).map(|i| (a[i] * guide[i] + b[i]).clamp(0.0, 1.0)).collect()
}

/// Sets that are joined, with their size and the largest step inside of each.
struct Sets {
    parent: Vec<u32>,
    size: Vec<f32>,
    inside: Vec<f32>,
}

impl Sets {
    fn new(sizes: Vec<f32>) -> Self {
        Self { parent: (0..sizes.len() as u32).collect(), inside: vec![0.0; sizes.len()], size: sizes }
    }

    fn root(&mut self, i: u32) -> u32 {
        let mut i = i;
        while self.parent[i as usize] != i {
            self.parent[i as usize] = self.parent[self.parent[i as usize] as usize];
            i = self.parent[i as usize];
        }
        i
    }

    fn join(&mut self, a: u32, b: u32, step: f32) {
        let (a, b) = if self.size[a as usize] >= self.size[b as usize] { (a, b) } else { (b, a) };
        self.parent[b as usize] = a;
        self.size[a as usize] += self.size[b as usize];
        self.inside[a as usize] = self.inside[a as usize].max(self.inside[b as usize]).max(step);
    }

    /// Joins what is more alike than each side allows: the larger it is, the less it does.
    fn grow(&mut self, edges: &mut [(f32, u32, u32)], ease: f32) {
        edges.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for &(step, a, b) in edges.iter() {
            let (a, b) = (self.root(a), self.root(b));
            let give = |s: &Self, i: u32| s.inside[i as usize] + ease / s.size[i as usize];
            if a != b && step <= give(self, a).min(give(self, b)) {
                self.join(a, b, step);
            }
        }
    }

    /// What is smaller than this goes to the one most like it.
    fn feed(&mut self, edges: &[(f32, u32, u32)], least: f32) {
        for &(step, a, b) in edges {
            let (a, b) = (self.root(a), self.root(b));
            if a != b && self.size[a as usize].min(self.size[b as usize]) < least {
                self.join(a, b, step);
            }
        }
    }

    /// Numbers of the sets from 0, for every member.
    fn numbers(&mut self) -> (Vec<u32>, usize) {
        let mut names = vec![u32::MAX; self.parent.len()];
        let mut count = 0;
        let all = (0..self.parent.len() as u32)
            .map(|i| {
                let root = self.root(i) as usize;
                if names[root] == u32::MAX {
                    names[root] = count;
                    count += 1;
                }
                names[root]
            })
            .collect();
        (all, count as usize)
    }
}

/// The picture is `rgb`, and the depth of every point goes from 0 to 1.
fn cut(rgb: &[u8], depth: &[f32], width: usize, height: usize) -> Layers {
    let count = width * height;
    let grey: Vec<f32> = rgb.chunks_exact(3).map(|p| (0.3 * p[0] as f32 + 0.59 * p[1] as f32 + 0.11 * p[2] as f32) / 255.0).collect();
    let raw = depth;
    let depth = guided(raw, &grey, width, height);
    // What is far away differs less, but it is as important.
    let near: Vec<f32> = depth.iter().map(|d| 0.5 * d + 0.5 * d.sqrt()).collect();

    // Small pieces of one colour and depth, so that things end where the picture says it.
    let mut edges = Vec::with_capacity(count * 2);
    let step = |a: usize, b: usize| {
        let color: f32 = (0..3).map(|c| (rgb[a * 3 + c] as f32 - rgb[b * 3 + c] as f32) / 255.0).map(|v| v * v).sum();
        let far = (near[a] - near[b]) * 6.0;
        (color + far * far).sqrt()
    };
    for y in 0..height {
        for x in 0..width {
            let i = y * width + x;
            if x + 1 < width {
                edges.push((step(i, i + 1), i as u32, i as u32 + 1));
            }
            if y + 1 < height {
                edges.push((step(i, i + width), i as u32, (i + width) as u32));
            }
        }
    }
    let mut points = Sets::new(vec![1.0; count]);
    points.grow(&mut edges, 0.6);
    points.feed(&edges, 40.0);
    let (pieces, many) = points.numbers();

    // The pieces that are equally far are one thing.
    let mut size = vec![0.0f32; many];
    let mut mean = vec![[0.0f32; 4]; many];
    for (i, piece) in pieces.iter().enumerate() {
        let to = *piece as usize;
        size[to] += 1.0;
        for (c, mean) in mean[to].iter_mut().take(3).enumerate() {
            *mean += rgb[i * 3 + c] as f32 / 255.0;
        }
        mean[to][3] += 0.5 * raw[i] + 0.5 * raw[i].sqrt();
    }
    for (mean, size) in mean.iter_mut().zip(&size) {
        *mean = mean.map(|v| v / size);
    }
    // The borders between the pieces, and how long they are.
    let mut beside: Vec<(u32, u32)> = edges
        .iter()
        .map(|(_, a, b)| (pieces[*a as usize], pieces[*b as usize]))
        .filter(|(a, b)| a != b)
        .map(|(a, b)| (a.min(b), a.max(b)))
        .collect();
    beside.sort_unstable();
    let mut borders: Vec<(u32, u32, f32)> = Vec::new();
    for (a, b) in beside {
        match borders.last_mut() {
            Some(last) if (last.0, last.1) == (a, b) => last.2 += 1.0,
            _ => borders.push((a, b, 1.0)),
        }
    }
    let unlike = |a: u32, b: u32| {
        let (a, b) = (mean[a as usize], mean[b as usize]);
        let color = (0..3).map(|c| (a[c] - b[c]).powi(2)).sum::<f32>().sqrt();
        ((a[3] - b[3]).abs(), color)
    };
    let mut alike: Vec<(f32, u32, u32)> = borders
        .iter()
        .map(|&(a, b, _)| {
            let (far, color) = unlike(a, b);
            (far + color * COLOR, a, b)
        })
        .collect();
    let mut sets = Sets::new(size.iter().map(|s| s / count as f32).collect());
    sets.grow(&mut alike, EASE);
    // What is too small or only a thin line along another thing goes to the neighbour of its colour.
    let mut least = LEAST;
    let (names, things) = loop {
        let (names, things) = sets.numbers();
        let mut area = vec![0.0f32; things];
        let mut around = vec![0.0f32; things];
        for (piece, size) in size.iter().enumerate() {
            area[names[piece] as usize] += size;
        }
        // The neighbour most like each, by what they are on the whole.
        let mut whole = vec![[0.0f32; 4]; things];
        for (piece, mean) in mean.iter().enumerate() {
            let to = names[piece] as usize;
            for (sum, v) in whole[to].iter_mut().zip(mean) {
                *sum += v * size[piece] / area[to];
            }
        }
        let mut best: Vec<Option<(f32, u32, u32)>> = vec![None; things];
        let mut shared: std::collections::HashMap<(u32, u32), (f32, u32, u32)> = std::collections::HashMap::new();
        for &(a, b, long) in &borders {
            let (x, y) = (names[a as usize], names[b as usize]);
            if x != y {
                around[x as usize] += long;
                around[y as usize] += long;
                shared.entry((x.min(y), x.max(y))).or_insert((0.0, a, b)).0 += long;
            }
        }
        for (&(x, y), &(long, a, b)) in &shared {
            let (p, q) = (whole[x as usize], whole[y as usize]);
            let color = (0..3).map(|c| (p[c] - q[c]).powi(2)).sum::<f32>().sqrt();
            let unlike = color + (p[3] - q[3]).abs();
            for own in [x, y] {
                // A long common border speaks for it.
                let step = unlike + 0.4 * (1.0 - long / around[own as usize].max(1.0));
                if best[own as usize].is_none_or(|(least, _, _)| step < least) {
                    best[own as usize] = Some((step, a, b));
                }
            }
        }
        let thin = THIN * width.max(height) as f32;
        let mut joined = false;
        for thing in 0..things {
            let weak = area[thing] / (count as f32) < least || 2.0 * area[thing] / around[thing].max(1.0) < thin;
            if weak && let Some((step, a, b)) = best[thing] {
                let (a, b) = (sets.root(a), sets.root(b));
                if a != b {
                    sets.join(a, b, step);
                    joined = true;
                }
            }
        }
        if !joined {
            if things <= MOST {
                break (names, things);
            }
            least *= 1.4;
        }
    };
    let labels: Vec<u8> = pieces.iter().map(|p| names[*p as usize] as u8).collect();

    let mut found = vec![Thing { edges: [1.0, 1.0, 0.0, 0.0], share: 0.0, depth: 0.0 }; things];
    for (i, label) in labels.iter().enumerate() {
        let thing = &mut found[*label as usize];
        let (x, y) = ((i % width) as f32 / width as f32, (i / width) as f32 / height as f32);
        let e = &mut thing.edges;
        *e = [e[0].min(x), e[1].min(y), e[2].max(x + 1.0 / width as f32), e[3].max(y + 1.0 / height as f32)];
        thing.share += 1.0;
        thing.depth += depth[i];
    }
    for thing in &mut found {
        thing.depth /= thing.share;
        thing.share /= count as f32;
    }
    Layers {
        behind: behind(rgb, &depth, &labels, &found, width, height),
        width,
        height,
        depth: spread(&depth, width, height),
        labels,
        things: found,
    }
}

/// The near ones get a little wider: when they move, their edges stay whole.
fn spread(depth: &[f32], width: usize, height: usize) -> Vec<u8> {
    let most = |from: &[f32], stride: usize, at: usize, len: usize, i: usize| {
        (at.saturating_sub(2)..(at + 3).min(len)).map(|n| from[i + n * stride - at * stride]).fold(0.0f32, f32::max)
    };
    let rows: Vec<f32> = (0..depth.len()).map(|i| most(depth, 1, i % width, width, i)).collect();
    let all: Vec<f32> = (0..depth.len()).map(|i| most(&rows, width, i / width, height, i)).collect();
    blur(&all, width, height, 1).iter().map(|d| (d * 255.0).round() as u8).collect()
}

/// Paints over every thing with what is around it and not nearer.
fn behind(rgb: &[u8], depth: &[f32], labels: &[u8], things: &[Thing], width: usize, height: usize) -> Vec<u8> {
    let mut out = rgb.to_vec();
    for (n, thing) in things.iter().enumerate() {
        if thing.share > 0.5 {
            continue;
        }
        // The thing with some room around it.
        let edge = 14;
        let left = ((thing.edges[0] * width as f32) as usize).saturating_sub(edge);
        let top = ((thing.edges[1] * height as f32) as usize).saturating_sub(edge);
        let right = ((thing.edges[2] * width as f32).ceil() as usize + edge).min(width);
        let bottom = ((thing.edges[3] * height as f32).ceil() as usize + edge).min(height);
        let (w, h) = (right - left, bottom - top);
        let mut level = Vec::with_capacity(w * h);
        for y in top..bottom {
            for x in left..right {
                let i = y * width + x;
                // The line between two things belongs to none of them.
                let own = (y.saturating_sub(2)..(y + 3).min(height)).step_by(2).any(|y| (x.saturating_sub(2)..(x + 3).min(width)).step_by(2).any(|x| labels[y * width + x] == n as u8));
                let known = !own && depth[i] < thing.depth + 0.08;
                let c = |k: usize| if known { rgb[i * 3 + k] as f32 } else { 0.0 };
                level.push([c(0), c(1), c(2), if known { 1.0 } else { 0.0 }]);
            }
        }
        let full = fill(&level, w, h);
        for y in top..bottom {
            for x in left..right {
                let i = y * width + x;
                let p = full[(y - top) * w + x - left];
                if labels[i] == n as u8 && p[3] > 0.0 {
                    for k in 0..3 {
                        out[i * 3 + k] = p[k].round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }
    out
}

/// Fills the holes from smaller and smaller copies of the picture.
fn fill(level: &[[f32; 4]], w: usize, h: usize) -> Vec<[f32; 4]> {
    if w <= 1 && h <= 1 || level.iter().all(|p| p[3] > 0.0) {
        return level.to_vec();
    }
    let (sw, sh) = (w.div_ceil(2), h.div_ceil(2));
    let mut small = vec![[0.0f32; 4]; sw * sh];
    for y in 0..h {
        for x in 0..w {
            let (to, p) = (&mut small[y / 2 * sw + x / 2], level[y * w + x]);
            if p[3] > 0.0 {
                for k in 0..4 {
                    to[k] += p[k];
                }
            }
        }
    }
    for p in small.iter_mut().filter(|p| p[3] > 0.0) {
        *p = [p[0] / p[3], p[1] / p[3], p[2] / p[3], 1.0];
    }
    let small = fill(&small, sw, sh);
    let mut out = level.to_vec();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if out[i][3] > 0.0 {
                continue;
            }
            // Between the four that are the nearest.
            let (fx, fy) = ((x as f32 / 2.0 - 0.25).max(0.0), (y as f32 / 2.0 - 0.25).max(0.0));
            let (x0, y0) = (fx as usize, fy as usize);
            let (x1, y1) = ((x0 + 1).min(sw - 1), (y0 + 1).min(sh - 1));
            let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
            let mut sum = [0.0f32; 4];
            for (at, much) in [(y0 * sw + x0, (1.0 - tx) * (1.0 - ty)), (y0 * sw + x1, tx * (1.0 - ty)), (y1 * sw + x0, (1.0 - tx) * ty), (y1 * sw + x1, tx * ty)] {
                if small[at][3] > 0.0 {
                    for k in 0..3 {
                        sum[k] += small[at][k] * much;
                    }
                    sum[3] += much;
                }
            }
            if sum[3] > 0.0 {
                out[i] = [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3], 1.0];
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A near red square on a far blue ground.
    fn square() -> Layers {
        let (width, height) = (120, 80);
        let inside = |i: usize| (40..80).contains(&(i % width)) && (20..60).contains(&(i / width));
        let rgb: Vec<u8> = (0..width * height).flat_map(|i| if inside(i) { [220, 30, 30] } else { [20, 40, 200] }).collect();
        let depth: Vec<f32> = (0..width * height).map(|i| if inside(i) { 0.9 } else { 0.1 }).collect();
        cut(&rgb, &depth, width, height)
    }

    #[test]
    fn a_near_thing_is_cut_out_of_the_ground() {
        let layers = square();
        assert_eq!(layers.things.len(), 2);
        let (thing, ground) = (layers.at([0.5, 0.5]).unwrap(), layers.at([0.05, 0.05]).unwrap());
        assert_ne!(thing, ground);
        assert!(layers.things[thing].depth > layers.things[ground].depth);
        let edges = layers.things[thing].edges;
        assert!((edges[0] - 1.0 / 3.0).abs() < 0.03 && (edges[3] - 0.75).abs() < 0.03, "{edges:?}");
    }

    #[test]
    fn behind_a_thing_is_the_ground() {
        let layers = square();
        let middle = (40 * layers.width + 60) * 3;
        let [r, _, b] = [layers.behind[middle], layers.behind[middle + 1], layers.behind[middle + 2]];
        assert!(b > 150 && r < 60, "{r} {b}");
    }
}
