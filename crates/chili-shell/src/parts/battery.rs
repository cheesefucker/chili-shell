//! The battery: the charge, a scope of it, and the facts.

use std::time::{Duration, Instant};

use chili_gfx::Pass;

use super::{Part, words};
use crate::{
    shell::Shell,
    system::host,
    ui::{marks::Marks, paint::Paint, text::Font, theme::{LETTERS, mix}},
};

pub struct Battery {
    health: Option<f64>,
}

impl Battery {
    pub fn new() -> Self {
        Self { health: host::health() }
    }
}

/// A name above a value.
fn fact(paint: &mut Paint, shell: &Shell, title: &str, text: &str, tone: crate::ui::theme::Color, rect: [f32; 2], width: f32) {
    let theme = &shell.theme;
    paint.with_clip([rect[0], rect[1], width, 52.0], |paint| {
        words(paint, title, 14.0, rect[0], rect[1] + 2.0, theme.dull());
        words(paint, text, 23.0, rect[0], rect[1] + 22.0, tone);
    });
}

impl Part for Battery {
    fn update(&mut self, _shell: &Shell, _dt: f32) -> bool {
        true
    }

    fn deadline(&self) -> Option<Instant> {
        Some(Instant::now() + Duration::from_secs(5))
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        let Some(battery) = shell.system.battery.as_ref() else {
            paint.centered("NO BATTERY", Font::mono(LETTERS), [0.0, 0.0, w, h], theme.text_dim);
            return;
        };
        let low = shell.system.battery_low();
        let charging = shell.system.charging();
        let rate = battery.rate.abs();
        let full = charging && rate < 0.5;
        words(paint, &format!("{}%", battery.percent), 58.0, 18.0, 8.0, if low { theme.error } else { theme.text });
        let state = if full { "Plugged in" } else if charging { "Charging" } else { "On battery" };
        words(paint, state, LETTERS, 18.0, 92.0, if low { theme.error } else { theme.text_dim });
        let screen = [190.0, 16.0, 220.0, h - 32.0];
        paint.outline(screen, mix(theme.surface, [0.0, 0.0, 0.0, 1.0], 0.45), theme.edge(), 1.0, 9.0);
        Marks::new(theme, "gauge")
            .fill(if low { theme.error } else { theme.text })
            .draw(paint, [screen[0] + 5.0, screen[1] + 5.0, screen[2] - 10.0, screen[3] - 10.0], |u| {
                u.float(shell.look.drift)
                    .float(2.0)
                    .float(battery.percent as f32 / 100.0)
                    .float(40.0)
                    .mat4([0.0; 16])
                    .mat4([0.0; 16])
                    .mat4([0.0; 16]);
            });
        let x = 436.0;
        let cell = (w - x - 18.0 - 24.0) / 2.0;
        let left = if charging { battery.to_full } else { battery.to_empty };
        let flow = if rate > 0.05 {
            format!("{}{:.1} W", if charging { "+" } else { "-" }, rate)
        } else {
            "0 W".to_owned()
        };
        let facts = [
            (if charging { "Full in" } else { "Empty in" }, if left > 0 { host::span(left as f64) } else { "–".to_owned() }, theme.text),
            ("Flow", flow, theme.accent),
            ("Energy", format!("{:.1} / {:.1} Wh", battery.energy, battery.capacity), theme.text),
            (
                "Health",
                self.health.map_or("–".to_owned(), |h| format!("{}%", h.round())),
                if self.health.is_some_and(|h| h < 50.0) { theme.error } else { theme.text },
            ),
        ];
        for (i, (title, text, tone)) in facts.iter().enumerate() {
            let at = [x + (i % 2) as f32 * (cell + 24.0), 12.0 + (i / 2) as f32 * 54.0];
            fact(paint, shell, title, text, *tone, at, cell);
        }
    }
}
