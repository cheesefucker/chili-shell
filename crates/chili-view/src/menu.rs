//! The choices over the picture: how the screen is seen. A choice is told to the shell, which begins
//! the video anew with it.

use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache};

const WIDE: i32 = 620;
const LINE: i32 = 54;
const TOP: i32 = 64;
const FIRST: i32 = 170;
const CELL: i32 = 140;
const HIGH: i32 = 42;

const BACK: [u8; 4] = [20, 20, 20, 235];
const WHITE: [u8; 4] = [255; 4];
const DARK: [u8; 4] = [20, 20, 20, 255];
const DULL: [u8; 4] = [154, 154, 154, 255];

struct Row {
    title: &'static str,
    key: &'static str,
    choices: [(&'static str, &'static str); 3],
}

const ROWS: [Row; 4] = [
    Row { title: "Frames", key: "--frames", choices: [("30", "30"), ("60", "60"), ("120", "120")] },
    Row { title: "Quality", key: "--quality", choices: [("low", "Low"), ("medium", "Medium"), ("high", "High")] },
    Row { title: "Sound", key: "--sound", choices: [("here", "Here"), ("there", "There"), ("both", "Both")] },
    Row { title: "Screen", key: "--screen", choices: [("same", "Same"), ("second", "Second"), ("only", "Only")] },
];

pub const SIZE: [i32; 2] = [WIDE, TOP + LINE * ROWS.len() as i32 + 46];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
}

pub struct Menu {
    title: String,
    row: usize,
    at: [usize; 4],
    chosen: [usize; 4],
    /// Loaded when it is opened for the first time.
    fonts: Option<(FontSystem, SwashCache)>,
}

impl Menu {
    /// `chosen` is how it is now, in the order of the rows.
    pub fn new(name: &str, chosen: &str) -> Self {
        let mut words = chosen.split_whitespace();
        // What is not among the choices is none of them.
        let at = ROWS.each_ref().map(|row| words.next().and_then(|word| row.choices.iter().position(|c| c.0 == word)).unwrap_or(usize::MAX));
        Self { title: format!("Screen of {name}"), row: 0, at, chosen: at, fonts: None }
    }

    pub fn open(&mut self) {
        (self.row, self.at) = (0, self.chosen);
    }

    pub fn key(&mut self, key: Key) {
        let at = &mut self.at[self.row];
        match key {
            Key::Up => self.row = (self.row + ROWS.len() - 1) % ROWS.len(),
            Key::Down => self.row = (self.row + 1) % ROWS.len(),
            Key::Left => *at = if *at > 2 { 0 } else { at.saturating_sub(1) },
            Key::Right => *at = if *at > 2 { 0 } else { (*at + 1).min(2) },
        }
    }

    /// Whether there is a choice at this point, which is taken then.
    pub fn press(&mut self, at: [f64; 2]) -> bool {
        for (i, row) in ROWS.iter().enumerate() {
            for k in 0..row.choices.len() {
                let [x, y] = Self::cell(i, k);
                if (f64::from(x)..f64::from(x + CELL)).contains(&at[0]) && (f64::from(y)..f64::from(y + HIGH)).contains(&at[1]) {
                    (self.row, self.at[i]) = (i, k);
                    return true;
                }
            }
        }
        false
    }

    /// The words for the shell, if something else is wanted than there is.
    pub fn wanted(&self) -> Option<Vec<&'static str>> {
        let new = ROWS.iter().zip(self.at.iter().zip(self.chosen)).filter(|(_, (at, old))| **at != *old);
        let words: Vec<&str> = new.filter_map(|(row, (at, _))| Some([row.key, row.choices.get(*at)?.0])).flatten().collect();
        (!words.is_empty()).then_some(words)
    }

    fn cell(row: usize, choice: usize) -> [i32; 2] {
        [FIRST + choice as i32 * (CELL + 6), TOP + row as i32 * LINE]
    }

    /// Rows of blue, green, red and alpha, multiplied by it.
    pub fn draw(&mut self) -> Vec<u8> {
        let fonts = self.fonts.take().unwrap_or_else(|| (FontSystem::new(), SwashCache::new()));
        let mut sheet = Sheet { pixels: BACK.repeat((SIZE[0] * SIZE[1]) as usize), fonts };
        sheet.words(&self.title, [24, 14, WIDE - 48, 34], 21.0, WHITE, false);
        for (i, row) in ROWS.iter().enumerate() {
            let here = i == self.row;
            sheet.words(row.title, [24, Self::cell(i, 0)[1], FIRST - 30, HIGH], 18.0, if here { WHITE } else { DULL }, false);
            for (k, (_, title)) in row.choices.iter().enumerate() {
                let [x, y] = Self::cell(i, k);
                let on = self.at[i] == k;
                let back = if on {
                    WHITE
                } else if here {
                    [74, 74, 74, 255]
                } else {
                    [48, 48, 48, 255]
                };
                sheet.fill([x, y, CELL, HIGH], back);
                sheet.words(title, [x, y, CELL, HIGH], 17.0, if on { DARK } else { WHITE }, true);
            }
        }
        sheet.words("Here is this computer, There the other one. Enter takes it, Esc does not", [24, SIZE[1] - 38, WIDE - 48, 26], 14.0, DULL, false);
        self.fonts = Some(sheet.fonts);
        for pixel in sheet.pixels.as_chunks_mut::<4>().0 {
            let [r, g, b, a] = *pixel;
            let part = |c: u8| (u16::from(c) * u16::from(a) / 255) as u8;
            *pixel = [part(b), part(g), part(r), a];
        }
        sheet.pixels
    }
}

struct Sheet {
    pixels: Vec<u8>,
    fonts: (FontSystem, SwashCache),
}

impl Sheet {
    fn fill(&mut self, [x, y, w, h]: [i32; 4], color: [u8; 4]) {
        for row in y..y + h {
            let from = (row * SIZE[0] + x) as usize * 4;
            self.pixels[from..from + w as usize * 4].as_chunks_mut::<4>().0.fill(color);
        }
    }

    fn words(&mut self, text: &str, [x, y, w, h]: [i32; 4], size: f32, color: [u8; 4], middle: bool) {
        let (fonts, cache) = &mut self.fonts;
        let high = size * 1.3;
        let mut buffer = Buffer::new(fonts, Metrics::new(size, high));
        buffer.set_size(None, None);
        buffer.set_text(text, &Attrs::new().family(Family::SansSerif), Shaping::Advanced, None);
        buffer.shape_until_scroll(fonts, false);
        let wide = buffer.layout_runs().map(|run| run.line_w).fold(0.0, f32::max);
        let left = if middle { x + ((w as f32 - wide) / 2.0) as i32 } else { x };
        let top = y + ((h as f32 - high) / 2.0) as i32;
        let pixels = &mut self.pixels;
        buffer.draw(fonts, cache, Color::rgba(color[0], color[1], color[2], 255), |px, py, pw, ph, ink| {
            for (i, j) in (0..ph as i32).flat_map(|j| (0..pw as i32).map(move |i| (i, j))) {
                let at = [left + px + i, top + py + j];
                if !(x..x + w).contains(&at[0]) || !(y..y + h).contains(&at[1]) {
                    continue;
                }
                let part = u16::from(ink.a());
                let pixel = &mut pixels[(at[1] * SIZE[0] + at[0]) as usize * 4..][..4];
                for (own, new) in pixel.iter_mut().zip([ink.r(), ink.g(), ink.b(), 255]) {
                    *own = ((u16::from(new) * part + u16::from(*own) * (255 - part)) / 255) as u8;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_new_is_told() {
        let mut menu = Menu::new("one", "60 medium both same");
        assert_eq!(menu.wanted(), None);
        menu.key(Key::Right);
        menu.key(Key::Right);
        menu.key(Key::Up);
        menu.key(Key::Right);
        assert_eq!(menu.wanted().unwrap(), ["--frames", "120", "--screen", "second"]);
        menu.open();
        assert_eq!(menu.wanted(), None);
        let [x, y] = Menu::cell(1, 0).map(f64::from);
        assert!(menu.press([x + 1.0, y + 1.0]));
        assert!(!menu.press([1.0, 1.0]));
        assert_eq!(menu.wanted().unwrap(), ["--quality", "low"]);
    }
}
