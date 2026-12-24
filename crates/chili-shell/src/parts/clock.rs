use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chili_gfx::{Pass, renderer::Renderer};

use super::{Digits, Part, rule, words, words_width};
use crate::{
    shell::Shell,
    system::time,
    ui::{
        marks::Marks,
        motion::{Curve, Tween},
        paint::Paint,
    },
};

/// `Easing.OutExpo`, near enough.
const OUT_EXPO: Curve = Curve([0.16, 1.0, 0.3, 1.0]);

/// The time, and the light of the day.
pub struct Clock {
    id: String,
    seconds: bool,
    digits: Digits,
    grown: Tween,
}

impl Clock {
    pub fn new(id: &str) -> Self {
        let mut grown = Tween::new(0.0, 0.7, OUT_EXPO);
        grown.set(1.0);
        Self {
            id: id.to_owned(),
            seconds: true,
            digits: Digits::new(),
            grown,
        }
    }
}

impl Part for Clock {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        self.seconds = shell.panels.borrow().dash.setting(&self.id, "seconds") == "true";
        let a = self.grown.step(dt);
        let b = self.digits.step(dt);
        a || b
    }

    fn deadline(&self) -> Option<Instant> {
        if !self.seconds {
            return Some(Instant::now() + Duration::from_secs(time::now().to_next_minute()));
        }
        // The seconds tick.
        let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        Some(Instant::now() + Duration::from_nanos(1_000_000_000 - since.subsec_nanos() as u64))
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let now = time::now();
        let [w, _] = size;
        let text = format!("{}:{}", now.hours(), now.minutes());
        self.digits
            .draw(shell, paint, passes, &text, 98.0, 15.0, 0.0, 115.0, theme.text);
        rule(paint, theme, 348.0, 0.0, 116.0, true);
        let lines = [
            (now.weekday_name().to_owned(), theme.text),
            (format!("{} {}", now.day, &now.month_name()[..3]), theme.text_dim),
            (format!("{:02}", now.second), theme.accent),
        ];
        let count = if self.seconds { 3 } else { 2 };
        for (i, (line, color)) in lines.iter().take(count).enumerate() {
            let width = words_width(paint, line, 16.0);
            let y = 16.0 + i as f32 * 28.0;
            words(paint, line, 16.0, w - 18.0 - width, y + 5.0, *color);
        }
        rule(paint, theme, 0.0, 115.0, w, false);
        let day = (now.hour * 60 + now.minute) as f32 / 1440.0;
        let grown = self.grown.value;
        Marks::new(theme, "day").draw(paint, [18.0, 128.0, w - 35.0, 68.0], |u| {
            u.float(shell.look.drift).float(day).float(grown);
        });
        for i in 0..5 {
            let label = format!("{:02}", i * 6);
            let width = words_width(paint, &label, 14.0);
            let x = 18.0 + i as f32 * (w - 35.0) / 4.0
                - match i {
                    0 => 0.0,
                    4 => width,
                    _ => width / 2.0,
                };
            words(paint, &label, 14.0, x.round(), 199.0, theme.text_dim);
        }
    }

    fn free(&mut self, renderer: &mut Renderer) {
        self.digits.free(renderer);
    }
}
