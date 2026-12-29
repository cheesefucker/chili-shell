//! The place of a plan on a map: where it is, and the streets around it in the colours of the shell.
//! Both come from OpenStreetMap, and only when somebody looks at the plan.

use std::{
    collections::HashSet,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

use anyhow::{Context, Result, ensure};
use serde_json::Value;

use super::{icons::Picture, web};
use crate::{
    shell::{Message, Shell},
    ui::theme::{Color, mix},
};

const TILE: i64 = 256;
pub const ZOOMS: [u8; 2] = [3, 18];
/// What the servers want to know of a program.
const NAME: &str = "desktop-calendar/1.0";
/// A street does not move often.
const FRESH: Duration = Duration::from_secs(30 * 24 * 60 * 60);
const OLD: Duration = Duration::from_secs(120 * 24 * 60 * 60);
/// Without the net it is tried again after this time.
const AGAIN: Duration = Duration::from_secs(30);
/// Nobody asks the search more often than once a second.
const PAUSE: Duration = Duration::from_millis(1100);
/// The size of a street in the search: what is larger is not where the event is.
const STREET: i64 = 26;

/// A map as it is wanted.
#[derive(Debug, Clone, PartialEq)]
pub struct Want {
    pub point: [i32; 2],
    pub zoom: u8,
    pub size: [u32; 2],
    /// The ground and the ink.
    pub tones: [Color; 2],
}

#[derive(Default)]
pub struct Maps {
    /// The one that is seen, and what it was made for.
    shown: Option<(Want, chili_gfx::TextureId)>,
    loading: Option<Want>,
    lost: Option<Instant>,
    /// The places that nobody knows, and the one that is looked for.
    unknown: HashSet<String>,
    looking: Option<String>,
}

pub enum Seen {
    /// It may be of another size or nearness while the right one comes.
    Here(chili_gfx::TextureId),
    Coming,
    Lost,
}

impl Maps {
    /// A map came; returns the one that is not needed any more.
    pub fn arrived(&mut self, want: Want, texture: Option<chili_gfx::TextureId>) -> Option<chili_gfx::TextureId> {
        self.loading = None;
        self.lost = texture.is_none().then(Instant::now);
        let texture = texture?;
        self.shown.replace((want, texture)).map(|(_, old)| old)
    }

    pub fn unknown(&self, place: &str) -> bool {
        self.unknown.contains(place)
    }
}

/// The map if it is here. If not, it is fetched, and the parts are drawn again.
pub fn see(shell: &Shell, want: Want) -> Seen {
    let mut maps = shell.maps.borrow_mut();
    let near = maps.shown.as_ref().filter(|(w, _)| w.point == want.point).map(|(w, t)| (*w == want, *t));
    if let Some((true, texture)) = near {
        return Seen::Here(texture);
    }
    let rests = maps.lost.is_some_and(|at| at.elapsed() < AGAIN);
    if maps.loading.is_none() && !rests {
        maps.loading = Some(want.clone());
        let post = shell.post();
        std::thread::spawn(move || {
            let picture = compose(&want).map_err(|error| log::warn!("no map: {error:#}")).ok();
            post(Message::Map(want, picture));
        });
    }
    match near {
        Some((_, texture)) => Seen::Here(texture),
        None if rests => Seen::Lost,
        None => Seen::Coming,
    }
}

/// Looks for the place of a plan, once.
pub fn look(shell: &Shell, id: &str, place: &str) {
    let mut maps = shell.maps.borrow_mut();
    if maps.looking.is_some() || maps.unknown.contains(place) {
        return;
    }
    maps.looking = Some(place.to_owned());
    let (id, place, post) = (id.to_owned(), place.to_owned(), shell.post());
    std::thread::spawn(move || {
        let point = find(&place).unwrap_or_else(|error| {
            log::warn!("the place is not found: {error:#}");
            None
        });
        post(Message::Place(id, place, point));
    });
}

/// The place was found, or not. It may have been written anew since then.
pub fn placed(shell: &mut Shell, id: &str, place: String, point: Option<[i32; 2]>) {
    shell.maps.get_mut().looking = None;
    match point {
        Some(_) => {
            let agenda = shell.agenda.get_mut();
            if agenda.plans.get(id).is_some_and(|p| p.place == place && p.point.is_none()) {
                agenda.plan(|plans| plans.change(id, |plan| plan.point = point));
                shell.tell_plans();
            }
        }
        None => {
            shell.maps.get_mut().unknown.insert(place);
        }
    }
}

/// The page of the map, for the browser.
pub fn page([north, east]: [i32; 2]) -> String {
    let [north, east] = [f64::from(north) / 1e5, f64::from(east) / 1e5];
    format!("https://www.openstreetmap.org/?mlat={north:.5}&mlon={east:.5}#map=17/{north:.5}/{east:.5}")
}

fn coded(text: &str) -> String {
    text.bytes().fold(String::new(), |mut all, b| {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            all.push(b as char);
        } else {
            let _ = write!(all, "%{b:02X}");
        }
        all
    })
}

/// `O.` or `J.R.`, but not the number of a house.
fn initial(word: &str) -> bool {
    word.ends_with('.') && word.split_terminator('.').all(|part| part.chars().count() == 1 && part.chars().all(char::is_alphabetic))
}

fn full(part: &str) -> String {
    part.split(' ').filter(|word| !initial(word)).collect::<Vec<_>>().join(" ")
}

fn parts(place: &str) -> Vec<String> {
    let clean: String = place.chars().map(|c| if "«»\"“”„()".contains(c) { ' ' } else { c }).collect();
    clean.split([',', ';']).map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|p| !p.is_empty()).collect()
}

/// The name of the house, if more is said than that.
fn name(place: &str) -> Option<String> {
    let parts = parts(place);
    let name = full(parts.first()?);
    (parts.len() > 1 && name.chars().filter(|c| c.is_alphabetic()).count() > 3).then_some(name)
}

/// What to look for: all of it, then without initials, which the map writes out, and then without the names of the house, which it may not know.
fn questions(place: &str) -> Vec<String> {
    let parts = parts(place);
    let mut all = Vec::new();
    for from in 0..parts.len().min(4) {
        if from == 0 || parts.len() - from >= 2 {
            all.push(parts[from..].join(", "));
        }
        if from == 0 {
            let full = parts.iter().map(|part| full(part)).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(", ");
            if !full.is_empty() && full != all[0] {
                all.push(full);
            }
        }
    }
    all
}

fn find(place: &str) -> Result<Option<[i32; 2]>> {
    let mut all: Vec<_> = questions(place).into_iter().map(|question| (question, None)).collect();
    // The words behind the name may be wrong. Alone it is only looked for in the own country, since others have such a house too.
    if let (Some(name), Some(country)) = (name(place), super::cities::country()) {
        all.push((name, Some(country)));
    }
    for (i, (question, country)) in all.into_iter().enumerate() {
        if i > 0 {
            std::thread::sleep(PAUSE);
        }
        let near = country.map(|country| format!("&countrycodes={country}")).unwrap_or_default();
        let url = format!("url = \"https://nominatim.openstreetmap.org/search?format=jsonv2&limit=1{near}&q={}\"\n", coded(&question));
        let answer = web::quiet(&["-A", NAME, "--max-time", "20", "--max-filesize", "1000000"], &url)?;
        if let Some(point) = point_of(&serde_json::from_slice(&answer)?, i > 0) {
            return Ok(Some(point));
        }
    }
    Ok(None)
}

/// Where the first answer is. A part of the words may only lead to a street or a house, not to a whole city.
fn point_of(answer: &Value, part: bool) -> Option<[i32; 2]> {
    let first = answer.get(0)?;
    if part && first["place_rank"].as_i64()? < STREET {
        return None;
    }
    let degrees = |key: &str| Some((first[key].as_str()?.parse::<f64>().ok()? * 1e5).round() as i32);
    Some([degrees("lat")?, degrees("lon")?])
}

/// Where a point is on the map of the whole world, in pixels.
fn spot([north, east]: [i32; 2], zoom: u8) -> [f64; 2] {
    let whole = (TILE << zoom) as f64;
    let turn = (f64::from(north) / 1e5).to_radians();
    let across = (f64::from(east) / 1e5 + 180.0) / 360.0;
    [across * whole, (1.0 - turn.tan().asinh() / std::f64::consts::PI) / 2.0 * whole]
}

fn shelf() -> PathBuf {
    let dir = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".cache")));
    dir.unwrap_or_else(|| PathBuf::from("/tmp")).join("chili-shell/tiles")
}

fn age(path: &Path) -> Option<Duration> {
    let changed = fs::metadata(path).ok()?.modified().ok()?;
    Some(SystemTime::now().duration_since(changed).unwrap_or_default())
}

fn compose(want: &Want) -> Result<Picture> {
    let [wide, tall] = want.size.map(i64::from);
    let [x, y] = spot(want.point, want.zoom);
    let [left, top] = [x.round() as i64 - wide / 2, y.round() as i64 - tall / 2];
    let count = 1_i64 << want.zoom;
    let shelf = shelf();
    fs::create_dir_all(&shelf)?;
    let mut tiles = Vec::new();
    for row in top.div_euclid(TILE)..=(top + tall - 1).div_euclid(TILE) {
        for column in left.div_euclid(TILE)..=(left + wide - 1).div_euclid(TILE) {
            if (0..count).contains(&row) {
                let name = format!("{}-{}-{row}", want.zoom, column.rem_euclid(count));
                tiles.push((column, row, shelf.join(format!("{name}.png")), name));
            }
        }
    }
    let mut options = String::new();
    for (.., path, name) in &tiles {
        if age(path).is_none_or(|age| age > FRESH) {
            let url = name.replace('-', "/");
            let part = path.with_extension("part");
            let _ = write!(options, "url = \"https://tile.openstreetmap.org/{url}.png\"\noutput = \"{}\"\n", part.display());
        }
    }
    if !options.is_empty() {
        let got = web::quiet(&["-A", NAME, "--max-time", "40"], &options);
        for (.., path, _) in &tiles {
            let part = path.with_extension("part");
            if part.exists() {
                // One that broke off is no picture.
                if image::open_png(&part) { fs::rename(&part, path)? } else { fs::remove_file(&part)? }
            }
        }
        // An old street is better than none.
        if tiles.iter().any(|(.., path, _)| !path.exists()) {
            got?;
        }
        sweep(&shelf);
    }
    let mut lights = vec![1.0_f32; (wide * tall) as usize];
    for (column, row, path, _) in &tiles {
        let tile = image::open(path)?;
        for (dx, dy, pixel) in tile.enumerate_pixels() {
            let [x, y] = [column * TILE + i64::from(dx) - left, row * TILE + i64::from(dy) - top];
            if (0..wide).contains(&x) && (0..tall).contains(&y) {
                let [r, g, b] = pixel.0.map(f32::from);
                lights[(y * wide + x) as usize] = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
            }
        }
    }
    Ok(Picture { width: want.size[0], height: want.size[1], pixels: toned(&lights, want.tones) })
}

/// Dark on light becomes light on dark, or the other way, as the colours of the shell are.
fn toned(lights: &[f32], [ground, ink]: [Color; 2]) -> Vec<u8> {
    lights
        .iter()
        .flat_map(|light| {
            let [r, g, b, _] = mix(ground, ink, ((1.0 - light) * 1.25).clamp(0.0, 1.0));
            [b, g, r, 1.0].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
        })
        .collect()
}

/// What nobody has looked at for long goes.
fn sweep(shelf: &Path) {
    for file in fs::read_dir(shelf).into_iter().flatten().flatten().map(|f| f.path()) {
        if age(&file).is_some_and(|age| age > OLD) {
            let _ = fs::remove_file(file);
        }
    }
}

mod image {
    use super::{Context, Path, Result, ensure};

    pub fn open(path: &Path) -> Result<::image::RgbImage> {
        let tile = ::image::ImageReader::open(path)?.with_guessed_format()?.decode().with_context(|| path.display().to_string())?;
        ensure!(tile.width() <= 512 && tile.height() <= 512, "the tile is too large");
        Ok(tile.to_rgb8())
    }

    pub fn open_png(path: &Path) -> bool {
        open(path).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_are_left_out_at_the_second_try() {
        assert_eq!(questions("SANATORIO O. MAGURNO"), ["SANATORIO O. MAGURNO", "SANATORIO MAGURNO"]);
        assert_eq!(questions("Hall J.R. Smith, Main st. 5"), ["Hall J.R. Smith, Main st. 5", "Hall Smith, Main st. 5"]);
        assert_eq!(name("Sanatorio O. Magurno, Castro Vidal, Guzman").as_deref(), Some("Sanatorio Magurno"));
        assert_eq!((name("Moscow"), name("12, Main street")), (None, None));
        assert_eq!(questions("O."), ["O."]);
        assert_eq!(questions("Main street 5."), ["Main street 5."]);
    }

    #[test]
    fn a_point_has_its_place_on_the_map() {
        assert_eq!(spot([0, 0], 0), [128.0, 128.0]);
        // The Palace Square, by the formula with the logarithm: 38286.86, 19053.82.
        let [x, y] = spot([5_993_900, 3_031_600], 16);
        assert_eq!([(x / 256.0) as i64, (y / 256.0) as i64], [38286, 19053]);
    }

    #[test]
    fn a_place_is_asked_for_with_less_and_less_words() {
        assert_eq!(questions("Клуб «Космонавт», Санкт-Петербург, ул. Бронницкая, 24"), [
            "Клуб Космонавт, Санкт-Петербург, ул. Бронницкая, 24",
            "Санкт-Петербург, ул. Бронницкая, 24",
            "ул. Бронницкая, 24",
        ]);
        assert_eq!(questions("Moscow"), ["Moscow"]);
        assert!(questions(" ,").is_empty());
        assert_eq!(coded("a б"), "a%20%D0%B1");
    }

    #[test]
    fn a_part_of_the_words_does_not_lead_to_a_city() {
        let answer = serde_json::json!([{ "lat": "59.91", "lon": "30.32", "place_rank": 16 }]);
        assert_eq!(point_of(&answer, false), Some([5_991_000, 3_032_000]));
        assert_eq!(point_of(&answer, true), None);
        assert_eq!(point_of(&serde_json::json!([]), false), None);
    }
}
