//! The disks: how much of each is taken.

use chili_gfx::Pass;

use super::{Part, Watching, host::pair, scope, screen, words, words_right};
use crate::{
    shell::Shell,
    system::monitor::{part, size as bytes},
    ui::{paint::Paint, theme::LETTERS},
};

pub struct Storage {
    watching: Watching,
}

/// The height of the block for this many disks.
pub fn height(disks: usize, gpu: bool) -> f32 {
    let base = 20.0 + disks.clamp(1, 3) as f32 * 96.0;
    if gpu { base } else { base.max(200.0) }
}

impl Storage {
    pub fn new() -> Self {
        Self { watching: Watching::default() }
    }
}

impl Part for Storage {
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
        let disks = load.stats.as_ref().map_or(&[][..], |s| &s.disks[..]);
        let count = disks.len().clamp(1, 3);
        let share = (h - 20.0) / count as f32;
        for (i, disk) in disks.iter().take(3).enumerate() {
            let (x, y, width) = (15.0, 10.0 + i as f32 * share, w - 30.0);
            let (used, total) = (disk.usage.used as f64, disk.usage.total as f64);
            let taken = part(used, total);
            let full = taken > 0.9;
            let alone = share > 150.0;
            let name = if disk.path == "/" { "Disk" } else { disk.path.rsplit('/').next().unwrap_or("") };
            let percent = format!("{}%", (taken * 100.0).round());
            words(paint, name, LETTERS, x + 3.0, y + 9.0, theme.text);
            words_right(paint, &percent, 25.0, x + width - 3.0, y + 3.0, width / 2.0, if full { theme.error } else { theme.text });
            let tall = if alone { 52.0_f32.min(share - 130.0) } else { 14.0_f32.max(share - 72.0) };
            let inner = screen(paint, theme, [x, y + 36.0, width, tall]);
            scope(paint, theme, inner, shell.look.drift, 2.0, taken, &[], if full { theme.error } else { theme.text });
            let spare = bytes(total - used);
            let bottom = y + share;
            if alone {
                pair(paint, shell, "Whole", &bytes(total), theme.text, x + 3.0, bottom - 90.0, width - 6.0);
                pair(paint, shell, "Used", &bytes(used), theme.text, x + 3.0, bottom - 60.0, width - 6.0);
            }
            let free = if alone { spare } else { format!("{spare} of {}", bytes(total)) };
            pair(paint, shell, "Free", &free, if full { theme.error } else { theme.text }, x + 3.0, bottom - 30.0, width - 6.0);
        }
    }
}
