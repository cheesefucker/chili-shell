//! The graphics card: its load, its heat and its memory.

use chili_gfx::Pass;

use super::{Part, Watching, host::pair, meter, words, words_right};
use crate::{
    shell::Shell,
    system::monitor::{gigabytes, part},
    ui::{paint::Paint, theme::LETTERS},
};

pub struct Graphics {
    watching: Watching,
}

impl Graphics {
    pub fn new() -> Self {
        Self { watching: Watching::default() }
    }
}

impl Part for Graphics {
    fn update(&mut self, shell: &Shell, _dt: f32) -> bool {
        self.watching.start(shell, false);
        true
    }

    fn close(&mut self, shell: &Shell) {
        self.watching.stop(shell, false);
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, _] = size;
        let load = shell.load.borrow();
        let gpu = load.stats.as_ref().and_then(|s| s.gpu.as_ref());
        words(paint, &format!("{}%", gpu.map_or(0, |g| g.percent)), 40.0, 18.0, 6.0, theme.text);
        let name = gpu.map(|g| g.name.as_str()).filter(|n| !n.is_empty()).unwrap_or("Graphics");
        words_right(paint, name, LETTERS, w - 18.0, 14.0, w - 148.0, theme.text);
        if let Some(t) = gpu.and_then(|g| g.temperature) {
            words_right(paint, &format!("{t}°"), 23.0, w - 18.0, 35.0, w - 148.0, theme.text);
        }
        let (used, total) = gpu.and_then(|g| g.memory.as_ref()).map_or((0.0, 0.0), |m| (m.used as f64, m.total as f64));
        pair(paint, shell, "Video memory", &format!("{} / {} GB", gigabytes(used), gigabytes(total)), theme.text, 18.0, 64.0, w - 36.0);
        meter(paint, theme, [18.0, 98.0, w - 36.0, 14.0], shell.look.drift, part(used, total), theme.text);
    }
}
