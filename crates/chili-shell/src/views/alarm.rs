//! The battery is almost empty: a red plate at the top of every screen, over everything, also over
//! windows that take the whole screen. No hand takes it away, only the charger does, and clicks go
//! through it.

use crate::{
    shell::Shell,
    ui::{
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{CORNER, Color, LETTERS, RADIUS, alpha, hex},
    },
};

const WIDE: f32 = 520.0;
const HIGH: f32 = 96.0;
const GAP: f32 = 16.0;
/// The same in every palette: some of them have a pale alarm.
const RED: &str = "#e5101f";
const INK: Color = [1.0, 1.0, 1.0, 1.0];

pub struct Alarm {
    come: Spring,
    /// It swells for a moment with every percent that is lost.
    swell: Spring,
    percent: u32,
    detail: String,
}

impl Alarm {
    pub fn new() -> Self {
        Self {
            come: Spring::new(0.0, 300.0, 20.0).precision(0.002),
            swell: Spring::new(0.0, 260.0, 12.0).precision(0.05),
            percent: 0,
            detail: String::new(),
        }
    }

    pub fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        let empty = shell.system.battery_empty();
        self.come.set(if empty { 1.0 } else { 0.0 });
        // On its way out it keeps the words it had.
        if empty && let Some(battery) = &shell.system.battery {
            if battery.percent != self.percent {
                self.percent = battery.percent;
                self.swell.kick(160.0);
            }
            self.detail = detail(battery.to_empty);
        }
        self.come.step(dt) | self.swell.step(dt)
    }

    pub fn seen(&self) -> bool {
        self.come.value > 0.002 || self.come.moving()
    }

    /// `middle` is the middle of the room for it, and `top` where that begins.
    pub fn draw(&self, paint: &mut Paint, middle: f32, room: f32, top: f32) {
        if !self.seen() {
            return;
        }
        let red = hex(RED);
        let fade = self.come.value.clamp(0.0, 1.0);
        let swell = self.swell.value;
        let w = WIDE.min(room - 2.0 * GAP);
        let y = top + GAP - (1.0 - self.come.value) * (top + GAP + HIGH + 40.0);
        let x = (middle - w / 2.0).round();
        let plate = [x - swell, y - swell / 2.0, w + 2.0 * swell, HIGH + swell];
        paint.shadow(plate, alpha(red, 0.6 * fade), CORNER, 28.0);
        paint.outline(plate, alpha(red, fade), alpha(INK, fade), 2.0, CORNER);
        let square = [x + 18.0, y + (HIGH - 60.0) / 2.0, 60.0, 60.0];
        paint.rect(square, alpha(INK, fade), RADIUS);
        paint.centered("battery_alert", Font::icons(40.0), square, alpha(red, fade));
        let big = Font::mono(40.0);
        let percent = format!("{}%", self.percent);
        let wide = paint.measure(&percent, big)[0];
        let end = x + w - 20.0;
        paint.centered(&percent, big, [end - wide, y, wide, HIGH], alpha(INK, fade));
        let left = square[0] + square[2] + 18.0;
        let space = end - wide - 16.0 - left;
        let title = paint.elided("Battery is almost empty", Font::mono(18.0), space);
        let detail = paint.elided(&self.detail, Font::mono(LETTERS), space);
        paint.label(&title, Font::mono(18.0), left, y + 24.0, alpha(INK, fade));
        paint.label(&detail, Font::mono(LETTERS), left, y + 51.0, alpha(INK, fade));
    }
}

fn detail(seconds: i64) -> String {
    match seconds / 60 {
        ..=0 => "Connect the charger".into(),
        minutes => format!("Connect the charger, {minutes} min left"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_time_is_told_when_it_is_known() {
        assert_eq!(super::detail(0), "Connect the charger");
        assert_eq!(super::detail(30), "Connect the charger");
        assert_eq!(super::detail(500), "Connect the charger, 8 min left");
    }
}
