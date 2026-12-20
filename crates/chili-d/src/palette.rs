//! Makes the Material 3 palette from the wallpaper.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex, PoisonError},
    thread,
};

use anyhow::{Context, Result};
use image::{DynamicImage, ImageReader, imageops::FilterType};
use material_colors::{
    color::Rgb,
    dynamic_color::{SpecVersion, Variant},
    hct::Hct,
    image::extract_color,
    scheme::Scheme,
    theme::ThemeBuilder,
};
use serde_json::{Map, Value, json};

use crate::{
    config::{Mode, Style, Theme},
    hub::Hub,
    regions, wallpaper,
};

/// Enough to find the main colours.
const SAMPLE: u32 = 128;

/// Brings the palette in line with the wallpaper and the config, in the background.
pub fn refresh(hub: &Arc<Hub>) {
    let hub = hub.clone();
    thread::spawn(move || {
        // Changes are handled one after another, and the same work is not done twice.
        static LAST: Mutex<Option<(String, Theme)>> = Mutex::new(None);
        let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
        let theme = hub.config().theme;
        if !theme.scheme.is_empty() {
            hub.set_scheme(Some(theme.scheme.into()));
            return;
        }
        let Some(image) = hub.state().wallpaper else {
            return;
        };
        let wanted = (image.clone(), theme.clone());
        if last.as_ref() == Some(&wanted) {
            return;
        }
        *last = Some(wanted);
        match generate(Path::new(&image), &theme) {
            Ok((path, changed)) => {
                hub.set_scheme(Some(path.clone()));
                if changed {
                    run_hook(&theme.hook, &path);
                }
            }
            Err(error) => log::error!("no palette from {image}: {error:#}"),
        }
    });
}

/// Writes the palette and tells whether it is a new one.
fn generate(image: &Path, theme: &Theme) -> Result<(PathBuf, bool)> {
    let picture = ImageReader::open(image)?
        .with_guessed_format()?
        .decode()
        .context("cannot read the image")?;
    let text = serde_json::to_string_pretty(&palette(&picture, theme))?;
    let dir = wallpaper::state_dir()?;
    let path = dir.join("scheme.json");
    if fs::read_to_string(&path).is_ok_and(|old| old == text) {
        return Ok((path, false));
    }
    fs::create_dir_all(&dir)?;
    // A reader never sees a half-written file.
    let draft = dir.join("scheme.json.new");
    fs::write(&draft, text)?;
    fs::rename(&draft, &path)?;
    Ok((path, true))
}

fn palette(picture: &DynamicImage, theme: &Theme) -> Value {
    let pixels: Vec<Rgb> = picture
        .resize(SAMPLE, SAMPLE, FilterType::Triangle)
        .into_rgb8()
        .pixels()
        .map(|pixel| Rgb::new(pixel[0], pixel[1], pixel[2]))
        .collect();
    let variant = match theme.style {
        Style::Calm | Style::Accents => Variant::TonalSpot,
        Style::Vibrant => Variant::Vibrant,
        Style::Expressive => Variant::Expressive,
        Style::Neutral => Variant::Neutral,
        Style::Monochrome => Variant::Monochrome,
    };
    let schemes = ThemeBuilder::with_source(extract_color(&pixels))
        .variant(variant)
        .spec_version(SpecVersion::Spec2025)
        .build()
        .schemes;
    let (scheme, success) = match theme.mode {
        Mode::Dark => (&schemes.dark, "b5ccba"),
        Mode::Light => (&schemes.light, "4f6354"),
    };
    let mut colours = colours(scheme);
    colours.insert("success".into(), success.into());
    json!({ "name": "wallpaper", "mode": theme.mode, "colours": colours, "tube": tube(&pixels, theme.style),
        "picture": { "size": [picture.width(), picture.height()], "regions": regions::find(picture) },
    })
}

/// The six colours that the shell draws with: background, low, middle, ink, accent, alarm.
/// The first four are shades of the main hue of the picture. The accent is another hue that
/// stands out in it. The style tells how much of the colour is left.
fn tube(pixels: &[Rgb], style: Style) -> [String; 6] {
    const HUES: usize = 36;
    const STEP: f64 = 360.0 / HUES as f64;
    const RED: f64 = 27.0;

    let mut area = [0.0; HUES];
    let mut vivid = [0.0; HUES];
    let mut amount = [0.0; HUES];
    for pixel in pixels {
        let colour = Hct::new(*pixel);
        let (chroma, tone) = (colour.get_chroma(), colour.get_tone());
        // The hue of greys, of shadows and of highlights is an accident.
        if chroma < 10.0 || !(8.0..96.0).contains(&tone) {
            continue;
        }
        let hue = (colour.get_hue() / STEP) as usize % HUES;
        area[hue] += chroma;
        vivid[hue] += chroma * chroma;
        amount[hue] += 1.0;
    }
    let smooth = |list: &[f64; HUES], hue: usize| {
        list[hue] + 0.6 * (list[(hue + 1) % HUES] + list[(hue + HUES - 1) % HUES])
    };
    let middle = |hue: usize| (hue as f64 + 0.5) * STEP;
    let apart = |a: f64, b: f64| {
        let far = (a - b).abs() % 360.0;
        far.min(360.0 - far)
    };
    let best = |rate: &dyn Fn(usize) -> f64| {
        (0..HUES)
            .max_by(|a, b| rate(*a).total_cmp(&rate(*b)))
            .unwrap_or_default()
    };

    let count = pixels.len().max(1) as f64;
    let main = best(&|hue| smooth(&area, hue));
    // More colourful than the picture itself, unless it is almost grey.
    let share = smooth(&amount, main);
    let chroma = if share / count > 0.02 {
        (smooth(&area, main) / share * 1.7).clamp(16.0, 64.0)
    } else {
        8.0
    };
    let base = middle(main);
    let rate = |hue: usize| {
        smooth(&vivid, hue) * ((apart(middle(hue), base) - 35.0) / 55.0).clamp(0.0, 1.0)
    };
    let other = best(&rate);
    let accent = if rate(other) / count > 1.5 {
        middle(other)
    } else {
        (base + 150.0) % 360.0
    };
    let alarm = if apart(accent, RED) < 30.0 { 75.0 } else { RED };
    let shades = match style {
        Style::Calm => [
            (base, chroma.min(10.0), 4.0),
            (base, chroma.min(36.0), 25.0),
            (base, chroma, 60.0),
            (base, chroma.min(22.0), 94.0),
            (accent, 84.0, 66.0),
            (alarm, 90.0, 62.0),
        ],
        // Black plates, and everything on them is colourful.
        Style::Accents => [
            (base, 1.5, 3.0),
            (base, 6.0, 17.0),
            (base, (chroma * 1.3).clamp(44.0, 72.0), 62.0),
            (base, chroma.min(16.0), 93.0),
            (accent, 96.0, 68.0),
            (alarm, 96.0, 63.0),
        ],
        Style::Vibrant => [
            (base, chroma.min(14.0), 4.0),
            (base, (chroma * 1.4).min(50.0), 27.0),
            (base, (chroma * 1.5).clamp(40.0, 90.0), 62.0),
            (base, chroma.min(30.0), 94.0),
            (accent, 100.0, 68.0),
            (alarm, 100.0, 62.0),
        ],
        // The shadows are of the other hue.
        Style::Expressive => [
            (accent, 10.0, 4.0),
            (accent, 36.0, 25.0),
            (base, chroma.max(40.0), 62.0),
            (base, chroma.min(22.0), 94.0),
            (accent, 90.0, 70.0),
            (alarm, 90.0, 62.0),
        ],
        // Black and grey, only the accent has a colour.
        Style::Neutral => [
            (base, 1.5, 3.0),
            (base, 4.0, 18.0),
            (base, 6.0, 57.0),
            (base, 4.0, 89.0),
            (accent, 42.0, 72.0),
            (alarm, 60.0, 64.0),
        ],
        Style::Monochrome => [
            (base, 0.0, 2.0),
            (base, 0.0, 16.0),
            (base, 0.0, 56.0),
            (base, 0.0, 87.0),
            (base, 0.0, 97.0),
            (alarm, 60.0, 64.0),
        ],
    };
    shades.map(|(hue, chroma, tone)| {
        let colour = Rgb::from(Hct::from(hue, chroma, tone));
        format!("#{:02x}{:02x}{:02x}", colour.red, colour.green, colour.blue)
    })
}

/// The colours under their Material names, as in caelestia's `scheme.json`.
fn colours(scheme: &Scheme) -> Map<String, Value> {
    macro_rules! list {
        ($($field:ident)*) => {
            [$((stringify!($field), scheme.$field)),*]
        };
    }
    list![
        primary on_primary primary_container on_primary_container inverse_primary
        primary_fixed primary_fixed_dim on_primary_fixed on_primary_fixed_variant
        secondary on_secondary secondary_container on_secondary_container
        secondary_fixed secondary_fixed_dim on_secondary_fixed on_secondary_fixed_variant
        tertiary on_tertiary tertiary_container on_tertiary_container
        tertiary_fixed tertiary_fixed_dim on_tertiary_fixed on_tertiary_fixed_variant
        error on_error error_container on_error_container
        surface surface_dim surface_bright surface_tint surface_variant
        surface_container_lowest surface_container_low surface_container
        surface_container_high surface_container_highest
        on_surface on_surface_variant outline outline_variant
        inverse_surface inverse_on_surface background on_background shadow scrim
    ]
    .into_iter()
    .map(|(name, colour)| {
        let hex = format!("{:02x}{:02x}{:02x}", colour.red, colour.green, colour.blue);
        (camel_case(name), hex.into())
    })
    .collect()
}

fn camel_case(name: &str) -> String {
    let mut upper = false;
    name.chars()
        .filter_map(|letter| {
            if letter == '_' {
                upper = true;
                return None;
            }
            let letter = if upper {
                letter.to_ascii_uppercase()
            } else {
                letter
            };
            upper = false;
            Some(letter)
        })
        .collect()
}

/// Lets other programs take the new colours.
fn run_hook(command: &str, scheme: &Path) {
    if command.is_empty() {
        return;
    }
    let result = Command::new("sh")
        .args(["-c", command])
        .env("CHILI_SCHEME", scheme)
        .stdin(Stdio::null())
        .status();
    match result {
        Ok(status) if status.success() => {}
        Ok(status) => log::warn!("theme hook: {status}"),
        Err(error) => log::warn!("theme hook: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use image::{Rgb as Pixel, RgbImage};

    use super::*;

    fn channel(palette: &Value, name: &str) -> [u8; 3] {
        let hex = palette["colours"][name].as_str().unwrap();
        let number = u32::from_str_radix(hex, 16).unwrap();
        let [_, red, green, blue] = number.to_be_bytes();
        [red, green, blue]
    }

    #[test]
    fn tube_takes_its_accent_from_the_rarer_hue() {
        let picture: Vec<Rgb> = (0..1000)
            .map(|at| {
                if at % 10 == 0 {
                    Rgb::new(240, 120, 20)
                } else {
                    Rgb::new(30, 80, 200)
                }
            })
            .collect();
        let parse = |hex: &String| Hct::new(hex.parse::<Rgb>().unwrap());
        let [back, _, middle, ink, accent, _] = tube(&picture, Style::Calm).map(|hex| parse(&hex));
        assert!(back.get_tone() < 8.0 && ink.get_tone() > 88.0);
        assert!((230.0..300.0).contains(&middle.get_hue()));
        assert!((30.0..80.0).contains(&accent.get_hue()));
        // A grey picture must not break it.
        tube(&[Rgb::new(128, 128, 128)], Style::Calm);
        tube(&[], Style::Calm);
    }

    #[test]
    fn quiet_styles_leave_colour_only_to_the_accent() {
        let picture = [Rgb::new(90, 110, 140); 100];
        let chroma = |style| {
            tube(&picture, style).map(|hex| Hct::new(hex.parse::<Rgb>().unwrap()).get_chroma())
        };
        let neutral = chroma(Style::Neutral);
        assert!(neutral[..4].iter().all(|part| *part < 9.0) && neutral[4] > 30.0);
        let accents = chroma(Style::Accents);
        assert!(accents[..2].iter().all(|part| *part < 9.0));
        assert!(accents[2] > 35.0 && accents[4] > 35.0);
        assert!(chroma(Style::Monochrome)[..5].iter().all(|part| *part < 4.0));
        assert!(chroma(Style::Vibrant)[2] > chroma(Style::Calm)[2]);
    }

    #[test]
    fn palette_takes_its_hue_from_the_picture() {
        let blue = RgbImage::from_pixel(64, 64, Pixel([30, 80, 200]));
        let picture = DynamicImage::ImageRgb8(blue);

        let dark = palette(&picture, &Theme::default());
        let [red, _, blue] = channel(&dark, "primary");
        assert!(blue > red);
        assert!(channel(&dark, "surface").iter().all(|part| *part < 60));
        assert!(
            channel(&dark, "onSurfaceVariant")
                .iter()
                .all(|part| *part > 120)
        );

        let light = palette(
            &picture,
            &Theme {
                mode: Mode::Light,
                ..Theme::default()
            },
        );
        assert!(channel(&light, "surface").iter().all(|part| *part > 200));
    }
}
