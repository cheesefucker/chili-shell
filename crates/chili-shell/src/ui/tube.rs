use std::collections::VecDeque;

use chili_gfx::{Output, Pass, Renderer, Scene, TextureId, shaders};

use super::{
    motion::Spring,
    paint::{Paint, Uniforms},
    theme::{Color, DOT, Theme},
};

/// Waves that run over the glass, and the faults of its picture.
#[allow(dead_code)] // for the waves of taps on the wallpaper, still to come
#[derive(Debug, Clone, Default)]
pub struct Waves {
    pub wave: [[f32; 4]; 3],
    pub tone: [[f32; 4]; 3],
    next: usize,
    pub jolt: f32,
    /// Changes while there is a fault.
    pub seed: f32,
}

impl Waves {
    #[allow(dead_code)] // for the waves of taps on the wallpaper, still to come
    pub fn spawn(&mut self, x: f32, y: f32, power: f32, tone: Color) {
        self.tone[self.next] = [tone[0], tone[1], tone[2], 1.0];
        self.wave[self.next] = [x, y, 0.0, power];
        self.next = (self.next + 1) % 3;
    }

    /// Tears the picture for a moment.
    pub fn tear(&mut self, power: f32, glitches: bool) {
        if glitches {
            self.jolt = self.jolt.max(power);
        }
    }

    pub fn step(&mut self, dt: f32) -> bool {
        let dt = dt.min(0.034);
        for wave in &mut self.wave {
            if wave[3] == 0.0 {
                continue;
            }
            wave[2] += dt;
            if wave[2] > 1.3 {
                *wave = [0.0; 4];
            }
        }
        if self.jolt > 0.0 {
            self.jolt = (self.jolt - dt * 3.0).max(0.0);
            self.seed = (self.seed + dt) % 100.0;
        }
        self.moving()
    }

    pub fn moving(&self) -> bool {
        self.wave.iter().any(|w| w[3] != 0.0) || self.jolt > 0.0
    }
}

/// An offscreen picture that keeps its texture while its size stays.
#[derive(Debug, Default)]
pub struct Canvas {
    pub texture: Option<TextureId>,
    size: (u32, u32),
}

impl Canvas {
    pub fn ensure(&mut self, renderer: &mut Renderer, width: u32, height: u32) -> TextureId {
        let size = (width.max(1), height.max(1));
        if let Some(texture) = self.texture
            && self.size == size
        {
            return texture;
        }
        if let Some(old) = self.texture.take() {
            renderer.remove(old);
        }
        let texture = renderer
            .texture(size.0, size.1, chili_gfx::renderer::FORMAT, true)
            .expect("a texture to draw into");
        self.texture = Some(texture);
        self.size = size;
        texture
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        if let Some(texture) = self.texture.take() {
            renderer.remove(texture);
        }
    }
}

/// Shows what is inside of it as a picture on an old screen.
#[allow(dead_code)] // for the waves of taps on the wallpaper, still to come
pub struct Tube {
    /// From 0, when it is dark, to 1.
    pub warm: f32,
    /// Where it is held, and how fast it moves.
    pub grip: Option<f32>,
    pub moving: bool,
    /// Held by the pointer: the picture stays in one piece, only the glow is late.
    pub held: bool,
    rigid: bool,
    pub place: [f32; 2],
    pub strong: f32,
    /// How much it is torn before it is warm.
    pub fault: f32,
    /// How strange the picture is.
    pub psy: f32,
    /// Opens from a line, like an old screen.
    pub old: bool,
    /// How strong the lines and stripes of the screen are.
    pub lines: f32,
    /// The room around the picture for its light.
    pub margin: f32,
    pub rush: f32,
    pub waves: Waves,
    /// The picture grows from its middle, from small to 1.
    pub zoom: f32,
    /// How much of it is seen.
    pub opacity: f32,
    press: Spring,
    pub hand: Option<[f32; 2]>,
    hand_at: [f32; 2],
    past: VecDeque<[f32; 2]>,
    trail: [f32; 16],
    following: bool,
    picture: Canvas,
    small: Canvas,
    pub scene: Scene,
    /// The last fault of the whole picture it saw.
    glitch: u32,
}

impl Default for Tube {
    fn default() -> Self {
        Self::new()
    }
}

impl Tube {
    pub fn new() -> Self {
        Self {
            warm: 1.0,
            grip: None,
            moving: false,
            held: false,
            rigid: false,
            place: [0.0; 2],
            strong: 0.0,
            fault: 0.7,
            psy: 0.4,
            old: true,
            lines: 1.0,
            margin: 46.0,
            rush: 0.0,
            waves: Waves::default(),
            zoom: 1.0,
            opacity: 1.0,
            press: Spring::new(0.0, 300.0, 11.0).precision(0.006),
            hand: None,
            hand_at: [0.0; 2],
            past: VecDeque::new(),
            trail: [0.0; 16],
            following: false,
            picture: Canvas::default(),
            small: Canvas::default(),
            glitch: 0,
            scene: Scene::default(),
        }
    }

    /// A plain screen: no light and no strangeness.
    pub fn plain() -> Self {
        Self {
            psy: 0.0,
            ..Self::new()
        }
    }

    /// Something inside of it moves by itself.
    pub fn alive(&self) -> bool {
        self.psy > 0.0
    }

    #[allow(dead_code)] // for the waves of taps on the wallpaper, still to come
    /// The hand is a magnet for the picture.
    pub fn soft(&self) -> bool {
        self.psy > 0.0
    }

    pub fn line(&self) -> f32 {
        if !self.old {
            1.0
        } else {
            (self.warm / 0.3).clamp(0.004, 1.0)
        }
    }

    pub fn open(&self) -> f32 {
        if !self.old {
            return 1.0;
        }
        let part = ((self.warm - 0.3) / 0.7).clamp(0.0, 1.0);
        1.0 - (1.0 - part).powi(3)
    }

    #[allow(dead_code)] // for the waves of taps on the wallpaper, still to come
    /// Presses or lets go where the hand is, in the coordinates of the tube.
    pub fn touch(&mut self, at: Option<[f32; 2]>) {
        match at {
            Some(at) => {
                self.hand_at = at;
                if self.hand.is_none() {
                    self.press.stiffness = 520.0;
                    self.press.damping = 38.0;
                    self.press.set(1.0);
                }
            }
            None => {
                self.press.stiffness = 300.0;
                self.press.damping = 11.0;
                self.press.set(0.0);
            }
        }
        self.hand = at;
    }

    /// Moves what moves by itself; returns whether it needs another frame.
    pub fn step(&mut self, dt: f32, theme: &Theme) -> bool {
        let mut busy = self.waves.step(dt);
        busy |= self.press.step(dt);
        if self.held {
            self.rigid = true;
        }
        if self.moving && theme.trails() {
            self.following = true;
        }
        if self.following {
            self.past.push_front(self.place);
            if self.past.len() > 17 {
                self.past.pop_back();
            }
            if self.past.len() > 1 {
                let a = self.past[0];
                let b = self.past[1];
                let speed = ((a[0] - b[0]).hypot(a[1] - b[1])) / dt.max(0.001);
                self.rush += (speed - self.rush) * 0.35;
            }
            let mut rest: f32 = 0.0;
            for i in 0..8 {
                let then = self.past[(i * 2).min(self.past.len() - 1)];
                let x = then[0] - self.place[0];
                let y = then[1] - self.place[1];
                // Columns: the first two rows hold x, the others y.
                let (col, row) = (i % 4, i / 4);
                self.trail[col * 4 + row] = x;
                self.trail[col * 4 + row + 2] = y;
                rest = rest.max(x.abs()).max(y.abs());
            }
            if !self.moving && rest < 0.1 {
                self.past.clear();
                self.rush = 0.0;
                self.trail = [0.0; 16];
                self.rigid = self.held;
                self.following = false;
            } else {
                busy = true;
            }
        }
        if !self.held && !self.following {
            self.rigid = false;
        }
        busy
    }

    /// Draws `content`, laid out in a `width` × `height` box, through the glass at `x`, `y`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        paint: &mut Paint,
        passes: &mut Vec<Pass>,
        theme: &Theme,
        look: &Look,
        rect: [f32; 4],
        content: impl FnOnce(&mut Paint, &mut Vec<Pass>),
    ) {
        let [x, y, w, h] = rect;
        if self.warm <= 0.0 || w <= 0.0 || h <= 0.0 {
            return;
        }
        // Now and then some of the tubes jerk.
        if look.glitch != self.glitch {
            self.glitch = look.glitch;
            let dice = ((look.time * 12.9898 + x * 0.071 + y * 0.013).sin() * 43758.547).fract().abs();
            if self.fault > 0.0 && dice < 0.3 {
                self.waves.tear(0.5, theme.glitches() && theme.crt());
            }
        }
        let m = self.margin;
        let full = [w + 2.0 * m, h + 2.0 * m];
        let scale = paint.scale;
        let picture = self.picture.ensure(
            paint.renderer,
            (full[0] * scale).ceil() as u32,
            (full[1] * scale).ceil() as u32,
        );
        let mut scene = std::mem::take(&mut self.scene);
        scene.clear();
        {
            let mut inner = Paint {
                scene: &mut scene,
                text: paint.text,
                renderer: paint.renderer,
                scale,
                clip: None,
                origin: [0.0, 0.0],
            };
            content(&mut inner, passes);
        }
        passes.push(Pass {
            output: Output::Texture(picture),
            size: full,
            origin: [-m, -m],
            clear: Some([0.0; 4]),
            scene,
        });
        let glowing = self.psy > 0.0 && theme.glow();
        let lamp = if glowing {
            let small = self.small.ensure(
                paint.renderer,
                (full[0] / 4.0).ceil() as u32,
                (full[1] / 4.0).ceil() as u32,
            );
            let mut scene = Scene::default();
            let mut u = Uniforms::new(1.0);
            u.float(look.drift).vec2(full);
            let effect = paint.renderer.effect("glow", shaders::GLOW_FRAG);
            if let Ok(effect) = effect {
                scene.effect(
                    effect,
                    [0.0, 0.0, full[0], full[1]],
                    u.finish(),
                    [Some(picture), None, None, None],
                    None,
                );
            }
            passes.push(Pass {
                output: Output::Texture(small),
                size: full,
                origin: [0.0, 0.0],
                clear: Some([0.0; 4]),
                scene,
            });
            small
        } else {
            self.small.free(paint.renderer);
            picture
        };
        let ghosts: &[f32] = if self.following && theme.trails() {
            &[2.0, 1.0, 0.0]
        } else {
            &[0.0]
        };
        for &ghost in ghosts {
            let mut u = self.uniforms(theme, look, ghost, glowing, scale, full, h);
            let opacity = self.opacity
                * if !self.old {
                    (self.warm * 1.5).min(1.0)
                } else {
                    1.0
                };
            u.bytes[64..68].copy_from_slice(&opacity.to_ne_bytes());
            match paint
                .renderer
                .mesh_effect("tube", shaders::TUBE_VERT, shaders::TUBE_FRAG)
            {
                Ok(effect) => paint.scene.effect(
                    effect,
                    {
                        let z = self.zoom;
                        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
                        [cx - full[0] * z / 2.0, cy - full[1] * z / 2.0, full[0] * z, full[1] * z]
                    },
                    u.finish(),
                    [Some(picture), Some(lamp), None, None],
                    paint.clip,
                ),
                Err(error) => log::error!("{error:#}"),
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn uniforms(
        &self,
        theme: &Theme,
        look: &Look,
        ghost: f32,
        glowing: bool,
        scale: f32,
        full: [f32; 2],
        height: f32,
    ) -> Uniforms {
        let flash = if self.old && self.warm < 1.0 {
            (1.0 - (self.warm - 0.3).max(0.0) * 2.2).max(0.0)
        } else {
            0.0
        };
        let jolt = self.waves.jolt
            + if self.psy > 0.0 && theme.glitches() {
                self.fault * (1.0 - self.warm)
            } else {
                0.0
            };
        let seed = self.waves.seed + if self.psy > 0.0 { self.warm } else { 0.0 };
        let trail = if ghost == 0.0 && self.rigid {
            [0.0; 16]
        } else {
            self.trail
        };
        let grip = self.grip.unwrap_or(height / 2.0) + self.margin;
        let mut u = Uniforms::new(1.0);
        u.float(DOT)
            .float(if theme.crt() { self.lines } else { 0.0 })
            .float(look.degauss)
            .float(flash)
            .float(jolt)
            .float(seed)
            .float(ghost)
            .float(grip)
            .float(self.line())
            .float(self.open().max(2.0 / height.max(1.0)))
            .float(scale)
            .float(self.margin)
            .float(self.strong)
            .float(self.psy * theme.mood())
            .float(look.time)
            .float(self.rush)
            .float(if glowing { 1.0 } else { 0.0 })
            .vec4([self.hand_at[0], self.hand_at[1], self.press.value, 0.0])
            .vec2(full)
            .vec4(theme.text)
            .vec4(theme.text_dim)
            .vec4(self.waves.wave[0])
            .vec4(self.waves.wave[1])
            .vec4(self.waves.wave[2])
            .vec4(self.waves.tone[0])
            .vec4(self.waves.tone[1])
            .vec4(self.waves.tone[2])
            .mat4(trail)
            .float(theme.film());
        u
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        self.picture.free(renderer);
        self.small.free(renderer);
    }
}

/// The time of what moves by itself and the faults of the whole picture, as `Look`.
#[derive(Debug, Clone)]
pub struct Look {
    pub time: f32,
    /// The same for slow waves.
    pub drift: f32,
    /// From 1 to 0 after the phosphor changes.
    pub degauss: f32,
    ticks: u32,
    shake: f32,
    shake_from: f32,
    /// Counts the faults of the whole picture, every 9 to 29 seconds of the clock.
    pub glitch: u32,
    glitch_in: f32,
}

impl Look {
    pub fn new(time: f32) -> Self {
        Self {
            time,
            drift: time,
            degauss: 0.0,
            ticks: 0,
            shake: 1.0,
            shake_from: 0.0,
            glitch: 0,
            glitch_in: 9.0,
        }
    }

    pub fn shake(&mut self, from: f32) {
        self.shake_from = from;
        self.shake = 0.0;
        self.degauss = from;
    }

    /// One tick of the clock of moving things; `smooth` moves the slow waves every tick.
    pub fn tick(&mut self, seconds: f32, smooth: bool) {
        self.time = (self.time + seconds.clamp(0.0, 0.2)) % 3600.0;
        self.glitch_in -= seconds.clamp(0.0, 0.2);
        if self.glitch_in <= 0.0 {
            self.glitch = self.glitch.wrapping_add(1);
            let dice = ((self.time * 78.233).sin() * 43758.547).fract().abs();
            self.glitch_in = 9.0 + dice * 20.0;
        }
        self.ticks = (self.ticks + 1) % 3;
        if smooth || self.ticks == 0 {
            self.drift = self.time;
        }
    }

    /// Returns whether the degauss still runs.
    pub fn step(&mut self, dt: f32) -> bool {
        if self.shake >= 1.0 {
            return false;
        }
        self.shake = (self.shake + dt / 0.7).min(1.0);
        let t = self.shake;
        // OutQuad from `shake_from` to 0.
        self.degauss = self.shake_from * (1.0 - (1.0 - (1.0 - t) * (1.0 - t)));
        self.shake < 1.0
    }
}

