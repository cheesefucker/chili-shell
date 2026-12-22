use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// A colour, straight RGBA from 0 to 1.
pub type Color = [f32; 4];

pub fn hex(text: &str) -> Color {
    let text = text.trim_start_matches('#');
    let channel = |i: usize| {
        u8::from_str_radix(text.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0) as f32 / 255.0
    };
    let alpha = if text.len() >= 8 { channel(6) } else { 1.0 };
    [channel(0), channel(2), channel(4), alpha]
}

pub fn mix(a: Color, b: Color, part: f32) -> Color {
    [
        a[0] + (b[0] - a[0]) * part,
        a[1] + (b[1] - a[1]) * part,
        a[2] + (b[2] - a[2]) * part,
        a[3] + (b[3] - a[3]) * part,
    ]
}

pub fn alpha(c: Color, a: f32) -> Color {
    [c[0], c[1], c[2], c[3] * a]
}

#[allow(dead_code)] // for Vision and the settings, still to come
pub struct Tube {
    pub name: &'static str,
    pub group: &'static str,
    /// Background, low, middle, ink, the second colour and alarm; `None` for the wallpaper.
    pub colors: Option<[&'static str; 6]>,
}

/// The choice is remembered by its place here, so new ones go to the end.
pub const TUBES: &[Tube] = &[
    Tube { name: "Wall", group: "wall", colors: None },
    Tube { name: "Ice", group: "vivid", colors: Some(["#05070b", "#1d3c66", "#3f8fdc", "#b4ecff", "#ff2f7d", "#ff5a3c"]) },
    Tube { name: "Dogma", group: "vivid", colors: Some(["#0a0410", "#4a1f78", "#9a45e0", "#ff4b9c", "#ffd84a", "#ff3030"]) },
    Tube { name: "Seraph", group: "vivid", colors: Some(["#060824", "#0f4d63", "#2fb3a0", "#f6f1cf", "#ff6a4d", "#ff3d5e"]) },
    Tube { name: "Grove", group: "vivid", colors: Some(["#050805", "#1f4a24", "#5da646", "#dcf5c2", "#8ea8ff", "#ff9d3a"]) },
    Tube { name: "Signal", group: "vivid", colors: Some(["#0a0502", "#6e1c10", "#e0521c", "#ffc65e", "#3fe0c8", "#ff2d2d"]) },
    Tube { name: "Graphite", group: "quiet", colors: Some(["#0a0a0b", "#2a2b2e", "#85878c", "#dcdde0", "#8fb4d9", "#e5786d"]) },
    Tube { name: "Ash", group: "quiet", colors: Some(["#0b0a09", "#2d2a27", "#8c857c", "#e0dad0", "#d9a066", "#e0705f"]) },
    Tube { name: "Moss", group: "quiet", colors: Some(["#090b0a", "#262c28", "#7f8a82", "#d5ddd6", "#9cc48a", "#e07a68"]) },
    Tube { name: "Plum", group: "quiet", colors: Some(["#0b0a0d", "#2b2830", "#88828f", "#ddd8e2", "#b9a0e0", "#e5768a"]) },
    Tube { name: "Onyx", group: "quiet", colors: Some(["#050505", "#262626", "#808080", "#d6d6d6", "#f4f4f4", "#d96c6c"]) },
    Tube { name: "Mocha", group: "known", colors: Some(["#11111b", "#313244", "#9399b2", "#cdd6f4", "#cba6f7", "#f38ba8"]) },
    Tube { name: "Gruvbox", group: "known", colors: Some(["#1d2021", "#3c3836", "#a89984", "#ebdbb2", "#fabd2f", "#fb4934"]) },
    Tube { name: "Rose Pine", group: "known", colors: Some(["#191724", "#403d52", "#908caa", "#e0def4", "#ebbcba", "#eb6f92"]) },
    Tube { name: "One Dark", group: "known", colors: Some(["#1e2127", "#3e4451", "#8b93a2", "#d7dae0", "#61afef", "#e06c75"]) },
    Tube { name: "Everforest", group: "known", colors: Some(["#232a2e", "#475258", "#9da9a0", "#d3c6aa", "#a7c080", "#e67e80"]) },
    Tube { name: "Nord", group: "known", colors: Some(["#242933", "#434c5e", "#98a2b5", "#e5e9f0", "#88c0d0", "#bf616a"]) },
];

/// An effect that can be made weaker or stronger, in percent: 0 is none, 100 is how it is meant.
pub struct Effect {
    pub name: &'static str,
    pub title: &'static str,
    pub detail: &'static str,
    pub most: u32,
}

const fn effect(name: &'static str, title: &'static str, detail: &'static str, most: u32) -> Effect {
    Effect { name, title, detail, most }
}

pub const PANEL_EFFECTS: &[Effect] = &[
    effect("crt", "CRT", "Lines and colours of an old screen", 200),
    effect("glow", "Light", "Around what shines", 200),
    effect("motion", "Motion", "Grain, waves and streams. Costs the most", 200),
    effect("depth", "Depth", "Panels turn to the pointer", 200),
    effect("bend", "Bend", "Panels bend when they move", 200),
    effect("trails", "Trails", "Panels leave light behind when they move", 200),
    effect("glitches", "Glitch", "A fault now and then, and when a panel opens", 200),
];

pub const WALL_EFFECTS: &[Effect] = &[
    effect("wall_crt", "CRT", "Lines and dark corners of an old screen", 200),
    effect("parallax", "Parallax", "Near things follow the pointer more", 200),
    effect("breaks", "Glitch", "Lines tear the edges of single things", 200),
    effect("vision", "Vision", "Frames around the things on the picture", 100),
];

/// What is remembered of the look between sessions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub tube: usize,
    pub effects: bool,
    pub crt: u32,
    pub glow: u32,
    pub motion: u32,
    pub depth: u32,
    pub bend: u32,
    pub trails: u32,
    pub glitches: u32,
    pub wall_crt: u32,
    pub parallax: u32,
    pub breaks: u32,
    pub vision: u32,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            tube: 0,
            effects: true,
            crt: 100,
            glow: 100,
            motion: 100,
            depth: 100,
            bend: 100,
            trails: 100,
            glitches: 100,
            wall_crt: 100,
            parallax: 100,
            breaks: 100,
            vision: 100,
        }
    }
}

impl Saved {
    /// Before there were strengths, an effect was on or off, and some were one for the panels and
    /// the wallpaper.
    fn read(mut value: serde_json::Value) -> Self {
        if let Some(map) = value.as_object_mut() {
            for (old, new) in [("crt", "wall_crt"), ("trails", "bend")] {
                if !map.contains_key(new)
                    && let Some(was) = map.get(old).filter(|v| v.is_boolean()).cloned()
                {
                    map.insert(new.into(), was);
                }
            }
            for (name, value) in map.iter_mut() {
                if name != "effects"
                    && let Some(on) = value.as_bool()
                {
                    *value = if on { 100 } else { 0 }.into();
                }
            }
        }
        serde_json::from_value(value).unwrap_or_default()
    }

    fn strength(&mut self, name: &str) -> Option<&mut u32> {
        Some(match name {
            "crt" => &mut self.crt,
            "glow" => &mut self.glow,
            "motion" => &mut self.motion,
            "depth" => &mut self.depth,
            "bend" => &mut self.bend,
            "trails" => &mut self.trails,
            "glitches" => &mut self.glitches,
            "wall_crt" => &mut self.wall_crt,
            "parallax" => &mut self.parallax,
            "breaks" => &mut self.breaks,
            "vision" => &mut self.vision,
            _ => return None,
        })
    }
}

/// The scheme file that the services make from the wallpaper.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Scheme {
    #[serde(default)]
    pub tube: Option<Vec<String>>,
    #[serde(default)]
    pub colours: std::collections::HashMap<String, String>,
    /// The wallpaper the scheme was made from, and the boxes of the things on it.
    #[serde(default)]
    pub picture: Option<PictureInfo>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PictureInfo {
    #[serde(default)]
    pub size: [u32; 2],
    /// Left, top, width and height, from 0 to 1, the most notable first.
    #[serde(default)]
    pub regions: Vec<[f64; 4]>,
}

/// The colours of the picture and the switches of its faults.
pub struct Theme {
    pub saved: Saved,
    pub scheme: Scheme,
    pub surface: Color,
    pub low: Color,
    pub text_dim: Color,
    pub text: Color,
    pub accent: Color,
    pub error: Color,
}

pub const DOT: f32 = 2.0;
pub const RADIUS: f32 = 8.0;
pub const CORNER: f32 = 14.0;
pub const LETTERS: f32 = 16.0;
pub const BAR_WIDTH: f32 = 72.0;
/// Where the islands of the bar end: ten pixels of room and the island.
pub const BAR_REACH: f32 = 62.0;
pub const STATUS_HEIGHT: f32 = 44.0;

impl Theme {
    pub fn load() -> Self {
        let saved = read_state::<serde_json::Value>("look.json").map(Saved::read).unwrap_or_default();
        let mut theme = Self {
            saved,
            scheme: Scheme::default(),
            surface: [0.0; 4],
            low: [0.0; 4],
            text_dim: [0.0; 4],
            text: [0.0; 4],
            accent: [0.0; 4],
            error: [0.0; 4],
        };
        theme.apply();
        theme
    }

    pub fn read_scheme(&mut self, path: Option<&str>) {
        self.scheme = path
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        self.apply();
    }

    pub fn tube(&self) -> &'static Tube {
        &TUBES[self.saved.tube.min(TUBES.len() - 1)]
    }

    pub fn colors(&self) -> [Color; 6] {
        if let Some(colors) = self.tube().colors {
            return colors.map(hex);
        }
        if let Some(own) = &self.scheme.tube
            && own.len() == 6
        {
            return std::array::from_fn(|i| hex(&own[i]));
        }
        // A palette of another program has no colours for the tube.
        let role = |name: &str, fallback: &str| {
            self.scheme
                .colours
                .get(name)
                .map_or_else(|| hex(fallback), |c| hex(c))
        };
        let primary = role("primary", "#f9b7a5");
        let surface = role("surface", "#130d0b");
        [
            surface,
            mix(surface, primary, 0.3),
            mix(surface, primary, 0.62),
            role("onSurface", "#f9e0da"),
            role("tertiary", "#ffce74"),
            role("error", "#fa746f"),
        ]
    }

    pub fn apply(&mut self) {
        let [surface, low, text_dim, text, accent, error] = self.colors();
        self.surface = surface;
        self.low = low;
        self.text_dim = text_dim;
        self.text = text;
        self.accent = accent;
        self.error = error;
    }

    pub fn pick(&mut self, index: usize) {
        if index < TUBES.len() && index != self.saved.tube {
            self.saved.tube = index;
            self.apply();
            write_state("look.json", &self.saved);
        }
    }

    /// Turns all the effects on or off. How strong each of them is stays.
    pub fn toggle(&mut self) {
        self.saved.effects = !self.saved.effects;
        write_state("look.json", &self.saved);
    }

    /// Makes one effect weaker or stronger.
    pub fn strengthen(&mut self, name: &str, percent: u32) {
        let most = PANEL_EFFECTS.iter().chain(WALL_EFFECTS).find(|e| e.name == name).map_or(100, |e| e.most);
        let percent = percent.min(most);
        if let Some(strength) = self.saved.strength(name)
            && *strength != percent
        {
            *strength = percent;
            write_state("look.json", &self.saved);
        }
    }

    /// What was chosen of one effect, even while all of them are off.
    pub fn chosen(&self, name: &str) -> u32 {
        self.saved.clone().strength(name).map_or(0, |s| *s)
    }

    pub fn edge(&self) -> Color {
        mix(self.surface, self.text_dim, 0.45)
    }

    pub fn field(&self) -> Color {
        mix(self.surface, self.low, 0.45)
    }

    pub fn hover(&self) -> Color {
        self.low
    }

    pub fn pick_color(&self) -> Color {
        mix(self.surface, self.text_dim, 0.6)
    }

    pub fn dull(&self) -> Color {
        mix(self.text_dim, self.text, 0.3)
    }

    /// How strong the light, the oil film and the grain are: a grey palette stays grey and calm.
    pub fn mood(&self) -> f32 {
        let m = self.text_dim;
        (0.3 + 2.1 * (m[0].max(m[1]).max(m[2]) - m[0].min(m[1]).min(m[2]))).min(1.0)
    }

    pub fn film(&self) -> f32 {
        let l = self.low;
        (0.15 + 5.0 * (l[0].max(l[1]).max(l[2]) - l[0].min(l[1]).min(l[2]))).min(1.0)
    }

    /// How strong an effect is now; 1 is how it is meant.
    fn now(&self, percent: u32) -> f32 {
        if self.saved.effects { percent.min(200) as f32 / 100.0 } else { 0.0 }
    }

    pub fn crt(&self) -> f32 {
        self.now(self.saved.crt)
    }

    pub fn glow(&self) -> f32 {
        self.now(self.saved.glow)
    }

    pub fn motion(&self) -> f32 {
        self.now(self.saved.motion)
    }

    pub fn depth(&self) -> f32 {
        self.now(self.saved.depth)
    }

    pub fn bend(&self) -> f32 {
        self.now(self.saved.bend)
    }

    pub fn trails(&self) -> f32 {
        self.now(self.saved.trails)
    }

    pub fn glitches(&self) -> f32 {
        self.now(self.saved.glitches)
    }

    pub fn wall_crt(&self) -> f32 {
        self.now(self.saved.wall_crt)
    }

    pub fn parallax(&self) -> f32 {
        self.now(self.saved.parallax)
    }

    pub fn breaks(&self) -> f32 {
        self.now(self.saved.breaks)
    }

    pub fn vision(&self) -> f32 {
        self.now(self.saved.vision)
    }
}

/// `$XDG_STATE_HOME/chili-shell`.
pub fn state_dir() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("chili-shell")
}

/// Reads a state file; the first time it is taken over from the QML shell.
pub fn read_state<T: for<'a> Deserialize<'a>>(name: &str) -> Option<T> {
    let path = state_dir().join(name);
    let text = std::fs::read_to_string(&path).ok().or_else(|| {
        let old = quickshell_state(name)?;
        let text = std::fs::read_to_string(old).ok()?;
        let _ = std::fs::create_dir_all(state_dir());
        let _ = std::fs::write(&path, &text);
        Some(text)
    })?;
    serde_json::from_str(&text).ok()
}

pub fn write_state<T: Serialize>(name: &str, data: &T) {
    let dir = state_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(text) = serde_json::to_string_pretty(data) {
        let temp = dir.join(format!(".{name}.new"));
        if std::fs::write(&temp, text).is_ok() {
            let _ = std::fs::rename(temp, dir.join(name));
        }
    }
}

/// The newest copy of a state file in Quickshell's folders.
fn quickshell_state(name: &str) -> Option<PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?
        .join("quickshell/by-shell");
    std::fs::read_dir(base)
        .ok()?
        .flatten()
        .map(|e| e.path().join(name))
        .filter(|p| p.exists())
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_of_an_older_look_become_strengths() {
        let saved = Saved::read(serde_json::json!({ "tube": 3, "effects": true, "crt": false, "glitches": true, "trails": false }));
        assert_eq!((saved.tube, saved.effects), (3, true));
        assert_eq!((saved.crt, saved.wall_crt), (0, 0));
        assert_eq!((saved.glitches, saved.breaks), (100, 100));
        assert_eq!((saved.trails, saved.bend, saved.depth), (0, 0, 100));
        let again = Saved::read(serde_json::to_value(Saved { crt: 40, ..Saved::default() }).unwrap());
        assert_eq!((again.crt, again.wall_crt), (40, 100));
    }
}
