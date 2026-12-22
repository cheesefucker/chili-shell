//! The processor: the load, its history, every core and the average load.

use chili_gfx::Pass;

use super::{Part, Watching, meter, rule, scope, screen, words, words_right};
use crate::{
    shell::Shell,
    ui::{paint::Paint, text::Font, theme::LETTERS},
};

pub struct Processor {
    watching: Watching,
}

/// Columns of the cores.
pub fn columns(cores: usize) -> usize {
    if cores > 16 { 8 } else { 4 }
}

/// The height of the block for this many cores.
pub fn height(cores: usize) -> f32 {
    let rows = cores.div_ceil(columns(cores)).max(1);
    196.0 + rows as f32 * 42.0
}

impl Processor {
    pub fn new() -> Self {
        Self { watching: Watching::default() }
    }
}

impl Part for Processor {
    fn update(&mut self, shell: &Shell, _dt: f32) -> bool {
        self.watching.start(shell, false);
        true
    }

    fn close(&mut self, shell: &Shell) {
        self.watching.stop(shell, false);
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        let load = shell.load.borrow();
        let cpu = load.stats.as_ref().map(|s| &s.cpu);
        words(paint, &format!("{}%", cpu.map_or(0, |c| c.percent)), 48.0, 18.0, 6.0, theme.text);
        let name = cpu.map(|c| c.name.as_str()).filter(|n| !n.is_empty()).unwrap_or("Processor");
        words_right(paint, name, LETTERS, w - 18.0, 16.0, w - 168.0, theme.text);
        let temperature = cpu.and_then(|c| c.temperature);
        let facts: Vec<String> = [
            (load.frequency > 0.0).then(|| format!("{:.1} GHz", load.frequency / 1000.0)),
            temperature.map(|t| format!("{t}°")),
        ]
        .into_iter()
        .flatten()
        .collect();
        let hot = temperature.is_some_and(|t| t > 85);
        words_right(paint, &facts.join(" · "), 23.0, w - 18.0, 39.0, w - 168.0, if hot { theme.error } else { theme.text });
        let inner = screen(paint, theme, [15.0, 76.0, w - 30.0, 64.0]);
        scope(paint, theme, inner, shell.look.drift, 0.0, 0.0, &load.loads, theme.text);
        let columns = columns(load.cores.len());
        let cell = (w - 36.0 - (columns - 1) as f32 * 14.0) / columns as f32;
        for (i, part) in load.cores.iter().enumerate() {
            let x = 18.0 + (i % columns) as f32 * (cell + 14.0);
            let y = 148.0 + (i / columns) as f32 * 42.0;
            let busy = *part > 0.9;
            if cell > 70.0 {
                words(paint, &format!("{}", i + 1), 14.0, x, y + 6.0, theme.dull());
            }
            let size = if cell > 70.0 { 19.0 } else { 15.0 };
            words_right(paint, &format!("{}%", (part * 100.0).round()), size, x + cell, y + 4.0, cell, if busy { theme.accent } else { theme.text });
            meter(paint, theme, [x, y + 26.0, cell, 8.0], shell.look.drift, *part, if busy { theme.accent } else { theme.text });
        }
        rule(paint, theme, 0.0, h - 36.0, w, false);
        let th = paint.measure("A", Font::mono(LETTERS))[1];
        words(paint, "Load 1, 5, 15 min", LETTERS, 18.0, h - 36.0 + (36.0 - th) / 2.0, theme.dull());
        let big = paint.measure("A", Font::mono(19.0))[1];
        words_right(paint, &load.average.join("  "), 19.0, w - 18.0, h - 36.0 + (36.0 - big) / 2.0, w / 2.0, theme.text);
    }
}
