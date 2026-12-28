//! A block that floats over the windows on an old screen of its own: it comes out from an edge,
//! or jumps out of a point, warms up, and goes back the same way.

use chili_gfx::{Pass, renderer::Renderer};

use crate::{
    shell::Shell,
    ui::{
        input::Pointer,
        marks::Plate,
        motion::{Curve, LINEAR, Spring, Tween, frame},
        paint::Paint,
        theme::BAR_WIDTH,
        tube::Tube,
    },
};

/// `Easing.OutQuad`.
const OUT_QUAD: Curve = Curve([0.5, 1.0, 0.89, 1.0]);
/// How long the way to its place is at most when it appears, and how small it is then.
const RUN: f32 = 96.0;
const SMALL: f32 = 0.88;
/// How many degrees it turns to the pointer, and when it is in the hand; and how far the pointer
/// is then.
const TURN: f32 = 8.0;
const CARRIED: f32 = 14.0;
const FAR: f32 = 700.0;
/// From this size on it turns less, so that its edges go no farther than those of a small one.
const LARGE: f32 = 480.0;

/// How much of the turn a block takes along its width and along its height. The way of an edge
/// grows with the size twice: by the arm, and by how much nearer to the eye it comes.
fn share(size: [f32; 2]) -> [f32; 2] {
    let longest = size[0].max(size[1]).max(1.0);
    size.map(|side| (LARGE * LARGE / (side.max(1.0) * longest)).min(1.0))
}

/// Seconds it takes to appear and to go.
const COME: f32 = 0.24;
const GO: f32 = 0.16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

pub struct Block {
    pub size: [f32; 2],
    pub home: [f32; 2],
    /// The screen it is on.
    pub area: [f32; 2],
    pub edge: Edge,
    /// It jumps out of this point instead of an edge.
    pub source: Option<[f32; 2]>,
    /// Seconds it waits before it comes.
    pub delay: f32,
    /// Plain, with no plate under what it holds.
    pub bare: bool,
    /// Without the lattice and the waves behind what is read.
    pub calm: bool,
    pub tube: Tube,
    pub started: bool,
    pub pointer: Pointer,
    pub hovered: bool,
    last: [f32; 2],
    across: Spring,
    down: Spring,
    swell: Spring,
    warm: Tween,
    leaving: bool,
    pushed: bool,
    /// Counts down to the moment it comes.
    waiting: Option<f32>,
    /// It goes with the hand, to this place.
    pub carried: Option<[f32; 2]>,
    /// The hand pulls it out of its edge, this far; 1 is at its place.
    pub pulled: Option<f32>,
    /// It was in that hand a frame ago.
    reached: bool,
    /// How much it shrinks while its neighbour is taken away.
    pub gather: f32,
    gathering: Spring,
    /// It stands on a page that is turned: how far aside it is now, in pixels.
    pub aside: f32,
    /// The same in pages, if it is on one.
    pub away: Option<f32>,
    was_away: Option<f32>,
    /// It leaves over its edge as it came, and does not go dark where it stands.
    pub retreats: bool,
    /// How much of the turn to the pointer it takes: less for a page to read.
    pub turns: f32,
    retreating: bool,
    /// The fingers tug it out of its place, and it springs back.
    pub sag: f32,
    /// Two fingers push it to the side.
    pub pushed_by: Option<f32>,
    side: Spring,
    /// What it turns to, on the screen.
    pub gaze: Option<[f32; 2]>,
    turn: [Spring; 2],
}

/// Further from its page than this, a block comes and goes with the page and not by itself.
const TURNED: f32 = 0.02;

impl Block {
    pub fn new(size: [f32; 2], edge: Edge) -> Self {
        // It is dark until it appears, and so it begins from where it comes.
        let mut tube = Tube::new();
        tube.warm = 0.0;
        Self {
            size,
            home: [0.0; 2],
            area: [0.0; 2],
            edge,
            source: None,
            delay: 0.0,
            bare: false,
            calm: false,
            tube,
            started: false,
            pointer: Pointer::default(),
            hovered: false,
            last: [0.0; 2],
            across: Spring::new(0.0, 420.0, 40.0).precision(0.05),
            down: Spring::new(0.0, 420.0, 40.0).precision(0.05),
            swell: Spring::new(1.0, 420.0, 34.0).precision(0.002),
            warm: Tween::new(0.0, 0.18, LINEAR),
            leaving: false,
            pushed: false,
            waiting: None,
            carried: None,
            pulled: None,
            reached: false,
            gather: 0.0,
            gathering: Spring::new(0.0, 420.0, 40.0).precision(0.002),
            aside: 0.0,
            away: None,
            was_away: None,
            retreats: false,
            turns: 1.0,
            retreating: false,
            sag: 0.0,
            pushed_by: None,
            side: Spring::new(0.0, 420.0, 40.0).precision(0.05),
            gaze: None,
            turn: std::array::from_fn(|_| Spring::new(0.0, 120.0, 16.0).precision(0.01)),
        }
    }

    /// Pushed away from what has landed at `at`, and back.
    pub fn bump(&mut self, at: [f32; 2], power: f32) {
        let r = self.rect();
        let (x, y) = (r[0] + r[2] / 2.0 - at[0], r[1] + r[3] / 2.0 - at[1]);
        let far = x.hypot(y).max(1.0);
        let push = 1700.0 * power * (-far / 520.0).exp();
        if push < 60.0 {
            return;
        }
        self.pushed = true;
        self.across.kick(x / far * push);
        self.down.kick(y / far * push);
    }

    fn jumps(&self) -> bool {
        self.source.is_some()
    }

    /// Where it comes from and where it goes.
    fn off(&self) -> [f32; 2] {
        let [w, h] = self.size;
        if let Some([x, y]) = self.source {
            return [x - w / 2.0, y - h / 2.0];
        }
        match self.edge {
            Edge::Left => [BAR_WIDTH - w, self.last[1]],
            Edge::Right => [self.area[0], self.last[1]],
            Edge::Top => [self.last[0], -h],
            Edge::Bottom => [self.last[0], self.area[1]],
        }
    }

    pub fn rect(&self) -> [f32; 4] {
        [
            self.across.value + self.aside + self.side.value,
            self.down.value + self.sag,
            self.size[0],
            self.size[1],
        ]
    }

    /// The same with its sides where they are seen when it is turned, for what is tied to them.
    pub fn seen_rect(&self) -> [f32; 4] {
        let [x, y, w, h] = self.rect();
        let at = |px: f32, py: f32| {
            let p = self.tube.seen([px, py]);
            [x + w / 2.0 + p[0], y + h / 2.0 + p[1]]
        };
        let (left, right) = (at(-w / 2.0, 0.0)[0], at(w / 2.0, 0.0)[0]);
        let (top, bottom) = (at(0.0, -h / 2.0)[1], at(0.0, h / 2.0)[1]);
        [left, top, right - left, bottom - top]
    }

    /// It turns to the pointer, as if it looked at it, and more so in the hand.
    fn look(&mut self, depth: f32, held: bool, dt: f32) -> bool {
        let [x, y, w, h] = self.rect();
        let gaze = self.gaze.filter(|_| self.jumps() && self.pulled.is_none() && depth > 0.0);
        let most = share([w, h]).map(|share| if held { CARRIED } else { TURN * self.turns } * depth * share);
        let half = [w / 2.0, h / 2.0];
        let away = gaze.map_or([0.0; 2], |p| [p[0] - x - half[0], p[1] - y - half[1]]);
        let mut busy = false;
        for (i, turn) in self.turn.iter_mut().enumerate() {
            turn.set(most[i] * (away[i] / FAR).clamp(-1.0, 1.0));
            busy |= turn.step(dt);
            self.tube.tilt[i] = turn.value.to_radians();
        }
        // Under the pointer it stands still, or a button would slip away from it.
        if gaze.is_some() {
            let near: [f32; 2] = std::array::from_fn(|i| away[i].clamp(-half[i], half[i]));
            let outside = (away[0] - near[0]).hypot(away[1] - near[1]);
            let t = (1.0 - outside / 240.0).clamp(0.0, 1.0);
            let share = t * t * (3.0 - 2.0 * t);
            self.tube.pivot = near.map(|v| v * share);
        }
        if held && let Some(p) = gaze {
            self.tube.grip = Some((p[1] - y).clamp(0.0, h));
        } else if !self.tube.moving {
            self.tube.grip = None;
        }
        busy
    }

    /// Opens or closes it.
    pub fn set_open(&mut self, shell: &Shell, open: bool) {
        if open != self.started && self.away.is_some_and(|away| away > TURNED) {
            self.turn_in(open);
            return;
        }
        if open && !self.started && self.waiting.is_none() {
            if self.delay > 0.0 {
                self.waiting = Some(self.delay);
            } else {
                self.appear(shell);
            }
        } else if !open {
            self.waiting = None;
            if self.started {
                self.leave();
            }
        }
    }

    /// It is at its place on a page that comes into sight, or leaves it.
    fn turn_in(&mut self, open: bool) {
        self.waiting = None;
        self.leaving = false;
        self.retreating = false;
        self.pushed = false;
        self.started = open;
        self.last = self.home;
        self.across.jump(self.home[0]);
        self.down.jump(self.home[1]);
        self.swell.jump(1.0);
        self.gathering.jump(0.0);
        self.warm.jump(0.0);
        self.was_away = None;
    }

    /// On the way between two pages the picture falls apart into a line, or gathers itself out of
    /// it. The ones below are out a little earlier.
    fn tune(&mut self) {
        if self.away == self.was_away {
            return;
        }
        let turned = self.was_away.is_some() || self.away.is_some_and(|away| away > 0.0);
        self.was_away = self.away;
        let Some(away) = self.away.filter(|_| self.started && turned) else {
            return;
        };
        self.tube.fault = if away > 0.0 { 1.5 } else { 0.7 };
        let part = 1.0 - (away - 0.06) / (0.7 - self.delay * 0.6);
        self.warm.jump(if away == 0.0 { 1.0 } else { (0.3 + 0.7 * part).clamp(0.01, 1.0) });
    }

    fn appear(&mut self, shell: &Shell) {
        if self.tube.warm < 0.1 {
            self.gathering.jump(0.0);
            self.last = self.home;
            let off = self.off();
            let way = [off[0] - self.home[0], off[1] - self.home[1]];
            let far = way[0].hypot(way[1]).max(1.0);
            let share = (0.5 * far).min(RUN) / far;
            self.across.jump(self.home[0] + way[0] * share);
            self.down.jump(self.home[1] + way[1] * share);
            if self.jumps() {
                self.swell.jump(SMALL);
                self.pushed = true;
            }
        }
        self.started = true;
        self.leaving = false;
        self.retreating = false;
        self.tube.fault = 0.7;
        self.light(COME);
        self.tube.waves.tear(0.9, shell.theme.glitches());
    }

    fn leave(&mut self) {
        self.last = [self.across.target, self.down.target];
        self.started = false;
        self.pushed = false;
        if self.retreats {
            self.retreating = true;
            return;
        }
        self.leaving = true;
        self.light(GO);
    }

    /// On its way out the picture falls apart into a line, as under the finger that pulls it.
    fn fade(&mut self) {
        if !self.down.moving() {
            self.retreating = false;
            self.warm.jump(0.0);
            return;
        }
        let off = self.off()[1];
        let way = self.home[1] - off;
        let done = if way == 0.0 { 0.0 } else { (self.down.value - off) / way };
        let part = (done - 0.02) / 0.7;
        self.warm.jump(if part <= 0.0 { 0.01 } else { (0.3 + 0.7 * part).min(1.0) });
    }

    fn light(&mut self, duration: f32) {
        self.warm.duration = duration;
        self.warm.curve = if self.started { OUT_QUAD } else { LINEAR };
        self.warm.jump(self.tube.warm);
        self.warm.set(if self.started { 1.0 } else { 0.0 });
    }

    /// It is open and stands where it goes.
    pub fn settled(&self) -> bool {
        // The long tail of the springs is not waited for.
        let near = |spring: &Spring, most: f32| (spring.value - spring.target).abs() < most;
        self.started
            && self.pulled.is_none()
            && near(&self.across, 8.0)
            && near(&self.down, 8.0)
            && (!self.jumps() || near(&self.swell, 0.05))
            && self.tube.warm > 0.9
    }

    /// It is dark and goes nowhere.
    pub fn gone(&self) -> bool {
        !self.started && self.pulled.is_none() && self.waiting.is_none() && self.tube.warm <= 0.0 && !self.warm.moving()
    }

    pub fn step(&mut self, shell: &Shell, dt: f32) -> bool {
        self.stir(shell, dt) || self.tube.alive() && self.tube.warm > 0.0
    }

    /// The same for what is seen for hours: it asks for a frame only while it goes somewhere, and
    /// the clock of moving things does the rest.
    pub fn stir(&mut self, shell: &Shell, dt: f32) -> bool {
        let mut busy = false;
        if let Some(left) = self.waiting.as_mut() {
            *left -= frame(dt);
            busy = true;
            if *left <= 0.0 {
                self.waiting = None;
                self.appear(shell);
            }
        }
        // The picture gathers itself under the hand, and falls apart on the way back.
        if let Some(pulled) = self.pulled {
            if !self.reached {
                self.reached = true;
                self.last = self.home;
            }
            self.leaving = false;
            self.retreating = false;
            let part = (pulled - 0.02) / 0.7;
            self.warm.jump(if part <= 0.0 { 0.01 } else { (0.3 + 0.7 * part).min(1.0) });
            self.tube.fault = 1.5;
            busy = true;
        } else if self.reached {
            self.reached = false;
            // Let go too early, it returns behind its edge.
            self.leaving = false;
            self.last = self.home;
            self.light(if self.started { 0.06 + 0.2 * (1.0 - self.tube.warm) } else { 0.12 });
        }
        self.tune();
        self.side.hold(self.pushed_by.is_some());
        self.side.set(self.pushed_by.unwrap_or(0.0));
        busy |= self.side.step(dt);
        let goal = if let Some(pulled) = self.pulled {
            let off = self.off();
            [off[0] + (self.home[0] - off[0]) * pulled, off[1] + (self.home[1] - off[1]) * pulled]
        } else if let Some(at) = self.carried.filter(|_| self.started) {
            at
        } else if self.started || self.leaving {
            self.home
        } else {
            self.off()
        };
        let held = self.carried.is_some() && self.started;
        self.across.hold(held || self.pulled.is_some());
        self.down.hold(held || self.pulled.is_some());
        let damping = if self.pushed {
            if self.jumps() { 33.0 } else { 26.0 }
        } else {
            40.0
        };
        self.across.damping = damping;
        self.down.damping = damping;
        self.across.set(goal[0]);
        self.down.set(goal[1]);
        self.swell.set(match (self.started, held) {
            (true, true) => 1.04,
            (true, false) => 1.0,
            _ => SMALL,
        });
        busy |= self.across.step(dt);
        busy |= self.down.step(dt);
        if self.jumps() {
            busy |= self.swell.step(dt);
        }
        if self.retreating {
            self.fade();
        }
        busy |= self.warm.step(dt);
        // Going away, it stays as small as it was.
        if !self.leaving {
            self.gathering.set(self.gather);
            busy |= self.gathering.step(dt);
        }
        if !self.across.moving() && !self.down.moving() {
            self.pushed = false;
        }
        let gather = self.gathering.value.clamp(0.0, 1.0);
        self.tube.warm = self.warm.value * if self.started { 1.0 - gather } else { 1.0 };
        self.tube.zoom = if self.jumps() { self.swell.value } else { 1.0 } * (1.0 - 0.3 * gather);
        let rect = self.rect();
        self.tube.place = [rect[0], rect[1]];
        self.tube.moving = self.across.moving() || self.down.moving() || self.aside != 0.0 || self.side.moving();
        busy |= self.look(shell.theme.depth(), held, dt);
        busy | self.tube.step(dt, &shell.theme)
    }

    /// Draws `content`, in the coordinates of the block, on its plate.
    pub fn draw(
        &mut self,
        shell: &Shell,
        paint: &mut Paint,
        passes: &mut Vec<Pass>,
        content: impl FnOnce(&mut Paint, &mut Vec<Pass>),
    ) {
        let rect = self.rect();
        let size = self.size;
        let bright = self.hovered;
        let (bare, calm) = (self.bare, self.calm);
        self.tube
            .draw(paint, passes, &shell.theme, &shell.look, rect, |paint, passes| {
                if !bare {
                    Plate {
                        bright,
                        quiet: calm,
                        ..Plate::default()
                    }
                    .draw(paint, &shell.theme, shell.look.drift, [0.0, 0.0, size[0], size[1]]);
                }
                content(paint, passes);
            });
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        self.tube.free(renderer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edges_of_a_large_block_go_no_farther() {
        let way = |size: [f32; 2]| (size[0] / 2.0).powi(2) * share(size)[0];
        assert_eq!(share([375.0, 200.0]), [1.0, 1.0]);
        assert!(way([929.0, 130.0]) <= way([LARGE, 130.0]) + 1.0);
        // A long and low one still nods.
        assert_eq!(share([929.0, 130.0])[1], 1.0);
    }

    #[test]
    fn a_new_block_is_dark_and_not_at_its_place() {
        let block = Block::new([100.0, 50.0], Edge::Top);
        assert!(block.tube.warm < 0.1);
        assert!(block.gone());
    }
}
