use chili_gfx::{Pass, shaders};

use crate::{
    shell::Shell,
    views::bar::Bar,
    ui::{
        input::{Input, offset},
        tube::Tube,
        motion::Spring,
        paint::{Paint, Uniforms},
        theme::{BAR_WIDTH, STATUS_HEIGHT},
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
        };
        frame.retarget(shell);
        frame.left.jump(frame.left.target);
        frame.top.jump(frame.top.target);
        frame.bottom.jump(frame.bottom.target);
        frame
    }

    pub fn bar_open(&self, shell: &Shell) -> bool {
        !shell.tablet() && shell.state.bar_visible
    }

    fn retarget(&mut self, shell: &Shell) {
        let open = self.bar_open(shell);
        // It swings when it comes. On its way out it would look in again.
        self.left.stiffness = if open { 210.0 } else { 260.0 };
        self.left.damping = if open { 19.0 } else { 33.0 };
        self.left.set(if open { BAR_WIDTH } else { BAR_AWAY });
        self.top.set(if shell.tablet() {
            STATUS_HEIGHT
        } else {
            shell.thickness()
        });
        self.bottom.set(shell.thickness());
    }

    /// Moves the springs; returns whether anything still moves.
    pub fn update(&mut self, shell: &Shell, screen: &str, dt: f32) -> bool {
        self.retarget(shell);
        let a = self.left.step(dt);
        let b = self.top.step(dt);
        let c = self.bottom.step(dt);
        let d = self.bar.step(shell, screen, dt);
        let e = self.bar_tube.step(dt, &shell.theme);
        a || b || c || d || e
    }

    /// Something in it moves by itself and wants the clock of `Look`.
    pub fn watching(&self) -> bool {
        self.left.value > BAR_AWAY + 1.0 && self.bar_tube.alive() && self.hovered
    }

    fn bar_x(&self) -> f32 {
        self.left.value - BAR_WIDTH
    }

    pub fn input(&mut self, shell: &Shell, input: Input) -> bool {
        if let Input::Move(p) = input {
            self.hovered = p[0] < self.left_inset(shell).max(shell.thickness().max(2.0));
        }
        if matches!(input, Input::Leave) {
            self.hovered = false;
        }
        self.bar.input(shell, offset(input, self.bar_x(), 0.0))
    }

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
        let left = self.left_inset(shell);
        let top = self.top_inset();
        let bottom = self.bottom_inset();
        let thickness = shell.thickness();
        let radius = shell.rounding();
        let inner = [left, top, width - thickness, height - bottom];
        let left_w = (left + radius).ceil();
        let right_w = thickness + radius;
        // The strips at the sides hold the corners.
        let strips = [
            [0.0, 0.0, left_w, height],
            [width - right_w, 0.0, right_w, height],
            [left_w, 0.0, width - left_w - right_w, (top + 2.0).ceil()],
            [
                left_w,
                height - (bottom + 2.0).ceil(),
                width - left_w - right_w,
                (bottom + 2.0).ceil(),
            ],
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
        if self.left.value > BAR_AWAY + 1.0 {
            let bar = &mut self.bar;
            let x = self.left.value - BAR_WIDTH;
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
        let edge = hot.max(self.left_inset(shell));
        vec![
            [0, 0, edge.ceil() as i32, height as i32],
            [((width - hot) as i32), 0, hot.ceil() as i32, height as i32],
        ]
    }
}
