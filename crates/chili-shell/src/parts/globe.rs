//! The Earth as it is now: its day and its night, and the cities of the clocks and the weather. The
//! map is `pictures/earth.png`, made of the shapes of Natural Earth.

use std::collections::HashMap;

use chili_gfx::{Pass, TextureId, renderer::Renderer};
use jiff::{Timestamp, tz::TimeZone};

use super::{Part, rule, words, words_right};
use crate::{
    dash::{Ask, kind_of},
    shell::Shell,
    system::{
        cities::{self, City},
        sun::{self, around},
    },
    ui::{
        input::{Input, LEFT, Pointer, inside},
        marks::Marks,
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS},
    },
};

const HEAD: f32 = 46.0;
const DOT: f32 = 2.0;
const SMALL: f32 = 13.0;
/// It turns so far in a second, in radians.
const PACE: f32 = 0.06;
const LEAN: f32 = 0.35;
pub const SIZE: [f32; 2] = [375.0, HEAD + 304.0];

struct Pin {
    name: String,
    zone: TimeZone,
    /// In radians to the north and to the east.
    place: [f32; 2],
}

pub struct Globe {
    id: String,
    map: Option<TextureId>,
    /// The point in the middle, in radians.
    north: f32,
    east: f32,
    /// How fast it turns, also after the hand.
    pace: f32,
    pointer: Pointer,
    /// Where the hand was last, while it holds the globe.
    held: Option<[f32; 2]>,
    /// How far the hand went since the last frame.
    pulled: f32,
    radius: f32,
    /// The cities that were looked for, with those that are nowhere.
    pins: HashMap<(String, String), Option<Pin>>,
    /// Those that are shown, first the chosen ones.
    shown: Vec<(String, String)>,
}

/// Where a place is on the disc, from -1 to 1 to the right and down. Nothing, if it is behind.
fn seen([up, right]: [f32; 2], north: f32, east: f32) -> Option<[f32; 2]> {
    let (x, y, z) = (up.cos() * (right - east).sin(), up.sin(), up.cos() * (right - east).cos());
    let deep = z * north.cos() + y * north.sin();
    (deep > 0.12).then(|| [x, -(y * north.cos() - z * north.sin())])
}

impl Globe {
    pub fn new(id: &str) -> Self {
        let home = cities::home().and_then(cities::place).unwrap_or([20.0, 0.0]);
        Self {
            id: id.to_owned(),
            map: None,
            north: LEAN * home[0].signum(),
            east: home[1].to_radians(),
            pace: PACE,
            pointer: Pointer::default(),
            held: None,
            pulled: 0.0,
            radius: 1.0,
            pins: HashMap::new(),
            shown: Vec::new(),
        }
    }

    fn map(&mut self, paint: &mut Paint) -> Option<TextureId> {
        if self.map.is_none() {
            let image = image::load_from_memory(include_bytes!("../../pictures/earth.png")).ok()?.into_rgba8();
            let (wide, tall) = image.dimensions();
            let mut pixels = image.into_raw();
            // Blue is the first in a texture.
            pixels.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
            let texture = paint.renderer.texture(wide, tall, chili_gfx::renderer::FORMAT, false).ok()?;
            paint.renderer.write(texture, [0, 0, wide, tall], &pixels).ok()?;
            self.map = Some(texture);
        }
        self.map
    }

    /// Finds the cities that were chosen, and those of the other widgets of the dashboard.
    fn follow(&mut self, shell: &Shell) {
        let dash = &shell.panels.borrow().dash;
        let mut wanted = cities::listed(&dash.setting(&self.id, "cities"));
        if dash.setting(&self.id, "follow") == "true" {
            wanted.extend(cities::home().cloned());
            for id in dash.tabs().iter().flat_map(|tab| tab.widgets()).filter(|id| matches!(kind_of(id), "world" | "town" | "weather" | "forecast")) {
                debug_assert!(dash.settings(id).iter().any(|s| s.ask == Ask::City));
                let zone = dash.setting(id, "zone");
                if !zone.is_empty() {
                    wanted.push(City { name: dash.setting(id, "city"), zone });
                }
            }
        }
        self.shown.clear();
        for city in wanted {
            let key = (city.name.clone(), city.zone.clone());
            if self.shown.contains(&key) {
                continue;
            }
            self.pins.entry(key.clone()).or_insert_with(|| {
                Some(Pin { place: cities::place(&city)?.map(f32::to_radians), zone: cities::zone(&city.zone)?, name: city.name })
            });
            self.shown.push(key);
        }
    }

    fn cities(&self, shell: &Shell, paint: &mut Paint, area: [f32; 4]) {
        let middle = [area[0] + area[2] / 2.0, area[1] + area[3] / 2.0];
        let font = Font::mono(SMALL);
        let mut taken: Vec<[f32; 4]> = Vec::new();
        let now = Timestamp::now();
        let points: Vec<(&Pin, [f32; 2])> = self
            .shown
            .iter()
            .filter_map(|key| self.pins.get(key)?.as_ref())
            .filter_map(|pin| Some((pin, seen(pin.place, self.north, self.east)?)))
            .map(|(pin, at)| (pin, [middle[0] + at[0] * self.radius, middle[1] + at[1] * self.radius]))
            .collect();
        for (_, [x, y]) in &points {
            // A ring goes out from it, again and again.
            let wave = (shell.look.drift * 0.6 + x * 0.01).fract();
            let ring = 4.0 + wave * 9.0;
            let tone = [1.0, 0.35, 0.45, 1.0 - wave];
            paint.outline([x - ring, y - ring, 2.0 * ring, 2.0 * ring], [0.0; 4], tone, 1.0, ring);
            paint.rect([x - 4.0, y - 4.0, 8.0, 8.0], [0.05, 0.02, 0.10, 1.0], 0.0);
            paint.rect([x - 3.0, y - 3.0, 6.0, 6.0], [1.0, 0.35, 0.45, 1.0], 0.0);
        }
        for (pin, [x, y]) in points {
            let there = now.to_zoned_datetime(pin.zone.clone());
            let text = format!("{} {:02}:{:02}", pin.name.to_uppercase(), there.hour(), there.minute());
            let [wide, tall] = paint.measure(&text, font);
            let (wide, tall) = (wide + 12.0, tall + 6.0);
            let spots = [[x + 9.0, y - tall / 2.0], [x - 9.0 - wide, y - tall / 2.0], [x - wide / 2.0, y + 9.0], [x - wide / 2.0, y - 9.0 - tall]];
            // It goes where there is room for it, or nowhere.
            let room = spots.into_iter().map(|[x, y]| [x, y, wide, tall]).find(|r| {
                let within = r[0] >= area[0] + 6.0 && r[1] >= area[1] + 6.0 && r[0] + wide <= area[0] + area[2] - 6.0 && r[1] + tall <= area[1] + area[3] - 6.0;
                within && taken.iter().all(|t| r[0] + wide < t[0] || t[0] + t[2] < r[0] || r[1] + tall < t[1] || t[1] + t[3] < r[1])
            });
            if let Some(rect) = room {
                paint.outline(rect, [0.04, 0.02, 0.12, 0.72], [1.0, 0.35, 0.45, 0.8], 1.0, 4.0);
                paint.label(&text, font, rect[0] + 6.0, rect[1] + 3.0, [1.0; 4]);
                taken.push(rect);
            }
        }
    }
}

impl Part for Globe {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        self.follow(shell);
        if self.held.is_some() {
            // It goes on as fast as the hand let it go.
            self.pace += (self.pulled / dt.max(0.001) - self.pace) * (dt * 14.0).min(1.0);
        } else {
            self.pace += (PACE - self.pace) * (dt * 1.6).min(1.0);
            self.east = around(self.east + self.pace * dt);
        }
        self.pulled = 0.0;
        true
    }

    fn busy(&self) -> bool {
        self.held.is_some()
    }

    fn input(&mut self, _shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        match input {
            Input::Press(LEFT) => self.held = self.pointer.at.filter(|p| inside([0.0, HEAD, f32::MAX, f32::MAX], *p)),
            Input::Move(at) => {
                if let Some(last) = self.held.replace(at).filter(|_| self.pointer.button.is_some()) {
                    let step = (last[0] - at[0]) / self.radius;
                    self.east = around(self.east + step);
                    self.pulled += step;
                    self.north = (self.north + (at[1] - last[1]) / self.radius).clamp(-1.3, 1.3);
                } else {
                    self.held = None;
                }
            }
            Input::Release(LEFT) | Input::Leave => self.held = None,
            _ => {}
        }
        true
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, [w, h]: [f32; 2]) {
        let theme = &shell.theme;
        let now = Timestamp::now();
        let utc = now.to_zoned_datetime(TimeZone::UTC);
        words(paint, "Earth", LETTERS, 18.0, 13.0, theme.text);
        words_right(paint, &format!("UTC {:02}:{:02}", utc.hour(), utc.minute()), LETTERS, w - 18.0, 13.0, 160.0, theme.accent);
        rule(paint, theme, 0.0, HEAD, w, false);
        let area = [1.0, HEAD + 1.0, w - 2.0, h - HEAD - 2.0];
        self.radius = area[2].min(area[3]) * 0.43;
        let Some(map) = self.map(paint) else { return };
        let corner = if shell.tablet() { RADIUS + 4.0 } else { shell.rounding() };
        let [up, right] = sun::over(now.as_millisecond() as f64 / 1000.0);
        Marks::new(theme, "globe").dot(DOT).texture(1, map).draw(paint, area, |u| {
            u.float(shell.look.drift).float(self.north).float(self.east).float(self.radius / DOT);
            u.float((corner - 1.0).max(0.0) / DOT).float(0.0).vec2([up, right]);
        });
        self.cities(shell, paint, area);
    }

    fn free(&mut self, renderer: &mut Renderer) {
        if let Some(map) = self.map.take() {
            renderer.remove(map);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::seen;

    #[test]
    fn a_place_is_seen_from_its_side() {
        let near = |a: Option<[f32; 2]>, b: [f32; 2]| a.is_some_and(|a| (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5);
        assert!(near(seen([0.3, 1.0], 0.3, 1.0), [0.0, 0.0]));
        // North is up, and east is to the right.
        assert!(near(seen([0.5, 0.0], 0.0, 0.0), [0.0, -0.5_f32.sin()]));
        assert!(near(seen([0.0, 0.5], 0.0, 0.0), [0.5_f32.sin(), 0.0]));
        assert!(seen([0.0, 3.1], 0.0, 0.0).is_none());
    }
}
