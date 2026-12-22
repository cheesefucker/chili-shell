//! The wallpaper cut into things, like paper for an appliqué. One small network guesses how near
//! every point is, which tells what may be a thing; another one cuts each of them out along its
//! outline; and the edges are brought to the colours of the picture.

use std::{
    env, fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::UNIX_EPOCH,
};

use anyhow::{Context, Result, ensure};
use rten::{Model, RunOptions, ThreadPool, ValueOrView};
use rten_tensor::{NdTensor, prelude::*};

/// The short side of what the network sees. It takes squares of 14 pixels.
const SHORT: usize = 518;
const SQUARE: usize = 14;
/// What it has guessed is kept for so many pictures.
const KEPT: usize = 60;
/// It changes when the same picture would be cut in another way.
const VERSION: u32 = 1;

/// A thing on the picture, or a whole layer of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thing {
    /// Left, top, right, bottom, from 0 to 1.
    pub edges: [f32; 4],
    /// Its part of the picture.
    pub share: f32,
    /// 1 is the nearest.
    pub depth: f32,
    /// Its sheet: 0 is the farthest one.
    pub level: u8,
}

/// The picture taken apart, smaller than the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Layers {
    pub width: usize,
    pub height: usize,
    /// Which thing every point belongs to.
    pub labels: Vec<u8>,
    pub things: Vec<Thing>,
    /// The picture as it would be without the thing at every point, red, green, blue.
    pub behind: Vec<u8>,
    /// For the shader, as large as the screen, in the order of `B8G8R8A8`: green is the number of
    /// the thing, red its sheet.
    pub across: u32,
    pub down: u32,
    pub map: Vec<u8>,
}

impl Layers {
    /// The map for the screen: at an edge a point belongs to the thing that has its colour there.
    fn sharp(&self, small: &[u8], large: &image::RgbImage) -> Vec<u8> {
        let (across, down) = (large.width() as usize, large.height() as usize);
        let mut map = vec![0u8; across * down * 4];
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
        let rows = down.div_ceil(threads).max(1);
        std::thread::scope(|scope| {
            for (part, map) in map.chunks_mut(rows * across * 4).enumerate() {
                scope.spawn(move || {
                    for (i, to) in map.chunks_exact_mut(4).enumerate() {
                        let (x, y) = (i % across, part * rows + i / across);
                        let (fx, fy) = ((x as f32 + 0.5) * self.width as f32 / across as f32, (y as f32 + 0.5) * self.height as f32 / down as f32);
                        let label = self.owner(small, large.get_pixel(x as u32, y as u32).0, fx, fy);
                        to.copy_from_slice(&[0, label, self.things[label as usize].level, 255]);
                    }
                });
            }
        });
        // What is nearer takes its outline along, and no crumbs of it are left on the far sheet.
        let rim: Vec<(i32, i32)> = (-RIM..=RIM)
            .flat_map(|y| (-RIM..=RIM).map(move |x| (x, y)))
            .filter(|(x, y)| x * x + y * y <= RIM * RIM + 1)
            .collect();
        let mut wide = vec![0u8; map.len()];
        std::thread::scope(|scope| {
            for (part, wide) in wide.chunks_mut(rows * across * 4).enumerate() {
                let (map, rim) = (&map, &rim);
                scope.spawn(move || {
                    for (i, to) in wide.chunks_exact_mut(4).enumerate() {
                        let (x, y) = ((i % across) as i32, (part * rows + i / across) as i32);
                        let at = |(dx, dy): &(i32, i32)| {
                            let (x, y) = ((x + dx).clamp(0, across as i32 - 1), (y + dy).clamp(0, down as i32 - 1));
                            let i = (y as usize * across + x as usize) * 4;
                            (map[i + 2], map[i + 1])
                        };
                        let own = at(&(0, 0));
                        let (level, label) = rim.iter().map(at).filter(|other| other.0 > own.0).max().unwrap_or(own);
                        to.copy_from_slice(&[0, label, level, 255]);
                    }
                });
            }
        });
        wide
    }

    fn owner(&self, small: &[u8], color: [u8; 3], fx: f32, fy: f32) -> u8 {
        let (cx, cy) = ((fx as usize).min(self.width - 1), (fy as usize).min(self.height - 1));
        let own = self.labels[cy * self.width + cx];
        let around = || (cy.saturating_sub(1)..(cy + 2).min(self.height)).flat_map(|y| (cx.saturating_sub(1)..(cx + 2).min(self.width)).map(move |x| (x, y)));
        if around().all(|(x, y)| self.labels[y * self.width + x] == own) {
            return own;
        }
        let unlike = |(x, y): (usize, usize)| {
            let i = y * self.width + x;
            let far = (x as f32 + 0.5 - fx).powi(2) + (y as f32 + 0.5 - fy).powi(2);
            (0..3).map(|c| (small[i * 3 + c] as f32 - color[c] as f32).powi(2)).sum::<f32>() + far * 300.0
        };
        around().min_by(|a, b| unlike(*a).total_cmp(&unlike(*b))).map_or(own, |(x, y)| self.labels[y * self.width + x])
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
/// How much nearer a thing is than what it lies on.
const ABOVE: f32 = 0.05;
/// So many points of the screen around a thing go with it.
const RIM: i32 = 3;
/// The things lie on so many sheets; the shader looks at each of them.
pub const LEVELS: usize = 10;

/// A file of the networks, which the package brings: Depth Anything V2 and EdgeTAM.
fn model(name: &str) -> Result<Model> {
    let home = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".local/share")));
    let file = env::var_os("CHILI_MODELS")
        .map(PathBuf::from)
        .into_iter()
        .chain(home.map(|dir| dir.join("chili-shell/models")))
        .chain([PathBuf::from("/usr/share/chili-shell/models")])
        .map(|dir| dir.join(name))
        .find(|path| path.is_file())
        .with_context(|| format!("{name} is not installed"))?;
    Ok(Model::load_file(file)?)
}

/// Takes a picture apart as it is seen on a screen of this size. It takes a few seconds, and much
/// less if the picture is known.
pub fn read(path: &Path, screen: [u32; 2]) -> Result<Layers> {
    // Nobody waits for it: everything else goes first.
    unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 10) };
    let [across, down] = screen.map(|v| v.max(1) as f32);
    let scale = SHORT as f32 / across.min(down);
    // A very long screen is seen smaller, or it would take too long.
    let side = |v: f32| (((v * scale).min(SHORT as f32 * 2.4) / SQUARE as f32).round() as usize).max(1) * SQUARE;
    let (width, height) = (side(across), side(down));
    let image = image::ImageReader::open(path)?.with_guessed_format()?.decode()?;
    let image = super::picture::cut(image, screen[0], screen[1]).into_rgb8();
    let small = image::imageops::resize(&image, width as u32, height as u32, image::imageops::FilterType::Triangle);
    let rgb = small.as_raw();
    let kept = keep(path, width, height);
    let known = kept.as_ref().and_then(|file| fs::read(file).ok()).filter(|known| known.len() == width * height * 2);
    let known = match known {
        Some(known) => known,
        None => {
            let mut known = guess(rgb, width, height)?;
            let depth = unit(&known);
            let pieces = pieces(rgb, &depth, width, height);
            // Without the second network it is cut by the depth alone.
            let shapes = carve(&small, &guesses(&pieces)).unwrap_or_else(|error| {
                log::warn!("the wallpaper is cut only by its depth: {error:#}");
                Vec::new()
            });
            let names = lay(&pieces, shapes);
            known.extend(pieces.of.iter().map(|p| names[*p as usize] as u8));
            if let Some(file) = kept {
                store(&file, &known);
            }
            known
        }
    };
    let (depth, labels) = known.split_at(width * height);
    let mut layers = assemble(rgb, &unit(depth), labels, width, height);
    layers.map = layers.sharp(rgb, &image);
    layers.across = image.width();
    layers.down = image.height();
    Ok(layers)
}

fn unit(depth: &[u8]) -> Vec<f32> {
    depth.iter().map(|v| *v as f32 / 255.0).collect()
}

/// Where what is known of this picture is kept: the depth and the numbers of the things.
fn keep(path: &Path, width: usize, height: usize) -> Option<PathBuf> {
    let dir = env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".cache")))?;
    let about = fs::metadata(path).ok()?;
    let changed = about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
    let mut hasher = DefaultHasher::new();
    (VERSION, path, about.len(), changed, width, height).hash(&mut hasher);
    Some(dir.join("chili-shell/layers").join(format!("{:016x}", hasher.finish())))
}

fn store(file: &Path, depth: &[u8]) {
    let Some(dir) = file.parent() else { return };
    if let Err(error) = fs::create_dir_all(dir).and_then(|()| fs::write(file, depth)) {
        log::warn!("cannot keep the layers of the wallpaper: {error}");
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
    let model = model("depth.onnx")?;
    let input = NdTensor::<f32, 4>::from_fn([1, 3, height, width], |[_, c, y, x]| {
        taught(rgb[(y * width + x) * 3 + c], c)
    });
    let output = model.run_one((&input).into(), None)?;
    let output: NdTensor<f32, 3> = output.try_into().map_err(|_| anyhow::anyhow!("the model answers with something else"))?;
    ensure!(output.shape() == [1, height, width], "the model answers in another size");
    let depth: Vec<f32> = output.iter().copied().collect();
    let (low, high) = depth.iter().fold((f32::MAX, f32::MIN), |(low, high), v| (low.min(*v), high.max(*v)));
    let range = (high - low).max(1e-6);
    Ok(depth.iter().map(|v| ((v - low) / range * 255.0).round() as u8).collect())
}

/// A colour as both networks were taught to see it.
fn taught(v: u8, c: usize) -> f32 {
    (v as f32 / 255.0 - [0.485, 0.456, 0.406][c]) / [0.229, 0.224, 0.225][c]
}

/// The side of the square that the second network sees.
const SEEN: usize = 1024;

/// Asks the second network for the outline of everything that may be a thing.
fn carve(picture: &image::RgbImage, guesses: &[Guess]) -> Result<Vec<Shape>> {
    let (eye, hand) = (model("vision_encoder.onnx")?, model("prompt_encoder_mask_decoder.onnx")?);
    let square = image::imageops::resize(picture, SEEN as u32, SEEN as u32, image::imageops::FilterType::Triangle);
    let input = NdTensor::<f32, 4>::from_fn([1, 3, SEEN, SEEN], |[_, c, y, x]| taught(square.get_pixel(x as u32, y as u32)[c], c));
    let sights = ["image_embeddings.0", "image_embeddings.1", "image_embeddings.2"];
    let outs = sights.iter().map(|name| Ok(eye.node_id(name)?)).collect::<Result<Vec<_>>>()?;
    let seen: Vec<NdTensor<f32, 4>> = eye
        .run(vec![(eye.node_id("pixel_values")?, (&input).into())], &outs, None)?
        .into_iter()
        .map(|v| v.try_into().map_err(|_| anyhow::anyhow!("the model sees something else")))
        .collect::<Result<_>>()?;
    let (points_in, marks_in, boxes_in) = (hand.node_id("input_points")?, hand.node_id("input_labels")?, hand.node_id("input_boxes")?);
    let seen_in = sights.iter().map(|name| Ok(hand.node_id(name)?)).collect::<Result<Vec<_>>>()?;
    let outs = [hand.node_id("iou_scores")?, hand.node_id("pred_masks")?];
    let ask = |guess: &Guess, boxed: bool, pool: &Arc<ThreadPool>| -> Result<Vec<Shape>> {
        let points = inner(&guess.shape);
        if points.is_empty() {
            return Ok(Vec::new());
        }
        let count = points.len();
        let points = NdTensor::from_data([1, 1, count, 2], points.concat());
        let marks = NdTensor::<i32, 3>::from_data([1, 1, count], vec![1; count]);
        let edges: Vec<f32> = if boxed { guess.edges.iter().map(|v| v * SEEN as f32).collect() } else { Vec::new() };
        let boxes = NdTensor::<f32, 3>::from_data([1, usize::from(boxed), 4], edges);
        let mut input: Vec<(rten::NodeId, ValueOrView)> = vec![(points_in, (&points).into()), (marks_in, (&marks).into()), (boxes_in, (&boxes).into())];
        input.extend(seen_in.iter().zip(&seen).map(|(id, v)| (*id, v.into())));
        let mut answer = hand.run(input, &outs, Some(RunOptions::default().with_thread_pool(Some(pool.clone()))))?.into_iter();
        let mut next = || answer.next().context("the model says too little");
        let scores: NdTensor<f32, 3> = next()?.try_into().map_err(|_| anyhow::anyhow!("no scores"))?;
        let masks: NdTensor<f32, 5> = next()?.try_into().map_err(|_| anyhow::anyhow!("no masks"))?;
        ensure!(masks.shape()[3..] == [MASK, MASK], "the masks have another size");
        // It offers a part, a thing and the whole; only what is like the guess is meant.
        Ok((0..masks.shape()[2])
            .filter_map(|k| {
                let inside: Vec<f32> = masks.slice((0, 0, k)).iter().copied().collect();
                let shape: Vec<bool> = inside.iter().map(|v| *v > 0.0).collect();
                let (sure, like) = (scores[[0, 0, k]], alike(&shape, &guess.shape));
                (sure > 0.4 && like > 0.5).then_some(Shape { inside, score: sure * like })
            })
            .collect())
    };
    // One thread for each question is faster than many for one.
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).max(1);
    let next = AtomicUsize::new(0);
    let shapes = std::thread::scope(|scope| {
        let work = || {
            let pool = Arc::new(ThreadPool::with_num_threads(1));
            let mut found = Vec::new();
            loop {
                let n = next.fetch_add(1, Ordering::Relaxed);
                let Some(guess) = guesses.get(n / 2) else { return Ok(found) };
                found.extend(ask(guess, n % 2 == 0, &pool)?);
            }
        };
        let all: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        all.into_iter().map(|one| one.join().expect("a thread that cuts")).collect::<Result<Vec<Vec<Shape>>>>()
    })?;
    Ok(shapes.into_iter().flatten().collect())
}

/// Up to four points deep inside of a shape, for a square of `SEEN` points.
fn inner(shape: &[bool]) -> Vec<[f32; 2]> {
    let mut deep: Vec<u32> = shape.iter().map(|inside| if *inside { 1000 } else { 0 }).collect();
    // The edge of the picture is no edge of the thing, but its middle is better.
    let rim = 40;
    let near = |deep: &[u32], i: usize, back: bool| {
        let (x, y) = (i % MASK, i / MASK);
        if back {
            let right = if x + 1 < MASK { deep[i + 1] } else { rim };
            right.min(if y + 1 < MASK { deep[i + MASK] } else { rim })
        } else {
            let left = if x > 0 { deep[i - 1] } else { rim };
            left.min(if y > 0 { deep[i - MASK] } else { rim })
        }
    };
    for i in 0..deep.len() {
        deep[i] = deep[i].min(near(&deep, i, false) + 1);
    }
    for i in (0..deep.len()).rev() {
        deep[i] = deep[i].min(near(&deep, i, true) + 1);
    }
    let mut points = Vec::new();
    while points.len() < 4 {
        let Some((i, most)) = deep.iter().copied().enumerate().max_by_key(|(_, v)| *v).filter(|(_, v)| *v >= 3) else { break };
        let (x, y) = ((i % MASK) as f32, (i / MASK) as f32);
        let step = (SEEN / MASK) as f32;
        points.push([(x + 0.5) * step, (y + 0.5) * step]);
        let around = (most as f32 * 1.6).max(12.0);
        for (k, v) in deep.iter_mut().enumerate() {
            if ((k % MASK) as f32 - x).hypot((k / MASK) as f32 - y) < around {
                *v = 0;
            }
        }
    }
    points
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

/// Small pieces of one colour and depth, and what is known of them.
struct Pieces {
    width: usize,
    height: usize,
    /// The piece of every point.
    of: Vec<u32>,
    /// How many points each has, and its mean colour and depth.
    size: Vec<f32>,
    mean: Vec<[f32; 4]>,
    /// Two that touch, and how long their border is.
    borders: Vec<(u32, u32, f32)>,
}

/// The picture is `rgb`, and the depth of every point goes from 0 to 1.
fn pieces(rgb: &[u8], depth: &[f32], width: usize, height: usize) -> Pieces {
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
    Pieces { width, height, of: pieces, size, mean, borders }
}

impl Pieces {
    fn count(&self) -> f32 {
        (self.width * self.height) as f32
    }

    /// The pieces that are equally far are one thing. The larger `ease` is, the fewer there are.
    fn grow(&self, ease: f32) -> Sets {
        let Self { mean, borders, .. } = self;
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
        let mut sets = Sets::new(self.size.iter().map(|s| s / self.count()).collect());
        sets.grow(&mut alike, ease);
        sets
    }

    /// Gives what is no thing of its own to its neighbours; returns the thing of every piece.
    fn clean(&self, mut sets: Sets) -> Vec<u32> {
        let Self { width, height, size, mean, borders, .. } = self;
        let (width, height, count) = (*width, *height, self.count());
        // What is too small or only a thin line along another thing goes to the neighbour of its colour.
        let mut least = LEAST;
        loop {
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
            for &(a, b, long) in borders {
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
                let weak = area[thing] / (count) < least || 2.0 * area[thing] / around[thing].max(1.0) < thin;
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
                    return names;
                }
                least *= 1.4;
            }
        }
    }
}

/// How alike two shapes are, from 0 to 1.
fn alike(a: &[bool], b: &[bool]) -> f32 {
    let (mut both, mut any) = (0u32, 0u32);
    for (a, b) in a.iter().zip(b) {
        both += u32::from(*a && *b);
        any += u32::from(*a || *b);
    }
    both as f32 / any.max(1) as f32
}

/// The answers of the network that cuts are squares of so many points.
const MASK: usize = 256;

/// The shape of something that may be a thing, on such a square.
struct Guess {
    shape: Vec<bool>,
    /// Left, top, right, bottom, from 0 to 1.
    edges: [f32; 4],
}

/// What was cut out: above 0 is inside.
struct Shape {
    inside: Vec<f32>,
    /// How sure it is, from 0 to 1.
    score: f32,
}

/// What may be a thing, by the depth: from the whole figures to their parts.
fn guesses(pieces: &Pieces) -> Vec<Guess> {
    let mut all: Vec<Guess> = Vec::new();
    for ease in [EASE * 20.0, EASE * 8.0, EASE * 3.0, EASE] {
        let names = pieces.clean(pieces.grow(ease));
        let labels: Vec<u8> = pieces.of.iter().map(|p| names[*p as usize] as u8).collect();
        for (n, thing) in things(&labels, None, pieces.width, pieces.height).iter().enumerate() {
            if !(0.004..0.6).contains(&thing.share) {
                continue;
            }
            let shape: Vec<bool> = (0..MASK * MASK)
                .map(|i| labels[(i / MASK * pieces.height / MASK) * pieces.width + (i % MASK) * pieces.width / MASK] == n as u8)
                .collect();
            if all.iter().all(|g| alike(&g.shape, &shape) < 0.8) {
                all.push(Guess { shape, edges: thing.edges });
            }
        }
    }
    all
}

/// Lays the shapes over the pieces. What none of them covers is told apart by the depth.
fn lay(pieces: &Pieces, mut shapes: Vec<Shape>) -> Vec<u32> {
    let (width, height) = (pieces.width, pieces.height);
    shapes.sort_by(|a, b| b.score.total_cmp(&a.score));
    let many = pieces.size.len();
    let mut owner: Vec<Option<usize>> = vec![None; many];
    // The mean depth and the size of what each shape has taken.
    let mut taken: Vec<(f32, f32)> = Vec::new();
    for shape in &shapes {
        // How much of every piece is inside.
        let mut part = vec![0.0f32; many];
        for (i, piece) in pieces.of.iter().enumerate() {
            part[*piece as usize] += f32::from(soft(&shape.inside, (i % width) as f32 / width as f32, (i / width) as f32 / height as f32) > 0.0);
        }
        let inside: Vec<usize> = (0..many).filter(|p| part[*p] > pieces.size[*p] * 0.5).collect();
        let area: f32 = inside.iter().map(|p| pieces.size[*p]).sum();
        if area < LEAST * pieces.count() {
            continue;
        }
        let deep = inside.iter().map(|p| pieces.size[*p] * pieces.mean[*p][3]).sum::<f32>() / area;
        let free: f32 = inside.iter().filter(|p| owner[**p].is_none()).map(|p| pieces.size[*p]).sum();
        let n = taken.len();
        if free > area * 0.7 {
            // Something of its own, up to the edge of what is there.
            for p in &inside {
                owner[*p] = owner[*p].or(Some(n));
            }
        } else {
            // It lies on a larger one, if it is clearly nearer.
            let mut under: std::collections::HashMap<usize, f32> = std::collections::HashMap::new();
            for p in &inside {
                if let Some(o) = owner[*p] {
                    *under.entry(o).or_default() += pieces.size[*p];
                }
            }
            let Some((below, much)) = under.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
            let (depth, whole) = taken[below];
            if much < area * 0.7 || area > whole * 0.6 || (deep - depth).abs() < ABOVE {
                continue;
            }
            for p in &inside {
                if owner[*p].is_none_or(|o| o == below) {
                    owner[*p] = Some(n);
                }
            }
        }
        taken.push((deep, area));
    }
    // The pieces of one shape are joined, and so are those that are left, by their depth.
    let mut sets = pieces.grow(EASE * 8.0);
    let mut own = Sets::new(pieces.size.iter().map(|s| s / pieces.count()).collect());
    for &(a, b, _) in &pieces.borders {
        let same = match (owner[a as usize], owner[b as usize]) {
            (None, None) => sets.root(a) == sets.root(b),
            (one, other) => one == other,
        };
        if same {
            let (a, b) = (own.root(a), own.root(b));
            if a != b {
                own.join(a, b, 0.0);
            }
        }
    }
    pieces.clean(own)
}

/// Between the four nearest points of a square.
fn soft(mask: &[f32], x: f32, y: f32) -> f32 {
    let at = |v: f32| (v * MASK as f32 - 0.5).clamp(0.0, MASK as f32 - 1.0);
    let (x, y) = (at(x), at(y));
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(MASK - 1), (y0 + 1).min(MASK - 1));
    let (tx, ty) = (x - x0 as f32, y - y0 as f32);
    let row = |y: usize| mask[y * MASK + x0] * (1.0 - tx) + mask[y * MASK + x1] * tx;
    row(y0) * (1.0 - ty) + row(y1) * ty
}

/// What is known of the things with these numbers.
fn things(labels: &[u8], depth: Option<&[f32]>, width: usize, height: usize) -> Vec<Thing> {
    let count = labels.iter().max().map_or(0, |most| *most as usize + 1);
    let mut found = vec![Thing { edges: [1.0, 1.0, 0.0, 0.0], share: 0.0, depth: 0.0, level: 0 }; count];
    for (i, label) in labels.iter().enumerate() {
        let thing = &mut found[*label as usize];
        let (x, y) = ((i % width) as f32 / width as f32, (i / width) as f32 / height as f32);
        let e = &mut thing.edges;
        *e = [e[0].min(x), e[1].min(y), e[2].max(x + 1.0 / width as f32), e[3].max(y + 1.0 / height as f32)];
        thing.share += 1.0;
        thing.depth += depth.map_or(0.0, |d| d[i]);
    }
    for thing in &mut found {
        thing.depth /= thing.share;
        thing.share /= labels.len() as f32;
    }
    found
}

/// Every thing is flat and on one of a few levels, one over another.
fn assemble(rgb: &[u8], depth: &[f32], labels: &[u8], width: usize, height: usize) -> Layers {
    let mut found = things(labels, Some(depth), width, height);
    let mut order: Vec<usize> = (0..found.len()).collect();
    order.sort_by(|a, b| found[*a].depth.total_cmp(&found[*b].depth));
    let behind = behind(rgb, depth, labels, &found, width, height);
    // By their order as much as by the depth itself, so that they part evenly.
    let last = order.len().saturating_sub(1).max(1) as f32;
    let (low, high) = (order.first().map_or(0.0, |i| found[*i].depth), order.last().map_or(1.0, |i| found[*i].depth));
    for (place, i) in order.iter().enumerate() {
        let far = (found[*i].depth - low) / (high - low).max(0.01);
        let level = 0.5 * far + 0.5 * place as f32 / last;
        found[*i].level = (level * (LEVELS - 1) as f32).round() as u8;
    }
    Layers { width, height, labels: labels.to_vec(), things: found, behind, across: 0, down: 0, map: Vec::new() }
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
        let pieces = pieces(&rgb, &depth, width, height);
        let names = lay(&pieces, Vec::new());
        let labels: Vec<u8> = pieces.of.iter().map(|p| names[*p as usize] as u8).collect();
        assemble(&rgb, &depth, &labels, width, height)
    }

    #[test]
    fn a_shape_cuts_out_what_the_depth_does_not_show() {
        // Two halves of two colours, equally far.
        let (width, height) = (128, 64);
        let left = |i: usize| i % width < 64;
        let rgb: Vec<u8> = (0..width * height).flat_map(|i| if left(i) { [200, 200, 20] } else { [20, 200, 200] }).collect();
        let depth = vec![0.5; width * height];
        let pieces = pieces(&rgb, &depth, width, height);
        let inside = (0..MASK * MASK).map(|i| if i % MASK < MASK / 2 { 5.0 } else { -5.0 }).collect();
        let names = lay(&pieces, vec![Shape { inside, score: 0.9 }]);
        let at = |x: usize| names[pieces.of[20 * width + x] as usize];
        assert_eq!(at(5), at(50));
        assert_ne!(at(5), at(100));
    }

    #[test]
    fn a_near_thing_is_cut_out_of_the_ground() {
        let layers = square();
        assert_eq!(layers.things.len(), 2);
        let (thing, ground) = (layers.at([0.5, 0.5]).unwrap(), layers.at([0.05, 0.05]).unwrap());
        assert_ne!(thing, ground);
        assert!(layers.things[thing].depth > layers.things[ground].depth);
        assert_eq!((layers.things[thing].level, layers.things[ground].level), (LEVELS as u8 - 1, 0));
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
