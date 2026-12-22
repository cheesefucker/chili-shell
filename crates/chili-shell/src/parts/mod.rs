//! What is inside of the popups.

pub mod bluetooth;
pub mod clock;
pub mod list;
pub mod modes;
pub mod news;
pub mod battery;
pub mod calendar;
pub mod devices;
pub mod host;
pub mod passed;
pub mod mixer;
pub mod player;
pub mod sound;
pub mod topics;
pub mod wifi;

use std::time::Instant;

use chili_gfx::{Pass, scene::Scene, renderer::Renderer, Output};

use crate::{
    shell::Shell,
    ui::{
        input::Input,
        paint::Paint,
        text::Font,
        theme::{Color, Theme, alpha},
        tube::Canvas,
    },
};

/// The content of a popup, under its head.
pub trait Part {
    /// Moves what moves by itself; returns whether it needs another frame.
    fn update(&mut self, _shell: &Shell, _dt: f32) -> bool {
        false
    }

    /// When it has to be drawn again without any event.
    fn deadline(&self) -> Option<Instant> {
        None
    }

    fn input(&mut self, _shell: &Shell, _input: Input) -> bool {
        false
    }

    /// A key; returns whether it was taken.
    fn key(&mut self, _shell: &Shell, _key: &crate::ui::input::Key) -> bool {
        false
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, size: [f32; 2]);

    /// It begins to leave.
    fn close(&mut self, _shell: &Shell) {}

    fn free(&mut self, _renderer: &mut Renderer) {}
}

/// The part of the popup with this name, if there is one yet.
pub fn make(shell: &Shell, name: &str, width: f32, tall: f32) -> Option<(Box<dyn Part>, [f32; 2])> {
    // The lists share the width of the drawer.
    let drawer = 475.0_f32.min(width - 60.0);
    match name {
        "clock" => Some((Box::new(clock::Clock::new()), [530.0, 222.0])),
        "player" => Some((Box::new(player::Player::new()), [530.0, 342.0])),
        "calendar" => Some((Box::new(calendar::Calendar::new()), [375.0, 322.0])),
        "passed" => Some((Box::new(passed::Passed::new()), [530.0, 210.0])),
        "host" => Some((Box::new(host::Host::new()), [375.0, 110.0])),
        "battery" if shell.system.battery.is_some() => Some((Box::new(battery::Battery::new()), [929.0, 130.0])),
        "devices" => Some((Box::new(devices::Devices::new()), [929.0, 92.0 + devices::rows(shell) as f32 * 38.0])),
        "sound" => Some((Box::new(sound::Sound::new()), [375.0, 148.0])),
        "mixer" => Some((Box::new(mixer::Mixer::new()), [375.0, 170.0])),
        "topics" => Some((Box::new(topics::Topics::new(shell)), [929.0, 52.0])),
        "modes" => Some((Box::new(modes::Modes::new()), [drawer, modes::height(shell)])),
        "news" => Some((
            Box::new(news::News::new()),
            [drawer, 200.0_f32.max(tall - modes::height(shell) - 24.0)],
        )),
        "wifi" => Some((Box::new(wifi::Wifi::new(shell)), [drawer, 620.0_f32.min(tall)])),
        "bluetooth" => Some((
            Box::new(bluetooth::Bluetooth::new(shell)),
            [drawer, 620.0_f32.min(tall)],
        )),
        _ => None,
    }
}

/// Text of an instrument: capitals, a little apart.
pub fn words(paint: &mut Paint, text: &str, size: f32, x: f32, y: f32, color: Color) -> [f32; 2] {
    paint.label(&text.to_uppercase(), Font::mono(size), x, y, color)
}

pub fn words_width(paint: &mut Paint, text: &str, size: f32) -> f32 {
    paint.measure(&text.to_uppercase(), Font::mono(size))[0]
}

/// A thin line between two parts of an instrument, with knots at its ends.
pub fn rule(paint: &mut Paint, theme: &Theme, x: f32, y: f32, length: f32, upright: bool) {
    let dim = theme.text_dim;
    let line = [dim[0] / 1.3, dim[1] / 1.3, dim[2] / 1.3, dim[3]];
    let (w, h) = if upright { (1.0, length) } else { (length, 1.0) };
    paint.rect([x, y, w, h], line, 0.0);
    for i in 0..2 {
        let at = i as f32 * (length - 3.0);
        let knot = if upright {
            [x - 1.0, y + at, 3.0, 3.0]
        } else {
            [x + at, y - 1.0, 3.0, 3.0]
        };
        paint.rect(knot, theme.text, 0.0);
    }
}

/// Big digits for the time, which leave a trail behind.
pub struct Digits {
    canvas: Canvas,
    shown: String,
    /// The trail is torn for a while after the text changes.
    roll: crate::ui::motion::Tween,
}

impl Digits {
    pub fn new() -> Self {
        Self {
            canvas: Canvas::default(),
            shown: String::new(),
            roll: crate::ui::motion::Tween::new(0.0, 0.7, crate::ui::motion::LINEAR),
        }
    }

    pub fn step(&mut self, dt: f32) -> bool {
        self.roll.step(dt)
    }

    pub fn rolling(&self) -> bool {
        self.roll.moving()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        shell: &Shell,
        paint: &mut Paint,
        passes: &mut Vec<Pass>,
        text: &str,
        size: f32,
        x: f32,
        y: f32,
        height: f32,
        tone: Color,
    ) {
        if self.shown != text {
            if !self.shown.is_empty() {
                self.roll.jump(1.0);
                self.roll.set(0.0);
            }
            self.shown = text.to_owned();
        }
        let font = Font {
            bold: true,
            ..Font::mono(size)
        };
        let measured = paint.measure(text, font);
        let w = measured[0] + 48.0;
        let scale = paint.scale;
        let texture = self.canvas.ensure(
            paint.renderer,
            (w * scale).ceil() as u32,
            (height * scale).ceil() as u32,
        );
        let mut scene = Scene::default();
        {
            let mut inner = Paint {
                scene: &mut scene,
                text: paint.text,
                renderer: paint.renderer,
                scale,
                clip: None,
                origin: [0.0, 0.0],
            };
            inner.label(text, font, 0.0, (height - measured[1]) / 2.0, [1.0, 1.0, 1.0, 1.0]);
        }
        passes.push(Pass {
            output: Output::Texture(texture),
            size: [w, height],
            origin: [0.0, 0.0],
            clear: Some([0.0; 4]),
            scene,
        });
        crate::ui::marks::Marks::new(&shell.theme, "echo")
            .ink(tone)
            .texture(1, texture)
            .draw(paint, [x, y, w, height], |u| {
                u.float(shell.look.drift)
                    .float(self.roll.value)
                    .float((size / 98.0).min(1.0));
            });
        let _ = alpha;
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        self.canvas.free(renderer);
    }
}
