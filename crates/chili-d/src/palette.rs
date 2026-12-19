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
    image::extract_color,
    scheme::Scheme,
    theme::ThemeBuilder,
};
use serde_json::{Map, Value, json};

use crate::{
    config::{Mode, Style, Theme},
    hub::Hub,
    wallpaper,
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
        Style::Calm => Variant::TonalSpot,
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
    json!({ "name": "wallpaper", "mode": theme.mode, "colours": colours })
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
