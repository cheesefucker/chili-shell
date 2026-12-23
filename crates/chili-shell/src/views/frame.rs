use chili_gfx::{Pass, shaders};

use super::tablet::Rail;
use crate::{
    shell::Shell,
    views::bar::Bar,
    ui::{
        input::{Input, offset},
        tube::Tube,
        motion::Spring,
        paint::{Paint, Uniforms},
        theme::{BAR_REACH, BAR_WIDTH},
    },
};

/// Where the hidden bar's edge is: its shadow is out of the screen too.
const BAR_AWAY: f32 = -46.0;

/// The border around the screen and what lives on it.
pub struct Frame {
    left: Spring,
    top: Spring,
    bottom: Spring,
    pub bar: Bar,
    bar_tube: Tube,
    /// The pointer is over the edge or the bar.
    hovered: bool,
    /// Where the pointer is, on the screen.
    at: Option<[f32; 2]>,
    /// The hidden bar came out under the pointer.
    revealed: bool,
    /// It was thrown away: the pointer has to leave it before it comes out again.
    thrown: bool,
    /// It was told to hide, and the state does not say so yet.
    unpinned: bool,
    /// When the revealed bar goes away again.
    hide_at: Option<std::time::Instant>,
    /// The bar goes with the hand: to the right it is pinned, and to the left it hides.
    taken: bool,
    from: f32,
    pulled: f32,
    press: Option<[f32; 2]>,
    far: f32,
    speed: f32,
    last_move: Option<(std::time::Instant, f32)>,
    screen: String,
    /// The size of the screen, from the last drawing.
    size: [f32; 2],
    /// The hot edge under the pointer, and when it opens its panel.
    hot: Option<(&'static str, std::time::Instant)>,
    on_hot: Option<&'static str>,
}

/// Widths of the hot edges at the top and at the bottom.
const DASHBOARD_EDGE: f32 = 940.0;
const LAUNCHER_EDGE: f32 = 800.0;

/// The border around `inner`, which is left, top, right and bottom, on a screen of this size.
pub fn border(shell: &Shell, paint: &mut Paint, inner: [f32; 4], [width, height]: [f32; 2]) {
    let radius = shell.rounding();
    let left_w = (inner[0] + radius).ceil();
    let right_w = width - inner[2] + radius;
    let upper = (inner[1] + 2.0).ceil();
    let lower = (height - inner[3] + 2.0).ceil();
    // The strips at the sides hold the corners.
    let strips = [
        [0.0, 0.0, left_w, height],
        [width - right_w, 0.0, right_w, height],
        [left_w, 0.0, width - left_w - right_w, upper],
        [left_w, height - lower, width - left_w - right_w, lower],
    ];
    for strip in strips {
        let mut u = Uniforms::new(1.0);
        u.float(radius)
            .vec4(shell.theme.surface)
            .vec4(inner)
            .vec2([strip[2], strip[3]])
            .vec2([strip[0], strip[1]]);
        paint.effect("frame", shaders::FRAME_FRAG, strip, &mut u, [None; 4]);
    }
}

impl Frame {
    pub fn new(shell: &Shell, screen: &str) -> Self {
        let mut frame = Self {
            left: Spring::new(0.0, 210.0, 19.0).precision(0.05),
            top: Spring::new(0.0, 190.0, 22.0).precision(0.05),
            bottom: Spring::new(0.0, 190.0, 26.0).precision(0.05),
            bar: Bar::new(screen),
            bar_tube: Tube::new(),
            hovered: false,
            at: None,
            revealed: false,
            thrown: false,
            unpinned: false,
            hide_at: None,
            taken: false,
            from: 0.0,
            pulled: 0.0,
            press: None,
            far: 0.0,
            speed: 0.0,
            last_move: None,
            screen: screen.to_owned(),
            size: [0.0; 2],
            hot: None,
            on_hot: None,
        };
        frame.retarget(shell);
        frame.left.jump(frame.left.target);
        frame.top.jump(frame.top.target);
        frame.bottom.jump(frame.bottom.target);
        frame
    }

    pub fn bar_open(&self, shell: &Shell) -> bool {
        !shell.tablet() && (shell.state.bar_visible && !self.unpinned || self.revealed)
    }

    /// When something has to happen without any event.
    pub fn deadline(&self) -> Option<std::time::Instant> {
        [self.hide_at, self.bar.deadline(), self.hot.map(|h| h.1)].into_iter().flatten().min()
    }

    /// Time passed: the revealed bar hides if nobody is on it.
    pub fn wake(&mut self, now: std::time::Instant) -> bool {
        if self.hot.is_some_and(|(_, at)| at <= now) {
            return true;
        }
        if self.bar.deadline().is_some_and(|at| at <= now) {
            return true;
        }
        if self.hide_at.is_some_and(|at| at <= now) {
            self.hide_at = None;
            if !self.hovered && !self.taken {
                self.revealed = false;
                return true;
            }
        }
        false
    }

    fn retarget(&mut self, shell: &Shell) {
        self.unpinned &= shell.state.bar_visible;
        self.settle(shell);
        // What hangs on the bar holds it: the menu of the tray and the popups beside it.
        let held = shell.tray_menu.borrow().open || shell.panels.borrow().beside_open();
        if !self.revealed || self.hovered || self.taken || held {
            self.hide_at = None;
        } else if self.hide_at.is_none() {
            self.hide_at = Some(std::time::Instant::now() + std::time::Duration::from_millis(400));
        }
        let open = self.bar_open(shell);
        // It swings a little when it comes. On its way out it would look in again.
        self.left.stiffness = if open { 210.0 } else { 260.0 };
        self.left.damping = if open { 25.0 } else { 33.0 };
        self.left.hold(self.taken);
        self.left.set(if self.taken {
            self.from + self.pulled
        } else if open {
            shell.bar_edge()
        } else {
            BAR_AWAY
        });
        self.top.set(if shell.tablet() {
            Rail::taken(shell, self.size)[1]
        } else {
            shell.thickness()
        });
        self.bottom.set(shell.floor());
    }

    /// Moves the springs; returns whether anything still moves.
    pub fn update(&mut self, shell: &Shell, screen: &str, size: [f32; 2], dt: f32) -> bool {
        self.size = size;
        self.retarget(shell);
        self.open_hot(shell, std::time::Instant::now());
        let a = self.left.step(dt);
        let b = self.top.step(dt);
        let c = self.bottom.step(dt);
        // The bar moves under a pointer that stands still.
        if a && let Some([x, y]) = self.at {
            self.bar.pointer_moved([(x - self.bar_x()).max(0.0), y]);
            self.hovered |= self.bar_open(shell) && x < self.edge_width(shell);
        }
        let d = self.bar.step(shell, screen, dt);
        let e = self.bar_tube.step(dt, &shell.theme);
        a || b || c || d || e
    }

    /// Something in it moves by itself and wants the clock of `Look`.
    pub fn watching(&self) -> bool {
        self.left.value > BAR_AWAY + 1.0 && self.bar_tube.alive() && self.hovered
    }

    fn bar_x(&self) -> f32 {
        self.left.value - BAR_REACH
    }

    fn edge_width(&self, shell: &Shell) -> f32 {
        // It does not slip away from under the pointer while it is pulled.
        shell
            .thickness()
            .max(2.0)
            .max(self.left_inset(shell))
            .max(if self.taken { BAR_WIDTH } else { 0.0 })
    }

    /// The thrown bar is out of the screen, and the pointer is not at the edge: it may come again.
    fn settle(&mut self, shell: &Shell) {
        let edge = shell.thickness().max(2.0);
        if self.left.value <= edge && self.at.is_none_or(|p| p[0] >= edge) {
            self.thrown = false;
        }
    }

    fn pull(&mut self, far: f32) {
        self.pulled = if far < 0.0 {
            far
        } else {
            18.0 * (1.0 - (-far / 50.0).exp())
        };
    }

    fn pin(&mut self, shell: &Shell, on: bool) {
        if !on {
            self.revealed = false;
        }
        self.thrown = !on;
        self.unpinned = !on && shell.state.bar_visible;
        if on != shell.state.bar_visible {
            shell.ask(chili_ipc::Request::Bar {
                bar: if on {
                    chili_ipc::Visibility::Show
                } else {
                    chili_ipc::Visibility::Hide
                },
            });
        }
    }

    /// The hot edge at this point: the dashboard at the top, the launcher at the bottom.
    fn hot_edge(&self, shell: &Shell, p: [f32; 2]) -> Option<&'static str> {
        if shell.tablet() || self.size[0] <= 0.0 {
            return None;
        }
        let hot = shell.thickness().max(2.0);
        let middle = (p[0] - self.size[0] / 2.0).abs();
        if p[1] < hot && middle < DASHBOARD_EDGE / 2.0 {
            Some("dashboard")
        } else if p[1] > self.size[1] - hot && middle < LAUNCHER_EDGE / 2.0 {
            Some("launcher")
        } else {
            None
        }
    }

    /// The panel of a hot edge opens if the pointer stays there long enough.
    pub fn open_hot(&mut self, shell: &Shell, now: std::time::Instant) -> bool {
        match self.hot {
            Some((panel, at)) if at <= now && self.on_hot == Some(panel) => {
                self.hot = None;
                shell.panels.borrow_mut().hover(panel, &self.screen);
                true
            }
            _ => false,
        }
    }

    /// Two fingers over the bar; returns whether they are its own.
    pub fn fingers(&mut self, shell: &Shell, input: Input) -> bool {
        self.hovered && self.bar_open(shell) && self.bar.input(shell, input)
    }

    pub fn input(&mut self, shell: &Shell, input: Input) -> bool {
        let was = self.hovered;
        match input {
            Input::Move(p) => self.at = Some(p),
            Input::Leave => self.at = None,
            _ => {}
        }
        let edge = match input {
            Input::Move(p) => self.hot_edge(shell, p),
            Input::Leave => None,
            _ => self.on_hot,
        };
        if edge != self.on_hot {
            self.on_hot = edge;
            self.hot = edge.map(|panel| {
                let wait = if panel == "dashboard" { 0 } else { 120 };
                (panel, std::time::Instant::now() + std::time::Duration::from_millis(wait))
            });
            if self.open_hot(shell, std::time::Instant::now()) {
                return true;
            }
        }
        match input {
            Input::Move(p) => {
                self.hovered = self.taken || p[0] < self.edge_width(shell);
                if let Some(from) = self.press {
                    let far = p[0] - from[0];
                    if !self.taken && far.abs() > 6.0 && !shell.tablet() {
                        self.taken = true;
                        self.from = self.left.value;
                    }
                    if self.taken {
                        let now = std::time::Instant::now();
                        if let Some((then, before)) = self.last_move {
                            let dt = now.duration_since(then).as_secs_f32().max(0.001);
                            self.speed += ((far - before) / dt - self.speed) * 0.5;
                        }
                        self.last_move = Some((now, far));
                        self.far = far;
                        self.pull(far);
                    }
                }
            }
            Input::Leave => self.hovered = self.taken,
            Input::Press(_) => {
                if self.hovered {
                    self.press = self.at;
                }
            }
            Input::Release(_) => {
                self.press = None;
                if self.taken {
                    let thrown = self.far + self.speed * 0.1;
                    if thrown > 40.0 {
                        self.pin(shell, true);
                    } else if thrown < -24.0 {
                        self.pin(shell, false);
                    }
                    self.taken = false;
                    self.speed = 0.0;
                    self.last_move = None;
                    self.hovered = self.at.is_some_and(|p| p[0] < self.edge_width(shell));
                    // The hand let go of the bar and not of a button.
                    self.bar.let_go();
                    return true;
                }
            }
            Input::Scroll { .. } | Input::Fingers(_) => {}
        }
        self.settle(shell);
        if self.hovered && !self.thrown && !shell.tablet() {
            self.revealed = true;
            self.hide_at = None;
        }
        if self.taken {
            return true;
        }
        // The very edge of the screen belongs to the buttons too.
        let input = match offset(input, self.bar_x(), 0.0) {
            Input::Move([x, y]) => Input::Move([x.max(0.0), y]),
            other => other,
        };
        self.bar.input(shell, input) || was != self.hovered
    }

    /// How far the bar reaches into the screen. The border stays thin under it.
    pub fn left_inset(&self, shell: &Shell) -> f32 {
        shell.thickness().max(self.left.value)
    }

    pub fn top_inset(&self) -> f32 {
        self.top.value.max(0.0)
    }

    pub fn bottom_inset(&self) -> f32 {
        self.bottom.value.max(0.0)
    }

    pub fn draw(
        &mut self,
        shell: &Shell,
        paint: &mut Paint,
        passes: &mut Vec<Pass>,
        width: f32,
        height: f32,
        screen: &str,
    ) {
        self.size = [width, height];
        let top = self.top_inset();
        let bottom = self.bottom_inset();
        let thickness = shell.thickness();
        let [aside, _, beyond] = Rail::taken(shell, self.size);
        let left = thickness + aside;
        let right = thickness + beyond;
        border(shell, paint, [left, top, width - right, height - bottom], [width, height]);
        if self.left.value > BAR_AWAY + 1.0 {
            let bar = &mut self.bar;
            let x = self.left.value - BAR_REACH;
            self.bar_tube.draw(
                paint,
                passes,
                &shell.theme,
                &shell.look,
                [x, 0.0, BAR_WIDTH, height],
                |paint, _| bar.draw(shell, paint, height, screen),
            );
        }
    }

    /// The parts of the screen where the frame takes the pointer.
    pub fn input_region(&self, shell: &Shell, width: f32, height: f32) -> Vec<[i32; 4]> {
        let hot = shell.thickness().max(2.0);
        let edge = self.edge_width(shell);
        if self.taken || self.press.is_some() {
            return vec![[0, 0, width as i32, height as i32]];
        }
        let mut region = vec![
            [0, 0, edge.ceil() as i32, height as i32],
            [((width - hot) as i32), 0, hot.ceil() as i32, height as i32],
        ];
        if !shell.tablet() {
            let strip = |w: f32, y: f32| [((width - w) / 2.0) as i32, y as i32, w as i32, hot.ceil() as i32];
            region.push(strip(DASHBOARD_EDGE, 0.0));
            region.push(strip(LAUNCHER_EDGE, height - hot.ceil()));
        }
        region
    }
}
