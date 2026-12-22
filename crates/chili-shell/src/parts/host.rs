//! Who works on what: the user and the host, the kernel, how long it is up.

use std::time::{Duration, Instant};

use chili_gfx::Pass;

use super::{Part, words, words_width};
use crate::{
    shell::Shell,
    system::host,
    ui::{paint::Paint, text::Font, theme::LETTERS},
};

pub struct Host {
    name: String,
    kernel: String,
}

impl Host {
    pub fn new() -> Self {
        Self {
            name: host::name(),
            kernel: host::kernel(),
        }
    }
}

/// A name on the left and its value on the right.
pub fn pair(paint: &mut Paint, shell: &Shell, title: &str, text: &str, tone: crate::ui::theme::Color, x: f32, y: f32, width: f32) {
    let theme = &shell.theme;
    let th = paint.measure("A", Font::mono(LETTERS))[1];
    words(paint, title, LETTERS, x, y + (30.0 - th) / 2.0, theme.dull());
    let room = width - words_width(paint, title, LETTERS) - 10.0;
    let big = paint.measure("A", Font::mono(19.0))[1];
    let tw = words_width(paint, text, 19.0).min(room);
    paint.with_clip([x + width - tw, y, tw, 30.0], |paint| {
        words(paint, text, 19.0, x + width - tw, y + (30.0 - big) / 2.0, tone);
    });
}

impl Part for Host {
    fn deadline(&self) -> Option<Instant> {
        Some(Instant::now() + Duration::from_secs(30))
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let width = size[0] - 36.0;
        let user = std::env::var("USER").unwrap_or_default();
        pair(paint, shell, &user, &self.name, theme.text, 18.0, 9.0, width);
        pair(paint, shell, "Linux", &self.kernel, theme.text, 18.0, 39.0, width);
        pair(paint, shell, "Up for", &host::span(host::uptime()), theme.accent, 18.0, 69.0, width);
    }
}
