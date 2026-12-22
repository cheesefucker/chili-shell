//! What lives on the wallpaper: frames that look at the things on it like a computer, jump to
//! them, follow them, let go and find others, one more that follows the pointer; and what is done
//! with the picture taken apart: near things go after the pointer more than far ones, and now and
//! then a few things or a whole layer break for a moment.

use std::time::{Duration, Instant};

use chili_gfx::{TextureId, shaders};

use crate::{
    shell::Shell,
    system::layers::Layers,
    ui::{
        marks::Marks,
        motion::Spring,
        paint::{Paint, Uniforms},
        text::Font,
        theme::{DOT, Theme, alpha},
    },
};

/// Besides the one that follows the pointer.
const FRAMES: usize = 2;
const TICK: Duration = Duration::from_millis(50);
/// The shader breaks no more things at once.
const BREAKS: usize = 4;
/// How they break, see layers.frag.
const KINDS: f32 = 5.0;
/// Seconds of peace between two breaks, and how much longer it may last.
const PEACE: f32 = 5.0;
const MORE_PEACE: f32 = 11.0;
/// How far the nearest things go after the pointer, in pixels.
const PARALLAX: f32 = 22.0;
const ROOM: f32 = 20.0;

/// A small random source; nothing here needs more.
struct Dice(u64);

impl Dice {
    fn new() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0x9e37_79b9, |d| d.as_nanos() as u64);
        Self(seed | 1)
    }

    /// From 0 to 1.
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    fn chance(&mut self, share: f32) -> bool {
        self.next() < share
    }
}

#[derive(Clone, Default)]
struct Frame {
    thing: Option<usize>,
    edges: Option<[f32; 4]>,
    left: f32,
    blink: u32,
    kind: u32,
    /// As it is drawn: the edges, or nothing while it blinks.
    shown: Option<[f32; 4]>,
}

/// A thing, or a layer between two depths, that is broken.
struct Break {
    thing: Option<usize>,
    depths: [f32; 2],
    kind: f32,
    seed: f32,
    far: f32,
    start: Instant,
    /// In seconds.
    life: f32,
}

impl Break {
    /// How strong it is now: it comes at once, holds on in jerks and lets go.
    fn power(&self) -> f32 {
        let Some(age) = Instant::now().checked_duration_since(self.start) else { return 0.0 };
        let t = age.as_secs_f32() / self.life;
        if t >= 1.0 {
            return 0.0;
        }
        let jerk = if (t * 7.0 + self.seed).fract() < 0.22 { 0.35 } else { 1.0 };
        (1.0 - t).sqrt() * jerk
    }
}

pub struct Backdrop {
    dice: Dice,
    size: [f32; 2],
    /// The picture the things were found for.
    known: Option<(usize, [u32; 2])>,
    /// Boxes of the things on this screen: left, top, right, bottom.
    things: Vec<[f32; 4]>,
    frames: Vec<Frame>,
    hand: Option<[f32; 2]>,
    /// Somebody is here: the frames stand still soon after the pointer does.
    awake_until: Option<Instant>,
    /// After a minute nothing happens by itself.
    watched_until: Option<Instant>,
    /// Long enough to finish a change when it does not move otherwise.
    burst_until: Option<Instant>,
    next_tick: Instant,
    /// The picture taken apart.
    layers: Option<Layers>,
    breaks: Vec<Break>,
    /// The clock of the breaks.
    began: Instant,
    break_at: Instant,
    /// Where the pointer pulls the layers, from -1 to 1.
    lean: [Spring; 2],
    /// How far that is now, in pixels.
    shift: [f32; 2],
    /// When it has to be drawn again by itself.
    pub due: Option<Instant>,
}

impl Backdrop {
    pub fn new() -> Self {
        let mut dice = Dice::new();
        let break_at = Instant::now() + Duration::from_secs_f32(PEACE + dice.next() * MORE_PEACE);
        Self {
            dice,
            size: [0.0; 2],
            known: None,
            things: Vec::new(),
            frames: vec![Frame::default(); FRAMES + 1],
            hand: None,
            awake_until: None,
            watched_until: None,
            burst_until: None,
            next_tick: Instant::now(),
            layers: None,
            breaks: Vec::new(),
            began: Instant::now(),
            break_at,
            lean: std::array::from_fn(|_| Spring::new(0.0, 60.0, 15.0).precision(0.001)),
            shift: [0.0; 2],
            due: None,
        }
    }

    pub fn stir(&mut self) {
        let now = Instant::now();
        self.awake_until = Some(now + Duration::from_secs(5));
        self.watched_until = Some(now + Duration::from_secs(60));
    }

    fn awake(&self) -> bool {
        self.awake_until.is_some_and(|t| Instant::now() < t)
    }

    fn watched(&self) -> bool {
        self.watched_until.is_some_and(|t| Instant::now() < t)
    }

    fn bursting(&self) -> bool {
        self.burst_until.is_some_and(|t| Instant::now() < t)
    }

    /// The frames run now.
    fn running(&self, shell: &Shell, alive: bool) -> bool {
        shell.theme.vision() > 0.0 && ((alive && self.awake()) || self.bursting())
    }

    /// Finds the things of the picture on a screen of this size.
    fn find(&mut self, shell: &Shell) {
        let [width, height] = self.size;
        self.things.clear();
        if width < 100.0 || height < 100.0 {
            return;
        }
        if let Some(layers) = &self.layers {
            let mut things: Vec<_> = layers.things.iter().filter(|t| t.share < 0.3).collect();
            things.sort_by(|a, b| b.depth.total_cmp(&a.depth));
            for [l, t, r, b] in things.into_iter().map(|t| t.edges) {
                let b = [(l * width).max(16.0), (t * height).max(16.0), (r * width).min(width - 16.0), (b * height).min(height - 16.0)];
                if b[2] - b[0] > 24.0 && b[3] - b[1] > 24.0 {
                    self.things.push(b);
                }
            }
        } else if let Some(picture) = &shell.theme.scheme.picture
            && picture.size[0] > 0
            && picture.size[1] > 0
        {
            // As the picture is cropped.
            let [pw, ph] = [picture.size[0] as f32, picture.size[1] as f32];
            let scale = (width / pw).max(height / ph);
            let (wide, high) = (pw * scale, ph * scale);
            let (left, top) = ((width - wide) / 2.0, (height - high) / 2.0);
            for &[x, y, w, h] in &picture.regions {
                let (x, y, w, h) = (x as f32, y as f32, w as f32, h as f32);
                let b = [
                    (left + x * wide).max(16.0),
                    (top + y * high).max(16.0),
                    (left + (x + w) * wide).min(width - 16.0),
                    (top + (y + h) * high).min(height - 16.0),
                ];
                // Most of it has to be on the screen.
                if b[2] - b[0] > (w * wide * 0.7).max(24.0) && b[3] - b[1] > (h * high * 0.7).max(24.0) {
                    self.things.push(b);
                }
            }
        }
        // There is nothing to see on a plain picture, or it was not searched.
        let short = width.min(height);
        while self.things.len() < 8 {
            let w = short * (0.06 + 0.16 * self.dice.next());
            let h = short * (0.06 + 0.16 * self.dice.next());
            let x = 40.0 + self.dice.next() * (width - w - 80.0);
            let y = 40.0 + self.dice.next() * (height - h - 80.0);
            self.things.push([x, y, x + w, y + h]);
        }
    }

    /// Looks for other things.
    pub fn change(&mut self) {
        self.stir();
        for (i, frame) in self.frames.iter_mut().enumerate().take(FRAMES) {
            frame.thing = None;
            frame.blink = 0;
            frame.left = 0.1 + i as f32 * 0.07;
        }
        self.burst_until = Some(Instant::now() + Duration::from_millis(2500));
    }

    fn free(&mut self) -> Option<usize> {
        let left: Vec<usize> = (0..self.things.len()).filter(|i| !self.frames.iter().any(|f| f.thing == Some(*i))).collect();
        if left.is_empty() {
            return None;
        }
        // The first ones are more notable.
        let pick = (self.dice.next().powf(1.5) * left.len() as f32) as usize;
        Some(left[pick.min(left.len() - 1)])
    }

    fn aim(&mut self, i: usize, thing: usize) {
        let b = self.things[thing];
        let area = (b[2] - b[0]) * (b[3] - b[1]) / (self.size[0] * self.size[1]);
        let left = 2.0 + self.dice.next() * 5.0;
        // A large one does not hide the picture.
        let kind = if area > 0.06 || self.dice.chance(0.5) {
            u32::from(self.dice.chance(0.3))
        } else {
            2 + (self.dice.next() * 5.0) as u32
        };
        let far = 30.0 + self.dice.next() * 90.0;
        let frame = &mut self.frames[i];
        frame.thing = Some(thing);
        frame.left = left;
        frame.kind = kind;
        if frame.edges.is_none() {
            // Closes in on it.
            frame.edges = Some([b[0] - far, b[1] - far, b[2] + far, b[3] + far]);
        }
    }

    /// The frame of the pointer does not wait for the others.
    fn track(&mut self) {
        let frame = &mut self.frames[FRAMES];
        let Some([x, y]) = self.hand else {
            frame.edges = None;
            frame.shown = None;
            return;
        };
        // The smallest thing under the pointer, or just the place around it.
        let mut least = self.size[0] * self.size[1] * 0.2;
        let mut best = None;
        for b in &self.things {
            let area = (b[2] - b[0]) * (b[3] - b[1]);
            if x > b[0] && x < b[2] && y > b[1] && y < b[3] && area < least {
                least = area;
                best = Some(*b);
            }
        }
        let goal = best.map_or([x - 28.0, y - 28.0, x + 28.0, y + 28.0], |b| [b[0] - 8.0, b[1] - 8.0, b[2] + 8.0, b[3] + 8.0]);
        frame.edges = Some(goal);
        frame.kind = 1;
        frame.thing = None;
        frame.shown = Some(goal);
    }

    fn step(&mut self) {
        let tick = TICK.as_secs_f32();
        for i in 0..FRAMES {
            self.frames[i].left -= tick;
            if self.frames[i].blink > 0 {
                // Lost it.
                self.frames[i].blink -= 1;
                if self.frames[i].blink == 0 {
                    self.frames[i].edges = None;
                    self.frames[i].left = 0.3 + self.dice.next() * 1.5;
                }
            } else if self.frames[i].left <= 0.0 {
                let next = if self.frames[i].thing.is_none() || self.dice.chance(0.55) { self.free() } else { None };
                match next {
                    Some(thing) => self.aim(i, thing),
                    None => {
                        let frame = &mut self.frames[i];
                        frame.thing = None;
                        frame.blink = if frame.edges.is_some() { 6 } else { 0 };
                        frame.left = 0.5;
                    }
                }
            }
            let frame = self.frames[i].clone();
            let Some(edges) = frame.edges else {
                self.frames[i].shown = None;
                continue;
            };
            let Some(goal) = frame.thing.and_then(|t| self.things.get(t).copied()) else {
                // After a change the old frames wait for their turn where they are.
                self.frames[i].shown = if frame.blink % 2 == 1 { None } else { Some(edges) };
                continue;
            };
            // Never quite sure where the edges are.
            let mut next = edges;
            for (n, at) in next.iter_mut().enumerate() {
                let jitter = if self.dice.chance(0.05) { (self.dice.next() - 0.5) * 18.0 } else { 0.0 };
                *at += (goal[n] - *at) * 0.38 + jitter;
            }
            self.frames[i].edges = Some(next);
            self.frames[i].shown = if frame.blink % 2 == 1 { None } else { Some(next) };
        }
        self.track();
    }

    /// The pointer over the wallpaper, or gone from it.
    pub fn pointer(&mut self, at: Option<[f32; 2]>) {
        self.hand = at;
        if at.is_some() {
            self.stir();
        }
        self.track();
    }

    /// The picture was taken apart: these are its things.
    pub fn cut(&mut self, layers: Layers) {
        self.layers = Some(layers);
        self.known = None;
    }

    pub fn uncut(&mut self) {
        if self.layers.take().is_some() {
            self.known = None;
        }
        self.breaks.clear();
    }

    /// Breaks one thing, or a layer if there is none.
    fn smash(&mut self, thing: Option<usize>, power: f32, wait: f32) {
        if self.breaks.is_empty() {
            self.began = Instant::now();
        }
        if self.breaks.len() >= BREAKS {
            return;
        }
        let low = self.dice.next() * 0.75;
        let depths = [low, low + 0.12 + 0.2 * self.dice.next()];
        // A layer has no shape to be left alone with.
        let kinds = if thing.is_some() { KINDS } else { KINDS - 1.0 };
        self.breaks.push(Break {
            thing,
            depths,
            kind: (self.dice.next() * kinds).floor().min(kinds - 1.0),
            seed: (self.dice.next() * 90.0).floor(),
            far: (34.0 + 60.0 * self.dice.next()) * (0.4 + 0.6 * power),
            start: Instant::now() + Duration::from_secs_f32(wait),
            life: 0.6 + 1.1 * self.dice.next(),
        });
    }

    /// Something breaks by itself: a few things one after another, or a layer.
    fn shatter(&mut self, power: f32) {
        let Some(layers) = &self.layers else { return };
        if power <= 0.0 {
            return;
        }
        // The ground is no thing.
        let mut things: Vec<usize> = (0..layers.things.len()).filter(|i| layers.things[*i].share < 0.45).collect();
        if things.is_empty() || self.dice.chance(0.25) {
            self.smash(None, power, 0.0);
            return;
        }
        let count = 1 + (self.dice.next() * (0.8 + 1.4 * power)) as usize;
        for n in 0..count.min(BREAKS) {
            if things.is_empty() {
                break;
            }
            let thing = things.swap_remove((self.dice.next() * things.len() as f32) as usize % things.len());
            let wait = n as f32 * (0.1 + 0.4 * self.dice.next());
            self.smash(Some(thing), power, wait);
        }
    }

    /// A tap breaks what is at this place.
    pub fn touch(&mut self, [x, y]: [f32; 2], power: f32) {
        let thing = self.layers.as_ref().and_then(|l| l.at([x / self.size[0].max(1.0), y / self.size[1].max(1.0)]));
        if power > 0.0 && thing.is_some() {
            self.smash(thing, power, 0.0);
        }
    }

    /// The picture is not drawn as it is.
    pub fn apart(&self) -> bool {
        self.layers.is_some() && (self.shift != [0.0; 2] || self.breaks.iter().any(|b| b.power() > 0.0))
    }

    pub fn draw_layers(&self, theme: &Theme, paint: &mut Paint, front: TextureId, [map, rest]: [TextureId; 2]) {
        let mut what = [[0.0; 4]; BREAKS];
        let mut how = [[0.0; 4]; BREAKS];
        for (i, one) in self.breaks.iter().take(BREAKS).enumerate() {
            what[i] = [one.thing.map_or(-1.0, |t| t as f32), one.depths[0], one.depths[1], one.kind];
            how[i] = [one.seed, one.power() * theme.breaks().min(1.0), one.far, 0.0];
        }
        let mut u = Uniforms::new(1.0);
        u.float(if self.breaks.is_empty() { 0.0 } else { self.began.elapsed().as_secs_f32() })
            .vec2(self.size)
            .vec4(theme.accent)
            .vec2(self.shift)
            .float(self.breaks.len() as f32)
            .float(DOT);
        for v in what.into_iter().chain(how) {
            u.vec4(v);
        }
        let all = [0.0, 0.0, self.size[0], self.size[1]];
        paint.effect("layers", shaders::LAYERS_FRAG, all, &mut u, [Some(front), Some(map), Some(rest), None]);
    }

    /// The layers go after the pointer; returns whether they move.
    fn follow(&mut self, power: f32, dt: f32) -> bool {
        let hand = self.hand.filter(|_| power > 0.0 && self.layers.is_some());
        let mut busy = false;
        for (i, lean) in self.lean.iter_mut().enumerate() {
            // Near things go away from it, as if one looked around them.
            lean.set(hand.map_or(0.0, |at| 1.0 - 2.0 * at[i] / self.size[i].max(1.0)));
            busy |= lean.step(dt);
            self.shift[i] = lean.value * PARALLAX * power * if i == 0 { 1.0 } else { 0.7 };
        }
        busy
    }

    /// `alive`: somebody may see it, and it may spend the power. Returns whether it moves evenly,
    /// and not only at the time of `due`.
    pub fn update(&mut self, shell: &Shell, size: [f32; 2], alive: bool, dt: f32) -> bool {
        let picture = shell.theme.scheme.picture.as_ref().map(|p| (p.regions.len(), p.size));
        if size != self.size || picture != self.known {
            self.size = size;
            self.known = picture;
            self.find(shell);
            self.change();
        }
        let now = Instant::now();
        if self.running(shell, alive) {
            if now >= self.next_tick {
                self.step();
                self.next_tick = now + TICK;
            }
        } else if shell.theme.vision() == 0.0 {
            for frame in &mut self.frames {
                frame.shown = None;
            }
        }
        self.breaks.retain(|one| now < one.start + Duration::from_secs_f32(one.life));
        // Now and then, while somebody is here to see it.
        if now >= self.break_at {
            self.break_at = now + Duration::from_secs_f32(PEACE + self.dice.next() * MORE_PEACE);
            if alive && self.watched() {
                self.shatter(shell.theme.breaks());
            }
        }
        let moving = self.follow(shell.theme.parallax(), dt);
        self.due = self.deadline(shell, alive);
        moving
    }

    fn deadline(&self, shell: &Shell, alive: bool) -> Option<Instant> {
        let now = Instant::now();
        let mut at = None::<Instant>;
        let mut take = |t: Instant| at = Some(at.map_or(t, |a| a.min(t)));
        if self.running(shell, alive) {
            take(self.next_tick.max(now));
        }
        if !self.breaks.is_empty() {
            take(now + Duration::from_millis(33));
        }
        if alive && self.watched() && self.layers.is_some() && shell.theme.breaks() > 0.0 {
            take(self.break_at);
        }
        // The frames stand still, so the last one is drawn once more.
        if let Some(t) = self.awake_until.filter(|t| *t > now) {
            take(t);
        }
        at
    }

    pub fn draw(&self, theme: &Theme, paint: &mut Paint, texture: Option<TextureId>) {
        let Some(texture) = texture else {
            return;
        };
        let [width, height] = self.size;
        let seen = theme.vision().min(1.0);
        if seen <= 0.0 {
            return;
        }
        for (i, frame) in self.frames.iter().enumerate() {
            let Some(edges) = frame.shown else {
                continue;
            };
            let [l, t, r, b] = edges.map(|at| (at / DOT).round() * DOT);
            let w = (r - l).max(24.0);
            let h = (b - t).max(24.0);
            let rect = [l - ROOM, t - ROOM, w + 2.0 * ROOM, h + 2.0 * ROOM];
            let lit = if i == FRAMES || i % 5 == 0 { 1.0 } else { 0.0 };
            Marks::new(theme, "vision").opacity(seen).texture(1, texture).draw(paint, rect, |u| {
                u.vec4([l / width, t / height, w / width, h / height]).float(frame.kind as f32).float(lit).float(ROOM).float(16.0);
            });
            // Its number sits in the edge.
            if let Some(thing) = frame.thing
                && rect[2] > 120.0
            {
                let tone = if lit > 0.5 { theme.accent } else { theme.text };
                let label = format!("{:02}", thing + 1);
                let font = Font::mono(14.0);
                let size = paint.measure(&label, font);
                let tag = [rect[0] + ROOM + 18.0, rect[1] + ROOM + 1.0 - 10.0, size[0] + 14.0, 20.0];
                paint.outline(tag, alpha(theme.surface, seen), alpha(tone, seen), 1.0, 7.0);
                paint.label(&label, font, tag[0] + 7.0, tag[1] + (20.0 - size[1]) / 2.0, alpha(tone, seen));
            }
        }
    }
}
