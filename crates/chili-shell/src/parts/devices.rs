//! The outputs and the inputs of sound: the volume of the chosen one and the list to choose from.

use chili_gfx::Pass;

use super::{Part, rule, words, words_width};
use crate::{
    shell::Shell,
    system::audio::{Ask, Node},
    ui::{
        input::{Input, LEFT, Pointer, Stroke, inside},
        marks::charge,
        paint::Paint,
        slider::{Slid, Slider},
        text::Font,
        theme::{LETTERS, RADIUS},
    },
};

#[derive(Clone, PartialEq)]
enum Hit {
    Mute(bool),
    Pick(bool, String),
}

pub struct Devices {
    pointer: Pointer,
    sliders: [Slider; 2],
    hits: Vec<(Hit, [f32; 4])>,
    pressed: Option<Hit>,
}

/// The rows of the list of one side.
pub fn rows(shell: &Shell) -> usize {
    shell.audio.sinks.len().max(shell.audio.sources.len()).max(1)
}

impl Devices {
    pub fn new() -> Self {
        Self {
            pointer: Pointer::default(),
            sliders: [Slider::new(), Slider::new()],
            hits: Vec::new(),
            pressed: None,
        }
    }

    fn side(&mut self, shell: &Shell, paint: &mut Paint, sink: bool, x: f32, width: f32, hits: &mut Vec<(Hit, [f32; 4])>) {
        let theme = &shell.theme;
        let (title, symbol, nodes, chosen) = if sink {
            ("Output", "speaker", &shell.audio.sinks, shell.audio.sink.as_ref())
        } else {
            ("Input", "mic", &shell.audio.sources, shell.audio.source.as_ref())
        };
        let y = 10.0;
        let th = paint.measure("A", Font::mono(LETTERS))[1];
        let over = self.pointer.at.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(h, _)| h.clone());
        words(paint, title, LETTERS, x + 4.0, y + (30.0 - th) / 2.0, theme.dull());
        if let Some(node) = chosen {
            let text = if node.muted { "MUTED".to_owned() } else { format!("{}", (node.volume * 100.0).round()) };
            let tw = words_width(paint, &text, LETTERS);
            words(paint, &text, LETTERS, x + width - 40.0 - tw, y + (30.0 - th) / 2.0, if node.muted { theme.error } else { theme.text });
            let icon = [x + width - 30.0, y, 30.0, 30.0];
            if over == Some(Hit::Mute(sink)) {
                paint.rect(icon, theme.hover(), 8.0);
            }
            let name = match (sink, node.muted) {
                (true, true) => "volume_off",
                (true, false) => "volume_up",
                (false, true) => "mic_off",
                (false, false) => "mic",
            };
            paint.centered(name, Font::icons(20.0), icon, if node.muted { theme.error } else { theme.text });
            hits.push((Hit::Mute(sink), icon));
            let fill = if node.muted { theme.text_dim } else { theme.text };
            self.sliders[usize::from(!sink)].draw(paint, theme, [x, y + 34.0, width, 32.0], node.volume, fill, shell.look.time);
        }
        if nodes.is_empty() {
            paint.centered("NOTHING HERE", Font::mono(LETTERS), [x, y + 76.0, width, 38.0], theme.text_dim);
        }
        for (i, node) in nodes.iter().enumerate() {
            let rect = [x, y + 76.0 + i as f32 * 38.0, width, 36.0];
            let active = chosen.is_some_and(|c| c.name == node.name);
            let hit = Hit::Pick(sink, node.name.clone());
            let hovered = over.as_ref() == Some(&hit);
            if active {
                charge(paint, theme, shell.look.drift, rect, RADIUS);
            } else if hovered {
                paint.rect(rect, theme.hover(), RADIUS);
            }
            let ink = if active || hovered { theme.text } else { theme.dull() };
            paint.centered(symbol, Font::icons(20.0), [rect[0] + 4.0, rect[1], 32.0, 36.0], if active { theme.text } else { theme.dull() });
            let name = if node.description.is_empty() { &node.name } else { &node.description };
            paint.with_clip([rect[0] + 42.0, rect[1], width - 52.0, 36.0], |paint| {
                words(paint, name, LETTERS, rect[0] + 42.0, rect[1] + (36.0 - th) / 2.0, ink);
            });
            hits.push((hit, rect));
        }
    }

    fn node(shell: &Shell, sink: bool) -> Option<&Node> {
        if sink { shell.audio.sink.as_ref() } else { shell.audio.source.as_ref() }
    }
}

impl Part for Devices {
    fn busy(&self) -> bool {
        self.sliders.iter().any(Slider::held)
    }

    fn fingers(&mut self, shell: &Shell, stroke: Stroke) -> bool {
        for (i, sink) in [true, false].into_iter().enumerate() {
            let Some(node) = Self::node(shell, sink) else {
                continue;
            };
            match self.sliders[i].stroke(stroke, node.volume) {
                Some(Slid::Moved(part)) => {
                    let _ = shell.sound.send(Ask::Volume {
                        sink,
                        name: node.name.clone(),
                        channels: node.channels.0,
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

    fn update(&mut self, _shell: &Shell, dt: f32) -> bool {
        let a = self.sliders[0].step(dt);
        let b = self.sliders[1].step(dt);
        a || b || true
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        for (i, sink) in [true, false].into_iter().enumerate() {
            let Some(node) = Self::node(shell, sink) else {
                continue;
            };
            let send = |volume: f32| {
                let _ = shell.sound.send(Ask::Volume {
                    sink,
                    name: node.name.clone(),
                    channels: node.channels.0,
                    volume: volume.clamp(0.0, 1.0),
                });
            };
            match self.sliders[i].input(input) {
                Some(Slid::Moved(part)) => {
                    send(part);
                    return true;
                }
                Some(Slid::Turned(step)) => {
                    send(node.volume + step as f32 * 0.03);
                    return true;
                }
                Some(Slid::Dropped) => return true,
                None => {}
            }
        }
        let over = self.pointer.at.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(h, _)| h.clone());
        match input {
            Input::Press(LEFT) => self.pressed = over,
            Input::Release(LEFT) => {
                if self.pressed.take().is_some_and(|p| Some(&p) == over.as_ref()) {
                    match over {
                        Some(Hit::Mute(sink)) => {
                            if let Some(node) = Self::node(shell, sink) {
                                let _ = shell.sound.send(Ask::Mute { sink, name: node.name.clone(), muted: !node.muted });
                            }
                        }
                        Some(Hit::Pick(sink, name)) => {
                            let _ = shell.sound.send(Ask::Default { sink, name });
                        }
                        None => {}
                    }
                }
            }
            _ => {}
        }
        !matches!(input, Input::Scroll { fingers: true, .. })
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let [w, h] = size;
        let mut hits = Vec::new();
        self.side(shell, paint, true, 14.0, w / 2.0 - 28.0, &mut hits);
        rule(paint, &shell.theme, (w / 2.0).round(), 0.0, h, true);
        self.side(shell, paint, false, w / 2.0 + 14.0, w / 2.0 - 28.0, &mut hits);
        self.hits = hits;
    }
}
