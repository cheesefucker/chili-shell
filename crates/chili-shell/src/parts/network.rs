//! The traffic in and out through the way out, and where it goes.

use chili_gfx::Pass;

use super::{Part, Watching, host::pair, rule, scope, screen, words, words_right};
use crate::{
    shell::Shell,
    system::monitor::size,
    ui::{paint::Paint, text::Font, theme::LETTERS},
};

pub struct Network {
    watching: Watching,
}

impl Network {
    pub fn new() -> Self {
        Self { watching: Watching::default() }
    }
}

impl Part for Network {
    fn update(&mut self, shell: &Shell, _dt: f32) -> bool {
        self.watching.start(shell, false);
        true
    }

    fn close(&mut self, shell: &Shell) {
        self.watching.stop(shell, false);
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size_: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size_;
        let load = shell.load.borrow();
        let peak = load.received.iter().chain(&load.sent).fold(10240.0_f32, |a, b| a.max(*b));
        let width = (w - 42.0) / 2.0;
        for (i, (symbol, values, total)) in [
            ("arrow_downward", &load.received, load.totals.0),
            ("arrow_upward", &load.sent, load.totals.1),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 15.0 + i as f32 * (width + 12.0);
            paint.centered(symbol, Font::icons(22.0), [x, 10.0, 24.0, 38.0], theme.accent);
            let now = values.last().copied().unwrap_or(0.0) as f64;
            let th = paint.measure("A", Font::mono(25.0))[1];
            words(paint, &format!("{}/s", size(now)), 25.0, x + 30.0, 10.0 + (38.0 - th) / 2.0, theme.text);
            let inner = screen(paint, theme, [x, 54.0, width, 62.0]);
            let scaled: Vec<f32> = values.iter().map(|v| v / peak).collect();
            scope(paint, theme, inner, shell.look.drift, 3.0, 0.0, &scaled, theme.text);
            pair(paint, shell, "In all", &size(total), theme.text, x + 3.0, 122.0, width - 6.0);
        }
        rule(paint, theme, 0.0, h - 36.0, w, false);
        let th = paint.measure("A", Font::mono(LETTERS))[1];
        let where_ = [load.link.as_str(), load.address.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let font = Font::mono(LETTERS);
        let ww = paint.measure(&where_, font)[0];
        paint.label(&where_, font, w - 18.0 - ww, h - 36.0 + (36.0 - th) / 2.0, theme.text_dim);
        let name = shell.system.network_name();
        let name = if name.is_empty() { "Not connected".to_owned() } else { name };
        paint.with_clip([18.0, h - 36.0, w - 36.0 - ww - 12.0, 36.0], |paint| {
            words(paint, &name, LETTERS, 18.0, h - 36.0 + (36.0 - th) / 2.0, theme.text);
        });
    }
}
