//! The memory: how much is taken, the cache and the swap.

use chili_gfx::Pass;

use super::{Part, Watching, host::pair, meter, scope, screen, words, words_right, words_width};
use crate::{
    shell::Shell,
    system::monitor::{gigabytes, part},
    ui::{paint::Paint, theme::LETTERS},
};

pub struct Memory {
    watching: Watching,
}

impl Memory {
    pub fn new() -> Self {
        Self { watching: Watching::default() }
    }
}

impl Part for Memory {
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
        let (used, total) = load.stats.as_ref().map_or((0.0, 0.0), |s| (s.memory.used as f64, s.memory.total as f64));
        let taken = part(used, total);
        let full = taken > 0.9;
        let number = gigabytes(used);
        words(paint, &number, 48.0, 18.0, 6.0, if full { theme.error } else { theme.text });
        let nw = words_width(paint, &number, 48.0);
        words(paint, &format!("/ {} GB", gigabytes(total)), 19.0, 18.0 + nw + 8.0, 36.0, theme.text_dim);
        words_right(paint, "Memory", LETTERS, w - 18.0, 16.0, w, theme.text);
        words_right(paint, &format!("{}%", (taken * 100.0).round()), 23.0, w - 18.0, 39.0, w, if full { theme.error } else { theme.text });
        let inner = screen(paint, theme, [15.0, 76.0, w - 30.0, 52.0]);
        scope(paint, theme, inner, shell.look.drift, 2.0, taken, &[], if full { theme.error } else { theme.text });
        let width = w - 36.0;
        pair(paint, shell, "Free", &format!("{} GB", gigabytes(total - used)), theme.text, 18.0, 140.0, width);
        pair(paint, shell, "Cache", &format!("{} GB", gigabytes(load.cached)), theme.text, 18.0, 170.0, width);
        let (swap_used, swap_total) = load.swap;
        let swap = if swap_total > 0.0 {
            format!("{} / {} GB", gigabytes(swap_used), gigabytes(swap_total))
        } else {
            "None".to_owned()
        };
        pair(paint, shell, "Swap", &swap, theme.text, 18.0, 200.0, width);
        if swap_total > 0.0 {
            let swapped = part(swap_used, swap_total);
            meter(paint, theme, [18.0, 236.0, width, 12.0], shell.look.drift, swapped, if swapped > 0.8 { theme.error } else { theme.text });
        }
    }
}
