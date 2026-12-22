//! The volume of the default output: a wave of the peak, the number, mute and a slider.

use chili_gfx::Pass;

use super::{Part, words, words_width};
use crate::{
    shell::Shell,
    system::audio::{self, Ask},
    ui::{
        button::Button,
        input::{Input, LEFT, Pointer, Stroke, inside},
        marks::Marks,
        motion::Spring,
        paint::Paint,
        slider::{Slid, Slider},
        theme::{LETTERS, mix},
    },
};

pub struct Sound {
    pointer: Pointer,
    mark: Spring,
    loud: Spring,
    slider: Slider,
    asked: Option<f32>,
    listening: bool,
    mute: [f32; 4],
    pressed: bool,
}

impl Sound {
    pub fn new() -> Self {
        Self {
            pointer: Pointer::default(),
            mark: Spring::new(0.0, 400.0, 40.0).precision(0.0005),
            loud: Spring::new(0.0, 420.0, 34.0).precision(0.01),
            slider: Slider::new(),
            asked: None,
            listening: false,
            mute: [0.0; 4],
            pressed: false,
        }
    }
}

/// The volume asked of the default output.
pub fn set_volume(shell: &Shell, volume: f32) {
    if let Some(sink) = &shell.audio.sink {
        let _ = shell.sound.send(Ask::Volume {
            sink: true,
            name: sink.name.clone(),
            channels: sink.channels.0,
            volume: volume.clamp(0.0, 1.0),
        });
    }
}

impl Part for Sound {
    fn busy(&self) -> bool {
        self.slider.held()
    }

    fn fingers(&mut self, shell: &Shell, stroke: Stroke) -> bool {
        match self.slider.stroke(stroke, self.mark.value) {
            Some(Slid::Moved(part)) => {
                self.asked = Some(part);
                set_volume(shell, part);
                true
            }
            Some(_) => true,
            None => false,
        }
    }

    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        if !self.listening {
            self.listening = true;
            shell.listen(true);
        }
        let sink = shell.audio.sink.as_ref();
        let volume = sink.map_or(0.0, |s| s.volume);
        let muted = sink.is_some_and(|s| s.muted);
        if !self.slider.held() {
            self.asked = None;
        }
        self.mark.hold(self.slider.held());
        self.mark.set(self.asked.unwrap_or(volume));
        self.loud.set(if muted { 0.0 } else { audio::peak().powf(0.6).min(1.0) });
        let a = self.mark.step(dt);
        let b = self.loud.step(dt);
        let c = self.slider.step(dt);
        // The wave moves all the time.
        a || b || c || true
    }

    fn close(&mut self, shell: &Shell) {
        if self.listening {
            self.listening = false;
            shell.listen(false);
        }
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        match self.slider.input(input) {
            Some(Slid::Moved(part)) => {
                self.asked = Some(part);
                set_volume(shell, part);
                return true;
            }
            Some(Slid::Turned(step)) => {
                let volume = shell.audio.sink.as_ref().map_or(0.0, |s| s.volume);
                set_volume(shell, volume + step as f32 * 0.03);
                return true;
            }
            Some(Slid::Dropped) => return true,
            None => {}
        }
        let over = self.pointer.at.is_some_and(|p| inside(self.mute, p));
        match input {
            Input::Press(LEFT) => self.pressed = over,
            Input::Release(LEFT) => {
                if std::mem::take(&mut self.pressed)
                    && over
                    && let Some(sink) = &shell.audio.sink
                {
                    let _ = shell.sound.send(Ask::Mute {
                        sink: true,
                        name: sink.name.clone(),
                        muted: !sink.muted,
                    });
                }
            }
            _ => {}
        }
        !matches!(input, Input::Scroll { fingers: true, .. })
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, _] = size;
        let muted = shell.audio.sink.as_ref().is_some_and(|s| s.muted);
        let well = [14.0, 14.0, w - 150.0, 74.0];
        paint.outline(well, mix(theme.surface, [0.0, 0.0, 0.0, 1.0], 0.45), theme.edge(), 1.0, 9.0);
        let level = if muted { 0.0 } else { self.mark.value.clamp(0.0, 1.0) };
        let power = self.loud.value.max(0.0);
        Marks::new(theme, "wave").draw(paint, [well[0] + 5.0, well[1] + 5.0, well[2] - 10.0, well[3] - 10.0], |u| {
            u.float(level).float(power).float(shell.look.time);
        });
        let number = format!("{}", (self.mark.value.clamp(0.0, 1.0) * 100.0).round());
        let nw = words_width(paint, &number, 48.0);
        words(paint, &number, 48.0, w - nw - 14.0, 10.0, if muted { theme.text_dim } else { theme.text });
        self.mute = [w - 108.0 - 14.0, 62.0, 108.0, 26.0];
        let mut button = Button::words(if muted { "MUTED" } else { "MUTE" });
        button.active = muted;
        button.tone = Some(theme.error);
        button.hovered = self.pointer.at.is_some_and(|p| inside(self.mute, p));
        button.pressed = button.hovered && self.pressed;
        button.draw(paint, theme, self.mute);
        let fill = if muted { theme.text_dim } else { theme.text };
        self.slider
            .draw(paint, theme, [14.0, 98.0, w - 28.0, 36.0], self.mark.value, fill, shell.look.time);
        let _ = LETTERS;
    }
}
