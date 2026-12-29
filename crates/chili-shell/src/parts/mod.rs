//! What is inside of the popups.

pub mod agenda;
pub mod bluetooth;
pub mod clock;
pub mod list;
pub mod llama;
pub mod machines;
pub mod modes;
pub mod news;
pub mod battery;
pub mod calendar;
pub mod devices;
pub mod event;
pub mod effects;
pub mod host;
pub mod pad;
pub mod passed;
pub mod globe;
pub mod graphics;
pub mod custom;
pub mod memo;
pub mod shared;
mod sheet;
pub mod memory;
pub mod mixer;
pub mod network;
pub mod processes;
pub mod processor;
pub mod storage;
pub mod plans;
pub mod player;
pub mod rates;
pub mod sound;
pub mod timer;
pub mod topics;
pub mod tray;
mod turns;
pub mod wallpapers;
pub mod weather;
pub mod wifi;
pub mod workshop;
pub mod world;

use std::time::Instant;

use chili_gfx::{Pass, scene::Scene, renderer::Renderer, Output};

use crate::{
    dash::kind_of,
    system::widgets::MARK,
    shell::Shell,
    ui::{
        input::{Input, Stroke},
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

    /// Two fingers over it. The first stroke asks whether they are for it, and it has the rest of
    /// them, up to the last one.
    fn fingers(&mut self, _shell: &Shell, _stroke: Stroke) -> bool {
        false
    }

    /// The hand moves something inside, so a hand at rest does not take the block.
    fn busy(&self) -> bool {
        false
    }

    /// There is more of it than fits, so a finger scrolls it.
    fn scrolls(&self) -> bool {
        false
    }

    /// Somebody else draws its head, with the title and the switch.
    fn bare(&mut self) {}

    /// It is read at a glance, so its ground is plain.
    fn calm(&self) -> bool {
        false
    }

    /// It waits for words from the keyboard.
    fn typing(&self) -> bool {
        false
    }

    /// The top and the bottom of the line that is written, which has to be in sight.
    fn sight(&self) -> Option<[f32; 2]> {
        None
    }

    /// How tall it would be with everything in sight, once it was drawn.
    fn natural(&self) -> Option<f32> {
        None
    }

    /// A key; returns whether it was taken.
    fn key(&mut self, _shell: &Shell, _key: &crate::ui::input::Key) -> bool {
        false
    }

    /// Escape was pressed; returns whether it only ended what is written here, so all stays open.
    fn escape(&mut self, _shell: &Shell) -> bool {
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
    match kind_of(name) {
        "sheet" => Some((Box::new(sheet::Over::default()), [660.0, 600.0_f32.min(tall)])),
        "world" => Some((Box::new(world::World::new(name, false)), [375.0, 148.0])),
        "town" => Some((Box::new(world::World::new(name, true)), world::SMALL)),
        "weather" => Some((Box::new(weather::Weather::new(name, false)), weather::NOW)),
        "globe" => Some((Box::new(globe::Globe::new(name)), globe::SIZE)),
        "rates" => Some((Box::new(rates::Rates::new(name)), rates::SIZE)),
        "forecast" => Some((Box::new(weather::Weather::new(name, true)), weather::WEEK)),
        kind if kind.starts_with(MARK) => {
            let custom = shell.panels.borrow().dash.custom_of(name).cloned();
            let size = custom.as_ref().map_or([375.0, 110.0], |c| c.size);
            Some((Box::new(custom::Guest::new(name, custom)), size))
        }
        "clock" => Some((Box::new(clock::Clock::new(name)), [530.0, 222.0])),
        "player" => Some((Box::new(player::Player::new()), [530.0, 342.0])),
        "calendar" => Some((Box::new(calendar::Calendar::new()), calendar::SIZE)),
        "agenda" => Some((Box::new(agenda::Ahead::default()), agenda::SIZE)),
        "plans" => Some((Box::new(plans::Today::new()), plans::SIZE)),
        "timer" => Some((Box::new(timer::Timer::new(name)), timer::SIZE)),
        "passed" => Some((Box::new(passed::Passed::new()), [530.0, 210.0])),
        // The two have a page for themselves, under the themes.
        "slips" => Some((Box::new(memo::Slips::default()), [375.0, (tall - 76.0).clamp(200.0, 720.0)])),
        "paper" => Some((Box::new(memo::Paper::default()), [(width - 600.0).clamp(530.0, 848.0), (tall - 76.0).clamp(200.0, 720.0)])),
        "pad" => Some((Box::new(pad::Pad::default()), [530.0, 240.0])),
        "host" => Some((Box::new(host::Host::new()), [375.0, 110.0])),
        "computers" => Some((Box::new(machines::Machines::default()), [drawer, machines::height(&shell.links)])),
        "neighbour" => Some((Box::new(machines::Neighbour::default()), machines::SIZE)),
        "battery" => Some((Box::new(battery::Battery::new()), [929.0, 130.0])),
        "devices" => Some((Box::new(devices::Devices::new()), [929.0, 92.0 + devices::rows(shell) as f32 * 38.0])),
        "processor" => {
            let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
            Some((Box::new(processor::Processor::new()), [530.0, processor::height(cores)]))
        }
        "memory" => {
            let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
            Some((Box::new(memory::Memory::new()), [375.0, processor::height(cores)]))
        }
        "network" => Some((Box::new(network::Network::new()), [530.0, 200.0])),
        "graphics" => {
            Some((Box::new(graphics::Graphics::new()), [375.0, 128.0]))
        }
        "storage" => {
            let load = shell.load.borrow();
            let (disks, gpu) = load.stats.as_ref().map_or((1, true), |s| (s.disks.len(), s.gpu.is_some()));
            Some((Box::new(storage::Storage::new()), [375.0, storage::height(disks, gpu)]))
        }
        "processes" => Some((Box::new(processes::Processes::new()), [929.0, 238.0])),
        "models" if shell.has_llama => Some((Box::new(llama::Models::new(shell)), [drawer, 620.0_f32.min(tall)])),
        "sound" => Some((Box::new(sound::Sound::new()), [375.0, 148.0])),
        "mixer" => Some((Box::new(mixer::Mixer::new()), [375.0, 170.0])),
        "tray" => Some((Box::new(tray::Tray::new(shell)), [drawer, 620.0_f32.min(tall)])),
        "topics" => Some((Box::new(topics::Topics::new()), [929.0, 52.0])),
        "modes" => Some((Box::new(modes::Modes::new()), [drawer, modes::height(shell)])),
        "news" => Some((
            Box::new(news::News::new()),
            [drawer, 200.0_f32.max(tall - modes::height(shell) - 24.0)],
        )),
        "wifi" => Some((Box::new(wifi::Wifi::new(shell)), [drawer, 620.0_f32.min(tall)])),
        "rotation" => Some((Box::new(turns::Turns::new()), [drawer, turns::HEIGHT.min(tall)])),
        "wallpapers" => Some((Box::new(wallpapers::Wallpapers::new(shell)), wallpapers::size(shell, drawer, width, tall))),
        // Only the pictures, for the settings.
        "pictures" => Some((Box::new(wallpapers::Pictures::new()), [drawer, 620.0_f32.min(tall)])),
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

/// A screen sunk into the block: dark, framed, with the content inset.
pub fn screen(paint: &mut Paint, theme: &Theme, rect: [f32; 4]) -> [f32; 4] {
    paint.outline(rect, crate::ui::theme::mix(theme.surface, [0.0, 0.0, 0.0, 1.0], 0.45), theme.edge(), 1.0, 9.0);
    [rect[0] + 5.0, rect[1] + 5.0, rect[2] - 10.0, rect[3] - 10.0]
}

/// The scope of the `gauge` shader: a level for the look 2, else a history of up to 40 values.
pub fn scope(paint: &mut Paint, theme: &Theme, rect: [f32; 4], time: f32, look: f32, part: f32, values: &[f32], fill: Color) {
    const LENGTH: usize = 40;
    let shown: Vec<f32> = values[values.len().saturating_sub(LENGTH)..].iter().map(|v| v.clamp(0.0, 1.0)).collect();
    let mut row = vec![0.0; LENGTH - shown.len()];
    row.extend(shown);
    row.resize(48, 0.0);
    // Qt fills its matrices by rows and the shader reads them by columns.
    let mat = |at: usize| -> [f32; 16] { std::array::from_fn(|i| row[at + (i % 4) * 4 + i / 4]) };
    crate::ui::marks::Marks::new(theme, "gauge").fill(fill).draw(paint, rect, |u| {
        u.float(time).float(look).float(part).float(LENGTH as f32).mat4(mat(0)).mat4(mat(16)).mat4(mat(32));
    });
}

/// A meter of the `code` shader.
pub fn meter(paint: &mut Paint, theme: &Theme, rect: [f32; 4], time: f32, part: f32, fill: Color) {
    crate::ui::marks::Marks::new(theme, "code").fill(fill).draw(paint, rect, |u| {
        u.float(time).float(part.clamp(0.0, 1.0)).float(0.0).vec4(theme.accent);
    });
}

/// Keeps the load measured while a part is open.
#[derive(Default)]
pub struct Watching {
    on: bool,
}

impl Watching {
    pub fn start(&mut self, shell: &Shell, tasks: bool) {
        if !self.on {
            self.on = true;
            shell.watch(true, tasks);
        }
    }

    pub fn stop(&mut self, shell: &Shell, tasks: bool) {
        if self.on {
            self.on = false;
            shell.watch(false, tasks);
        }
    }
}

/// Text placed by its right edge, at most `room` wide.
pub fn words_right(paint: &mut Paint, text: &str, size: f32, right: f32, y: f32, room: f32, color: Color) {
    let width = words_width(paint, text, size).min(room);
    paint.with_clip([right - width, y - 4.0, width, size * 2.0], |paint| {
        words(paint, text, size, right - width, y, color);
    });
}
