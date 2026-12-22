//! What stands between two windows of a tablet: a finger takes it and pulls, and one of them grows
//! while the other gives way.

use std::time::{Duration, Instant};

use crate::{
    shell::Shell,
    system::hyprland::{self, Client, Do},
    ui::{
        input::{Input, LEFT, inside},
        motion::Spring,
        paint::Paint,
        theme::alpha,
    },
};

/// Windows that are further apart are not neighbours.
const APART: i32 = 24;
/// The handle: how long it is, and how thick.
const LONG: f32 = 64.0;
const THICK: f32 = 6.0;
/// Where a finger takes it, along the gap and across.
const REACH: [f32; 2] = [128.0, 32.0];
/// No window becomes smaller than this.
const LEAST: f32 = 180.0;
/// Hyprland is told of a new size so often.
const PACE: Duration = Duration::from_millis(16);
/// It is asked how the windows stand a little later, and up to then the handle stays where it was
/// let go.
const ECHO: Duration = Duration::from_millis(700);

/// The windows as they matter here.
#[derive(Debug, Clone, PartialEq)]
struct Tile {
    address: String,
    /// From the edges of the screen.
    at: [i32; 2],
    size: [i32; 2],
}

/// A gap that can be moved.
#[derive(Debug, Clone, PartialEq)]
struct Seam {
    /// 0 moves to the sides, 1 up and down.
    axis: usize,
    /// The middle of the gap.
    at: f32,
    /// Where it begins and ends, along itself.
    span: [i32; 2],
    /// How far it may go.
    room: [f32; 2],
    /// The window whose new size moves exactly this gap.
    window: String,
}

impl Seam {
    /// A rectangle in its middle, so long and so thick.
    fn rect(&self, at: f32, long: f32, thick: f32) -> [f32; 4] {
        let middle = (self.span[0] + self.span[1]) as f32 / 2.0;
        let long = long.min((self.span[1] - self.span[0]) as f32);
        if self.axis == 0 {
            [at - thick / 2.0, middle - long / 2.0, thick, long]
        } else {
            [middle - long / 2.0, at - thick / 2.0, long, thick]
        }
    }

    fn same(&self, other: &Self) -> bool {
        self.axis == other.axis && self.window == other.window
    }
}

/// The gaps between the windows of a workspace.
fn seams(tiles: &[Tile]) -> Vec<Seam> {
    let mut found = Vec::new();
    for axis in [0, 1] {
        let near = |t: &Tile| t.at[axis];
        let far = |t: &Tile| t.at[axis] + t.size[axis];
        let along = |t: &Tile| [t.at[1 - axis], t.at[1 - axis] + t.size[1 - axis]];
        // The windows before a gap and after it. Those that share a window are one gap.
        let mut groups: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
        for (i, a) in tiles.iter().enumerate() {
            for (j, b) in tiles.iter().enumerate() {
                let (one, other) = (along(a), along(b));
                let beside = one[1].min(other[1]) - one[0].max(other[0]) > APART;
                if i == j || !beside || !(0..=APART).contains(&(near(b) - far(a))) {
                    continue;
                }
                let mut group = (vec![i], vec![j]);
                groups.retain(|(before, after)| {
                    let shared = before.contains(&i) || after.contains(&j);
                    if shared {
                        group.0.extend(before);
                        group.1.extend(after);
                    }
                    !shared
                });
                group.0.sort_unstable();
                group.0.dedup();
                group.1.sort_unstable();
                group.1.dedup();
                groups.push(group);
            }
        }
        for (before, after) in groups {
            // Hyprland moves the nearest gap around a window. That is surely this one only for a
            // window with nothing on its other side.
            let ends = |t: &Tile, first: bool| {
                !tiles.iter().any(|o| {
                    let (one, other) = (along(t), along(o));
                    let beside = one[1].min(other[1]) > one[0].max(other[0]);
                    beside && if first { far(o) <= near(t) } else { near(o) >= far(t) }
                })
            };
            let window = before
                .iter()
                .find(|i| ends(&tiles[**i], true))
                .or_else(|| after.iter().find(|j| ends(&tiles[**j], false)));
            let Some(window) = window else { continue };
            let all = before.iter().chain(&after).map(|i| along(&tiles[*i]));
            let (Some(low), Some(high)) = (before.iter().map(|i| far(&tiles[*i])).max(), after.iter().map(|j| near(&tiles[*j])).min()) else {
                continue;
            };
            let first = before.iter().map(|i| near(&tiles[*i])).max().unwrap_or(0) as f32 + LEAST;
            let last = after.iter().map(|j| far(&tiles[*j])).min().unwrap_or(0) as f32 - LEAST;
            found.push(Seam {
                axis,
                at: (low + high) as f32 / 2.0,
                span: all.fold([i32::MAX, i32::MIN], |s, a| [s[0].min(a[0]), s[1].max(a[1])]),
                room: [first, last],
                window: tiles[*window].address.clone(),
            });
        }
    }
    found.retain(|s| s.room[0] < s.room[1]);
    found
}

struct Pull {
    seam: Seam,
    /// Where the finger is from the middle of the gap.
    grip: f32,
    /// Where the gap has to be, and where Hyprland was told to put it.
    at: f32,
    told: f32,
    when: Instant,
    /// The windows that follow the finger at once, without a slide of their own.
    windows: Vec<String>,
    /// The finger is gone since then.
    done: Option<Instant>,
}

pub struct Splits {
    seams: Vec<Seam>,
    tiles: Vec<Tile>,
    pull: Option<Pull>,
    pointer: Option<[f32; 2]>,
    /// The handles are there, and one of them is in the hand.
    shown: Spring,
    held: Spring,
}

impl Splits {
    pub fn new() -> Self {
        Self {
            seams: Vec::new(),
            tiles: Vec::new(),
            pull: None,
            pointer: None,
            shown: Spring::new(0.0, 300.0, 34.0).precision(0.004),
            held: Spring::new(0.0, 500.0, 40.0).precision(0.004),
        }
    }

    fn holding(&self) -> bool {
        self.pull.as_ref().is_some_and(|p| p.done.is_none())
    }

    /// The windows of the workspace that is on the screen, if there is something to move there.
    fn tiles(shell: &Shell, screen: &str) -> Vec<Tile> {
        let panels = shell.panels.borrow();
        if !shell.tablet() || !panels.open.is_empty() || !panels.parts.is_empty() {
            return Vec::new();
        }
        let Some(monitor) = shell.hypr.monitor(screen).filter(|m| m.special.is_none()) else { return Vec::new() };
        let windows: Vec<&Client> = shell.hypr.clients.iter().filter(|c| c.workspace == monitor.workspace).collect();
        if windows.iter().any(|c| c.fullscreen) {
            return Vec::new();
        }
        windows
            .into_iter()
            .filter(|c| !c.floating)
            .map(|c| Tile { address: c.address.clone(), at: [c.at[0] - monitor.x, c.at[1] - monitor.y], size: c.size })
            .collect()
    }

    /// The floating windows lie over the gaps, and what is under them cannot be taken.
    fn covered(shell: &Shell, screen: &str, seam: &Seam) -> bool {
        let Some(monitor) = shell.hypr.monitor(screen) else { return true };
        let [x, y, w, h] = seam.rect(seam.at, LONG, THICK);
        let middle = [x + w / 2.0, y + h / 2.0];
        shell.hypr.clients.iter().filter(|c| c.floating && c.workspace == monitor.workspace).any(|c| {
            let rect = [c.at[0] - monitor.x, c.at[1] - monitor.y, c.size[0], c.size[1]];
            inside(rect.map(|v| v as f32), middle)
        })
    }

    /// Lets the windows slide as before.
    fn finish(pull: &Pull) {
        for window in &pull.windows {
            hyprland::run(Do::Glide(window.clone(), true));
        }
        hyprland::look_again();
    }

    /// Tells Hyprland how far the gap has to go from where it is.
    fn send(pull: &mut Pull) {
        let far = (pull.at - pull.told).round();
        if far == 0.0 {
            return;
        }
        let mut by = [0; 2];
        by[pull.seam.axis] = far as i32;
        hyprland::run(Do::Resize { window: format!("address:{}", pull.seam.window), by });
        pull.told += far;
        pull.when = Instant::now();
    }

    /// Returns whether the pointer belongs to a handle.
    pub fn input(&mut self, shell: &Shell, input: Input) -> bool {
        match input {
            Input::Move(p) => {
                self.pointer = Some(p);
                let Some(pull) = self.pull.as_mut().filter(|p| p.done.is_none()) else { return false };
                pull.at = (p[pull.seam.axis] - pull.grip).clamp(pull.seam.room[0], pull.seam.room[1]);
                true
            }
            Input::Press(LEFT) if shell.tablet() && self.pull.is_none() => {
                let Some(p) = self.pointer else { return false };
                let Some(seam) = self.seams.iter().find(|s| inside(s.rect(s.at, REACH[0], REACH[1]), p)) else { return false };
                let windows: Vec<String> = self.tiles.iter().map(|t| format!("address:{}", t.address)).collect();
                for window in &windows {
                    hyprland::run(Do::Glide(window.clone(), false));
                }
                self.pull = Some(Pull {
                    seam: seam.clone(),
                    grip: p[seam.axis] - seam.at,
                    at: seam.at,
                    told: seam.at,
                    when: Instant::now(),
                    windows,
                    done: None,
                });
                true
            }
            Input::Release(LEFT) => {
                let Some(pull) = self.pull.as_mut().filter(|p| p.done.is_none()) else { return false };
                Self::send(pull);
                Self::finish(pull);
                pull.done = Some(Instant::now());
                true
            }
            Input::Leave => {
                if !self.holding() {
                    self.pointer = None;
                }
                false
            }
            _ => self.holding(),
        }
    }

    pub fn update(&mut self, shell: &Shell, screen: &str, dt: f32) -> bool {
        let tiles = Self::tiles(shell, screen);
        // What was let go stands where the finger left it until the windows are known anew.
        if self.pull.as_ref().and_then(|p| p.done).is_some_and(|at| tiles != self.tiles || at.elapsed() > ECHO) {
            self.pull = None;
        }
        // The windows went away under the finger.
        if self.holding() && tiles.len() != self.tiles.len() {
            if let Some(pull) = self.pull.take() {
                Self::finish(&pull);
            }
        }
        if !self.holding() && tiles != self.tiles {
            self.tiles = tiles;
            let seams = seams(&self.tiles);
            if self.seams.is_empty() {
                self.shown.jump(0.0);
            }
            // They fade where they were when there are none any more.
            self.shown.set(if seams.is_empty() { 0.0 } else { 1.0 });
            self.seams = seams;
        }
        if let Some(pull) = self.pull.as_mut().filter(|p| p.done.is_none() && p.when.elapsed() >= PACE) {
            Self::send(pull);
        }
        self.held.set(if self.holding() { 1.0 } else { 0.0 });
        let late = self.pull.as_ref().is_some_and(|p| p.done.is_none() && (p.at - p.told).abs() >= 0.5);
        self.shown.step(dt) | self.held.step(dt) | late
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.pull.as_ref().and_then(|p| p.done).map(|at| at + ECHO)
    }

    pub fn draw(&self, shell: &Shell, screen: &str, paint: &mut Paint) {
        let theme = &shell.theme;
        let shown = self.shown.value.clamp(0.0, 1.0);
        for seam in &self.seams {
            let pull = self.pull.as_ref().filter(|p| p.seam.same(seam));
            if pull.is_none() && Self::covered(shell, screen, seam) {
                continue;
            }
            let held = if pull.is_some() { self.held.value.clamp(0.0, 1.0) } else { 0.0 };
            let at = pull.map_or(seam.at, |p| p.at);
            let [x, y, w, h] = seam.rect(at, LONG + 32.0 * held, THICK + 2.0 * held);
            // It is seen over a light window as well as over a dark one.
            let ground = [x - 3.0, y - 3.0, w + 6.0, h + 6.0];
            paint.rect(ground, alpha(theme.surface, 0.9 * shown), ground[2].min(ground[3]) / 2.0);
            let tone = if held > 0.5 { theme.accent } else { theme.text };
            paint.rect([x, y, w, h], alpha(tone, (0.7 + 0.3 * held) * shown), w.min(h) / 2.0);
        }
    }

    /// Where it takes the pointer.
    pub fn input_region(&self, shell: &Shell, screen: &str, [w, h]: [f32; 2]) -> Vec<[i32; 4]> {
        if self.holding() {
            return vec![[0, 0, w as i32, h as i32]];
        }
        self.seams
            .iter()
            .filter(|s| !Self::covered(shell, screen, s))
            .map(|s| s.rect(s.at, REACH[0], REACH[1]).map(|v| v.round() as i32))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(name: &str, x: i32, y: i32, w: i32, h: i32) -> Tile {
        Tile { address: name.into(), at: [x, y], size: [w, h] }
    }

    #[test]
    fn one_window_has_no_gaps() {
        assert!(seams(&[tile("a", 0, 0, 1876, 1080)]).is_empty());
    }

    #[test]
    fn a_gap_is_as_long_as_all_the_windows_at_it() {
        let found = seams(&[tile("a", 0, 0, 936, 1080), tile("b", 940, 0, 936, 538), tile("c", 940, 542, 936, 538)]);
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].axis, found[0].at, found[0].span, found[0].window.as_str()), (0, 938.0, [0, 1080], "a"));
        assert_eq!((found[1].axis, found[1].at, found[1].span, found[1].window.as_str()), (1, 540.0, [940, 1876], "b"));
    }

    #[test]
    fn the_window_at_the_edge_moves_the_gap() {
        let found = seams(&[tile("a", 0, 0, 600, 1080), tile("b", 604, 0, 600, 1080), tile("c", 1208, 0, 668, 1080)]);
        let windows: Vec<&str> = found.iter().map(|s| s.window.as_str()).collect();
        assert_eq!(windows, ["a", "c"]);
    }

    #[test]
    fn a_gap_that_no_window_moves_for_sure_has_no_handle() {
        let row: Vec<Tile> = (0..4).map(|i| tile(&i.to_string(), i * 469, 0, 465, 1080)).collect();
        let found = seams(&row);
        assert_eq!(found.iter().map(|s| s.window.as_str()).collect::<Vec<_>>(), ["0", "3"]);
    }

    #[test]
    fn small_windows_do_not_move() {
        assert!(seams(&[tile("a", 0, 0, 170, 1080), tile("b", 174, 0, 170, 1080)]).is_empty());
    }
}
