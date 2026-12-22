//! The programs that play, each with its volume.

use chili_gfx::Pass;

use super::{Part, words, words_width};
use crate::{
    shell::Shell,
    system::audio::Ask,
    ui::{
        input::{Input, LEFT, Pointer, Stroke, inside},
        paint::Paint,
        slider::{Slid, Slider},
        text::Font,
        theme::LETTERS,
    },
};

pub struct Mixer {
    pointer: Pointer,
    sliders: Vec<(u32, Slider)>,
    mutes: Vec<(u32, [f32; 4])>,
    pressed: Option<u32>,
    scroll: f32,
}

impl Mixer {
    pub fn new() -> Self {
        Self {
            pointer: Pointer::default(),
            sliders: Vec::new(),
            mutes: Vec::new(),
            pressed: None,
            scroll: 0.0,
        }
    }

    fn slider(&mut self, index: u32) -> &mut Slider {
        if let Some(at) = self.sliders.iter().position(|(i, _)| *i == index) {
            return &mut self.sliders[at].1;
        }
        self.sliders.push((index, Slider::new()));
        &mut self.sliders.last_mut().expect("just pushed").1
    }
}

impl Part for Mixer {
    fn busy(&self) -> bool {
        self.sliders.iter().any(|(_, s)| s.held())
    }

    fn fingers(&mut self, shell: &Shell, stroke: Stroke) -> bool {
        for stream in &shell.audio.streams {
            match self.slider(stream.index).stroke(stroke, stream.volume) {
                Some(Slid::Moved(part)) => {
                    let _ = shell.sound.send(Ask::StreamVolume {
                        index: stream.index,
                        channels: stream.channels,
                        volume: part,
                    });
                    return true;
                }
                Some(_) => return true,
                None => {}
            }
        }
        false
    }

    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        let streams: Vec<u32> = shell.audio.streams.iter().map(|s| s.index).collect();
        self.sliders.retain(|(i, _)| streams.contains(i));
        let mut moving = false;
        for (_, slider) in &mut self.sliders {
            moving |= slider.step(dt);
        }
        moving || !self.sliders.is_empty()
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        let input = match input {
            Input::Move(p) => Input::Move([p[0], p[1] + self.scroll]),
            other => other,
        };
        for stream in &shell.audio.streams {
            let send = |volume: f32| {
                let _ = shell.sound.send(Ask::StreamVolume {
                    index: stream.index,
                    channels: stream.channels,
                    volume: volume.clamp(0.0, 1.0),
                });
            };
            match self.slider(stream.index).input(input) {
                Some(Slid::Moved(part)) => {
                    send(part);
                    return true;
                }
                Some(Slid::Turned(step)) => {
                    send(stream.volume + step as f32 * 0.03);
                    return true;
                }
                _ => {}
            }
        }
        let at = self.pointer.at.map(|p| [p[0], p[1] + self.scroll]);
        let over = at.and_then(|p| self.mutes.iter().find(|(_, r)| inside(*r, p))).map(|(i, _)| *i);
        match input {
            Input::Press(LEFT) => self.pressed = over,
            Input::Release(LEFT) => {
                if let Some(index) = self.pressed.take().filter(|i| Some(*i) == over)
                    && let Some(stream) = shell.audio.streams.iter().find(|s| s.index == index)
                {
                    let _ = shell.sound.send(Ask::StreamMute { index, muted: !stream.muted });
                }
            }
            Input::Scroll { dy, fingers } => {
                let rows = shell.audio.streams.len() as f32 * 80.0;
                let step = crate::ui::input::scrolled(dy, fingers, 40.0);
                self.scroll = (self.scroll + step).clamp(0.0, (rows - 150.0).max(0.0));
            }
            _ => {}
        }
        true
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        let streams = &shell.audio.streams;
        if streams.is_empty() {
            paint.centered("NO PROGRAM PLAYS", Font::mono(LETTERS), [0.0, 0.0, w, h], theme.text_dim);
            self.mutes.clear();
            return;
        }
        let width = w - 28.0;
        let at = self.pointer.at.map(|p| [p[0], p[1] + self.scroll]);
        let mut mutes = Vec::new();
        let scroll = self.scroll;
        paint.with_clip([14.0, 10.0, width, h - 20.0], |paint| {
            paint.with_origin([0.0, -scroll], |paint| {
                for (row, stream) in streams.iter().enumerate() {
                    let y = 10.0 + row as f32 * 80.0;
                    let icon = [14.0, y + 4.0, 30.0, 30.0];
                    let hovered = at.is_some_and(|p| inside(icon, p));
                    if hovered {
                        paint.rect(icon, theme.hover(), 8.0);
                    }
                    paint.centered(
                        if stream.muted { "volume_off" } else { "volume_up" },
                        Font::icons(20.0),
                        icon,
                        if stream.muted { theme.error } else { theme.text },
                    );
                    mutes.push((stream.index, icon));
                    let name = if !stream.media.is_empty() && stream.media != stream.program {
                        format!("{}: {}", stream.program, stream.media)
                    } else {
                        stream.program.clone()
                    };
                    let number = format!("{}", (stream.volume * 100.0).round());
                    let nw = words_width(paint, &number, LETTERS);
                    paint.with_clip([52.0, y, width - 38.0 - 60.0, 30.0], |paint| {
                        words(paint, &name, LETTERS, 52.0, y + 9.0, theme.text);
                    });
                    words(
                        paint,
                        &number,
                        LETTERS,
                        14.0 + width - nw,
                        y + 9.0,
                        if stream.muted { theme.text_dim } else { theme.accent },
                    );
                    let fill = if stream.muted { theme.text_dim } else { theme.text };
                    let time = shell.look.time;
                    let index = stream.index;
                    let volume = stream.volume;
                    let slider = self.slider(index);
                    slider.draw(paint, theme, [14.0, y + 38.0, width, 32.0], volume, fill, time);
                }
            });
        });
        self.mutes = mutes;
    }
}
