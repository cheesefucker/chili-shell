//! Gives the colours of the shell to the other programs.

use std::{
    collections::BTreeMap,
    env, fs,
    io::{Cursor, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex, PoisonError},
    thread,
};

use anyhow::{Context, Result};
use image::{ImageFormat, RgbImage};
use material_colors::{color::Rgb, hct::Hct};
use serde_json::{Value, json};

use crate::{
    config::{self, Mode, Program, Theme},
    hub::Hub,
    wallpaper,
};

/// Background, low, middle, ink, accent and alarm.
type Tube = [Rgb; 6];
type Colours = BTreeMap<String, String>;

/// The colours that the shell draws with now.
static TUBE: Mutex<Option<Tube>> = Mutex::new(None);

const GTK: &str = include_str!("../templates/gtk.css");
const THUNAR: &str = include_str!("../templates/thunar.css");
const QT: &str = include_str!("../templates/qt.colors");
const KITTY: &str = include_str!("../templates/kitty.conf");
const NEOVIM: &str = include_str!("../templates/nvim.lua");
const FIREFOX: &str = include_str!("../templates/firefox.css");
const TELEGRAM: &str = include_str!("../templates/telegram.tdesktop-palette");
/// The side of the picture under the chats of Telegram, in whole steps of its lattice.
const PLATE: u32 = 1024;
/// How strong its texture is beside the one of the panels: there is much more of it.
const FAINT: f64 = 0.4;
const CAVA: &str = include_str!("../templates/cava.conf");
const HYPRFM: &str = include_str!("../templates/hyprfm.toml");
const KAMINA: &str = include_str!("../templates/kamina.toml");
const BTOP: &str = include_str!("../templates/btop.theme");

/// The shell has other colours now.
pub fn recolour(hub: &Arc<Hub>, colours: &[String; 6]) -> Result<()> {
    let mut tube = [Rgb::new(0, 0, 0); 6];
    for (place, hex) in tube.iter_mut().zip(colours) {
        *place = hex
            .parse()
            .map_err(|_| anyhow::anyhow!("{hex:?} is not a colour"))?;
    }
    *TUBE.lock().unwrap_or_else(PoisonError::into_inner) = Some(tube);
    refresh(hub, false);
    Ok(())
}

/// Brings the programs in line with the shell and the config, in the background.
pub fn refresh(hub: &Arc<Hub>, again: bool) {
    let hub = hub.clone();
    thread::spawn(move || {
        // Changes are handled one after another, and the same work is not done twice.
        static LAST: Mutex<Option<(Tube, Theme)>> = Mutex::new(None);
        let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
        let theme = hub.config().theme;
        let Some(tube) = *TUBE.lock().unwrap_or_else(PoisonError::into_inner) else {
            return;
        };
        let wanted = (tube, theme.clone());
        if last.as_ref() == Some(&wanted) && !again {
            return;
        }
        // After a start of the shell the programs usually have these colours already.
        let first = last.is_none();
        *last = Some(wanted);
        if let Err(error) = apply(&tube, &theme, again || !first) {
            log::error!("the programs keep their colours: {error:#}");
        }
    });
}

fn apply(tube: &Tube, theme: &Theme, always: bool) -> Result<()> {
    let config = config::home()?;
    let own = config.join("chili-shell/templates");
    if theme.programs.is_empty() && theme.hook.is_empty() && !own.is_dir() {
        return Ok(());
    }
    let colours = colours(tube, theme.mode);
    let mode = match theme.mode {
        Mode::Dark => "dark",
        Mode::Light => "light",
    };
    let scheme = serde_json::to_string_pretty(&json!({
        "name": "chili", "mode": mode, "colours": colours, "programs": theme.programs,
    }))?;
    let state = wallpaper::state_dir()?;
    let path = state.join("programs.json");
    if !always && fs::read_to_string(&path).is_ok_and(|old| old == scheme) {
        return Ok(());
    }
    let filled = state.join("theme");
    for program in &theme.programs {
        let result = match program {
            Program::Terminals => terminals(&colours, &state),
            Program::Kitty => write(&filled.join("kitty.conf"), fill(KITTY, &colours, mode))
                .map(|()| signal("USR1", "kitty")),
            Program::Gtk => gtk(&colours, mode, &config),
            Program::Qt => qt(&colours, mode, &config),
            Program::Hyprland => hyprland(&colours, &config),
            Program::Firefox => firefox(&colours, mode, &config),
            Program::Telegram => telegram(&colours, mode),
            Program::Neovim => write(&filled.join("nvim.lua"), fill(NEOVIM, &colours, mode))
                .map(|()| signal("USR1", "nvim")),
            Program::Btop => btop(&colours, mode, &config),
            Program::Cava => cava(&colours, mode, &config),
            Program::Fuzzel => fuzzel(&colours, &config),
            Program::Hyprfm => theme_of("hyprfm", HYPRFM, &colours, mode, &config),
            Program::Kamina => theme_of("kamina", KAMINA, &colours, mode, &config),
        };
        if let Err(error) = result {
            log::warn!("colours for {program:?}: {error:#}");
        }
    }
    if let Err(error) = templates(&colours, mode, &own, &filled) {
        log::warn!("templates: {error:#}");
    }
    write(&path, &scheme)?;
    run_hook(&theme.hook, &path, mode);
    Ok(())
}

/// Sets the colours of the open terminals, and keeps them for the new ones.
fn terminals(colours: &Colours, state: &Path) -> Result<()> {
    let text = sequences(colours);
    write(&state.join("sequences.txt"), &text)?;
    let uid = rustix::process::getuid().as_raw();
    for entry in fs::read_dir("/dev/pts")?.flatten() {
        let numbered = entry.file_name().to_string_lossy().parse::<u32>().is_ok();
        if !numbered || !entry.metadata().is_ok_and(|data| data.uid() == uid) {
            continue;
        }
        // One that does not read must not hold up the others.
        let opened = fs::OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
            .open(entry.path());
        if let Ok(mut terminal) = opened {
            let _ = terminal.write_all(text.as_bytes());
        }
    }
    Ok(())
}

fn sequences(colours: &Colours) -> String {
    let code = |place: &str, name: &str| {
        let hex = &colours[name];
        format!(
            "\x1b]{place};rgb:{}/{}/{}\x1b\\",
            &hex[0..2],
            &hex[2..4],
            &hex[4..6]
        )
    };
    let mut text = code("10", "onSurface")
        + &code("11", "surface")
        + &code("12", "secondary")
        + &code("17", "secondary");
    for index in 0..16 {
        text += &code(&format!("4;{index}"), &format!("term{index}"));
    }
    text
}

fn gtk(colours: &Colours, mode: &str, config: &Path) -> Result<()> {
    for version in ["gtk-3.0", "gtk-4.0"] {
        let dir = config.join(version);
        take(&dir.join("gtk.css"), &fill(GTK, colours, mode))?;
        take(&dir.join("thunar.css"), &fill(THUNAR, colours, mode))?;
    }
    settings("color-scheme", &format!("prefer-{mode}"));
    let theme = if mode == "dark" {
        "adw-gtk3-dark"
    } else {
        "adw-gtk3"
    };
    if Path::new("/usr/share/themes").join(theme).is_dir() {
        // Programs read the file anew only when the name of the theme changes.
        settings("gtk-theme", "");
        settings("gtk-theme", theme);
    }
    if let Some(icons) = papirus(&current("icon-theme").unwrap_or_default(), mode) {
        settings("icon-theme", &icons);
    }
    Ok(())
}

fn settings(key: &str, name: &str) {
    let result = Command::new("gsettings")
        .args(["set", "org.gnome.desktop.interface", key, name])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if let Err(error) = result {
        log::debug!("gsettings: {error}");
    }
}

fn current(key: &str) -> Option<String> {
    let output = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", key])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    Some(text.trim().trim_matches('\'').to_owned())
}

/// The same icons for the other ground. Those of other sets stay as they are.
fn papirus(icons: &str, mode: &str) -> Option<String> {
    let wanted = if mode == "dark" {
        "Papirus-Dark"
    } else {
        "Papirus-Light"
    };
    (icons.starts_with("Papirus") && icons != wanted).then(|| wanted.to_owned())
}

/// The platform theme `qtengine` reads a colour scheme of KDE, and follows its config.
fn qt(colours: &Colours, mode: &str, config: &Path) -> Result<()> {
    let dir = config.join("qtengine");
    write(&dir.join("chili.colors"), fill(QT, colours, mode))?;
    let path = dir.join("config.json");
    let mut root: Value = match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).context("config.json")?,
        Err(_) => json!({ "theme": { "style": "Darkly" } }),
    };
    let theme = root
        .as_object_mut()
        .context("config.json is not an object")?
        .entry("theme")
        .or_insert_with(|| json!({}));
    let icons = theme["iconTheme"].as_str().unwrap_or("Papirus").to_owned();
    if let Some(icons) = papirus(&icons, mode) {
        theme["iconTheme"] = icons.into();
    }
    theme["colorScheme"] = config::shorten_home(&dir.join("chili.colors")).into();
    take(&path, &serde_json::to_string_pretty(&root)?)
}

fn btop(colours: &Colours, mode: &str, config: &Path) -> Result<()> {
    let dir = config.join("btop");
    if !dir.is_dir() {
        return Ok(());
    }
    let text = fill(BTOP, colours, mode);
    write(&dir.join("themes/chili.theme"), &text)?;
    signal("USR2", "btop");
    Ok(())
}

fn signal(name: &str, program: &str) {
    let result = Command::new("pkill")
        .args([&format!("-{name}"), "-x", program])
        .stdin(Stdio::null())
        .status();
    if let Err(error) = result {
        log::debug!("pkill: {error}");
    }
}

/// Only its colours: the rest of the file belongs to the user.
fn fuzzel(colours: &Colours, config: &Path) -> Result<()> {
    let path = config.join("fuzzel/fuzzel.ini");
    let Ok(text) = fs::read_to_string(&path) else {
        return Ok(());
    };
    let section = [
        ("background", "surface", "dd"),
        ("text", "onSurface", "dd"),
        ("prompt", "primary", "ff"),
        ("placeholder", "outline", "ff"),
        ("input", "onSurface", "ff"),
        ("match", "primary", "ff"),
        ("selection", "surfaceContainerHighest", "ff"),
        ("selection-text", "onSurface", "ff"),
        ("selection-match", "primary", "ff"),
        ("counter", "outline", "ff"),
        ("border", "primary", "77"),
    ]
    .map(|(key, name, alpha)| format!("{key}={}{alpha}\n", colours[name]))
    .concat();
    take(&path, &replace_section(&text, "[colors]", &section))
}

/// Puts other lines under a head of an ini file.
fn replace_section(text: &str, head: &str, lines: &str) -> String {
    let mut result = String::new();
    let mut inside = false;
    let mut found = false;
    for line in text.lines() {
        if line.trim_start().starts_with('[') {
            if inside {
                result.push('\n');
            }
            inside = line.trim() == head;
            if inside && !found {
                found = true;
                result += &format!("{head}\n{lines}");
            }
        }
        if !inside {
            result += line;
            result.push('\n');
        }
    }
    if !found {
        result += &format!("\n{head}\n{lines}");
    }
    result
}

/// A table of colours for the config of Hyprland.
fn hyprland(colours: &Colours, config: &Path) -> Result<()> {
    let dir = config.join("hypr");
    let (file, text) = if dir.join("hyprland.lua").exists() {
        let list: String = colours
            .iter()
            .map(|(name, hex)| format!("  {name} = \"{hex}\",\n"))
            .collect();
        ("scheme/current.lua", format!("return {{\n{list}}}\n"))
    } else if dir.join("hyprland.conf").exists() {
        let list: String = colours
            .iter()
            .map(|(name, hex)| format!("${name} = {hex}\n"))
            .collect();
        ("scheme/current.conf", list)
    } else {
        return Ok(());
    };
    write(&dir.join(file), &text)?;
    // The screens stay as they are.
    Command::new("hyprctl")
        .args(["reload", "config-only"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()?;
    Ok(())
}

fn cava(colours: &Colours, mode: &str, config: &Path) -> Result<()> {
    let dir = config.join("cava");
    if !dir.is_dir() {
        return Ok(());
    }
    write(&dir.join("themes/chili"), fill(CAVA, colours, mode))?;
    signal("USR2", "cava");
    Ok(())
}

/// For file managers that watch the folder of their themes.
fn theme_of(
    name: &str,
    template: &str,
    colours: &Colours,
    mode: &str,
    config: &Path,
) -> Result<()> {
    let dir = config.join(name);
    if !dir.is_dir() {
        return Ok(());
    }
    write(
        &dir.join("themes/chili.toml"),
        fill(template, colours, mode),
    )
}

/// `chili.cfg` in the directory of Firefox notices the new file by itself.
fn firefox(colours: &Colours, mode: &str, config: &Path) -> Result<()> {
    let old = config::expand_home("~/.mozilla/firefox");
    for root in [config.join("mozilla/firefox"), old] {
        let Ok(text) = fs::read_to_string(root.join("profiles.ini")) else {
            continue;
        };
        if let Some(profile) = main_profile(&text).map(|name| root.join(name))
            && profile.is_dir()
        {
            let css = fill(FIREFOX, colours, mode);
            return write(&profile.join("chrome/chili.css"), &css);
        }
    }
    Ok(())
}

/// The profile that the installed Firefox starts with.
fn main_profile(text: &str) -> Option<&str> {
    text.split("\n[")
        .filter(|part| part.trim_start_matches('[').starts_with("Install"))
        .flat_map(str::lines)
        .find_map(|line| line.strip_prefix("Default="))
        .map(str::trim)
}

/// Telegram watches the file of the theme that was chosen. It takes the ground of the chats only
/// from a zip with a picture, and not from a palette.
fn telegram(colours: &Colours, mode: &str) -> Result<()> {
    let data = env::var_os("XDG_DATA_HOME")
        .map_or_else(|| config::expand_home("~/.local/share"), PathBuf::from);
    let dir = data.join("TelegramDesktop");
    if !dir.is_dir() {
        return Ok(());
    }
    let mut picture = Cursor::new(Vec::new());
    plate(colours)?.write_to(&mut picture, ImageFormat::Png)?;
    let palette = fill(TELEGRAM, colours, mode);
    let archive = zip(&[
        ("colors.tdesktop-theme", palette.as_bytes()),
        ("tiled.png", picture.get_ref()),
    ]);
    write(&dir.join("chili.tdesktop-theme"), archive)
}

/// The plate of the panels, as plate.frag and tube.frag draw it: waves that disturb each other
/// under a lattice, the lines of the screen and a grain. Only the chats of Telegram can have a
/// picture, so its mean is the colour of all the rest. Its edges meet, for it is laid side by side.
fn plate(colours: &Colours) -> Result<RgbImage> {
    let colour = |name: &str| -> Result<[f64; 3]> {
        let colour: Rgb = colours[name]
            .parse()
            .map_err(|_| anyhow::anyhow!("{name} is not a colour"))?;
        Ok([colour.red, colour.green, colour.blue].map(f64::from))
    };
    let (mean, ground, bright) =
        (colour("surfaceContainerLow")?, colour("surface")?, colour("surfaceBright")?);
    let turn = std::f64::consts::TAU / f64::from(PLATE);
    let random = |x: u32, y: u32| {
        let [x, y] = [x, y].map(|at| (f64::from(at) * 0.1031).fract());
        let more = x * (y + 33.33) + y * (x + 33.33) + x * (x + 33.33);
        let [x, y, z] = [x, y, x].map(|part| part + more);
        ((x + y) * z).fract() - 0.5
    };
    // How far a dot is from the ground to the bright colour, and its grain.
    let dot = |x: u32, y: u32| {
        let (across, down) = (f64::from(x / 4 * 4) * turn, f64::from(y / 4 * 4) * turn);
        let waves = (down * 17.0 - across * 6.0 + (across + down).sin() * 4.0).sin()
            * (down * 21.0 - across * 13.0 + (across * 2.0 - down).cos() * 3.0).sin();
        let share = ((waves - 0.25) / 0.75).clamp(0.0, 1.0);
        let share = 0.34 * share * share * (3.0 - 2.0 * share);
        let order = [[0.0, 8.0, 2.0, 10.0], [12.0, 4.0, 14.0, 6.0], [3.0, 11.0, 1.0, 9.0], [15.0, 7.0, 13.0, 5.0]];
        let lit = order[(y / 2 % 4) as usize][(x / 2 % 4) as usize] / 16.0 + 0.03 < share;
        let line = if y % 2 == 1 { 0.8 } else { 1.0 };
        let part = if lit { 1.0 } else if x % 8 == 0 && y % 8 == 0 { 0.8 } else { 0.15 };
        let grain = random(x, y) * 22.0 + random(x / 2 + 5000, y / 2) * 13.0;
        (part * line * FAINT, grain * line * FAINT)
    };
    let dots: Vec<(f64, f64)> =
        (0..PLATE * PLATE).map(|at| dot(at % PLATE, at / PLATE)).collect();
    let usual = dots.iter().map(|(part, _)| part).sum::<f64>() / dots.len() as f64;
    Ok(RgbImage::from_fn(PLATE, PLATE, |x, y| {
        let (part, grain) = dots[(y * PLATE + x) as usize];
        image::Rgb(std::array::from_fn(|i| {
            (mean[i] + (bright[i] - ground[i]) * (part - usual) + grain).round() as u8
        }))
    }))
}

/// An archive that is not packed.
fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut body = Vec::new();
    let mut list = Vec::new();
    for (name, data) in files {
        let place = body.len() as u32;
        // Version, flags, method, time, the first of January 1980.
        let mut head = Vec::new();
        for field in [20_u16, 0, 0, 0, 0x21] {
            head.extend(field.to_le_bytes());
        }
        for field in [crc32(data), data.len() as u32, data.len() as u32] {
            head.extend(field.to_le_bytes());
        }
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0; 2]);

        body.extend(b"PK\x03\x04");
        body.extend(&head);
        body.extend(name.as_bytes());
        body.extend(*data);

        list.extend(b"PK\x01\x02\x14\x00");
        list.extend(&head);
        list.extend([0; 10]);
        list.extend(place.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let place = body.len() as u32;
    let count = (files.len() as u16).to_le_bytes();
    body.extend(&list);
    body.extend(b"PK\x05\x06\x00\x00\x00\x00");
    body.extend(count);
    body.extend(count);
    body.extend((list.len() as u32).to_le_bytes());
    body.extend(place.to_le_bytes());
    body.extend([0; 2]);
    body
}

fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte), |sum, _| {
            (sum >> 1) ^ (0xedb8_8320 & (sum & 1).wrapping_neg())
        })
    })
}

/// Fills every file of one directory, and puts it into another.
fn templates(colours: &Colours, mode: &str, from: &Path, to: &Path) -> Result<()> {
    for entry in fs::read_dir(from).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_file() {
            let text = fs::read_to_string(&path).with_context(|| format!("{}", path.display()))?;
            write(&to.join(entry.file_name()), fill(&text, colours, mode))?;
        }
    }
    Ok(())
}

/// Puts the colours instead of `{{ name.form }}`, and the ground instead of `{{ mode }}`.
/// What is unknown stays.
fn fill(text: &str, colours: &Colours, mode: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let Some(length) = rest[start..].find("}}") else {
            break;
        };
        let whole = &rest[start..start + length + 2];
        // The last pair of braces that are open.
        let inner = whole.rfind("{{").unwrap_or_default();
        result += &rest[..start + inner];
        let place = &whole[inner..];
        match form(place[2..place.len() - 2].trim(), colours, mode) {
            Some(filled) => result += &filled,
            None => result += place,
        }
        rest = &rest[start + length + 2..];
    }
    result + rest
}

fn form(place: &str, colours: &Colours, mode: &str) -> Option<String> {
    if place == "mode" {
        return Some(mode.to_owned());
    }
    let (name, form) = place.split_once('.')?;
    let hex = colours.get(name)?;
    let colour: Rgb = hex.parse().ok()?;
    let numbers = format!("{}, {}, {}", colour.red, colour.green, colour.blue);
    Some(match form {
        "hex" => hex.clone(),
        "hexalpha" => format!("{hex}ff"),
        "rgb" => format!("rgb({numbers})"),
        "rgbalpha" => format!("rgba({numbers}, 1.0)"),
        _ => return None,
    })
}

/// Writes to a file that may belong to the user, and keeps what was there before the first time.
fn take(path: &Path, text: &str) -> Result<()> {
    let mut name = path.file_name().context("no file name")?.to_owned();
    name.push(".before-chili");
    let copy = path.with_file_name(name);
    if path.exists() && !copy.exists() {
        fs::copy(path, &copy).with_context(|| format!("{}", copy.display()))?;
    }
    write(path, text)
}

/// A reader never sees a half-written file, and a link stays a link.
pub fn write(path: &Path, text: impl AsRef<[u8]>) -> Result<()> {
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let dir = path.parent().context("no directory")?;
    fs::create_dir_all(dir)?;
    let mut name = path.file_name().context("no file name")?.to_owned();
    name.push(".new");
    let draft: PathBuf = dir.join(name);
    fs::write(&draft, text)
        .and_then(|()| fs::rename(&draft, &path))
        .with_context(|| format!("{}", path.display()))
}

/// Lets other programs take the new colours.
fn run_hook(command: &str, scheme: &Path, mode: &str) {
    if command.is_empty() {
        return;
    }
    let result = Command::new("sh")
        .args(["-c", command])
        .env("CHILI_SCHEME", scheme)
        .env("CHILI_MODE", mode)
        .stdin(Stdio::null())
        .status();
    match result {
        Ok(status) if status.success() => {}
        Ok(status) => log::warn!("theme hook: {status}"),
        Err(error) => log::warn!("theme hook: {error}"),
    }
}

fn mix(a: Rgb, b: Rgb, part: f64) -> Rgb {
    let part_of =
        |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * part).round() as u8;
    Rgb::new(
        part_of(a.red, b.red),
        part_of(a.green, b.green),
        part_of(a.blue, b.blue),
    )
}

/// How well one is read on the other, from 1 to 21.
fn contrast(a: Rgb, b: Rgb) -> f64 {
    let light = |colour: Rgb| {
        let [red, green, blue] = [colour.red, colour.green, colour.blue].map(|part| {
            let part = f64::from(part) / 255.0;
            if part <= 0.040_45 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Goes from one colour towards another until it can be read on the ground.
fn readable(from: Rgb, to: Rgb, ground: Rgb, least: f64) -> Rgb {
    (0..=10)
        .map(|step| mix(from, to, f64::from(step) / 10.0))
        .find(|colour| contrast(*colour, ground) >= least)
        .unwrap_or(to)
}

/// The same six colours on a light ground.
fn lighten(tube: &Tube) -> Tube {
    let turn = |colour: Rgb, chroma: f64, tone: f64| {
        let old = Hct::new(colour);
        Rgb::from(Hct::from(old.get_hue(), old.get_chroma().min(chroma), tone))
    };
    [
        turn(tube[2], 5.0, 97.0),
        turn(tube[2], 22.0, 82.0),
        turn(tube[2], 40.0, 46.0),
        turn(tube[2], 12.0, 12.0),
        turn(tube[4], 80.0, 42.0),
        turn(tube[5], 84.0, 44.0),
    ]
}

/// Everything that a program may ask for, made of the six colours of the shell.
fn colours(tube: &Tube, mode: Mode) -> Colours {
    let light = mode == Mode::Light;
    let [ground, low, middle, ink, accent, alarm] = if light { lighten(tube) } else { *tube };
    let black = Rgb::new(0, 0, 0);
    let deep = if light {
        Rgb::new(255, 255, 255)
    } else {
        black
    };

    let layer = |part| mix(ground, low, part);
    let highest = layer(0.6);
    let text = |colour, ground| readable(colour, ink, ground, 4.5);
    // Letters on something bright: those that are seen better.
    let over = |plate| {
        if contrast(ground, plate) >= contrast(ink, plate) {
            ground
        } else {
            ink
        }
    };
    let tertiary = mix(middle, ink, 0.5);

    // The usual hues, a little nearer to the accent and as colourful as the palette is.
    let chroma = [middle, accent]
        .map(|colour| Hct::new(colour).get_chroma())
        .into_iter()
        .fold(0.0, f64::max)
        .clamp(14.0, 62.0);
    let towards = Hct::new(accent);
    let hue = |hue: f64, tone: f64| {
        let far = (towards.get_hue() - hue + 540.0) % 360.0 - 180.0;
        let turn = if towards.get_chroma() < 10.0 {
            0.0
        } else {
            (far * 0.5).clamp(-10.0, 10.0)
        };
        let tone = if light {
            46.0 - (tone - 70.0) * 0.5
        } else {
            tone
        };
        Rgb::from(Hct::from((hue + turn + 360.0) % 360.0, chroma, tone))
    };
    let (green, yellow, blue) = (hue(145.0, 74.0), hue(88.0, 82.0), hue(262.0, 72.0));
    let (mauve, teal, pink) = (hue(312.0, 74.0), hue(195.0, 78.0), hue(345.0, 80.0));
    let red = text(alarm, ground);
    let brighter = |colour| mix(colour, ink, 0.3);
    let chosen = |colour: Rgb| mix(colour, over(accent), 0.5);

    let mut list: Vec<(&str, Rgb)> = vec![
        ("background", ground),
        ("onBackground", ink),
        ("surface", ground),
        ("surfaceDim", ground),
        ("surfaceBright", layer(0.85)),
        ("surfaceContainerLowest", mix(ground, deep, 0.5)),
        ("surfaceContainerLow", layer(0.15)),
        ("surfaceContainer", layer(0.28)),
        ("surfaceContainerHigh", layer(0.44)),
        ("surfaceContainerHighest", highest),
        ("onSurface", ink),
        ("surfaceVariant", highest),
        ("onSurfaceVariant", text(mix(middle, ink, 0.35), highest)),
        (
            "outline",
            readable(mix(ground, middle, 0.8), ink, ground, 3.0),
        ),
        ("outlineVariant", mix(ground, middle, 0.42)),
        // Between the ground and the letters, without the hue of the middle colour.
        ("raised", mix(ground, ink, 0.13)),
        ("line", mix(ground, ink, 0.17)),
        ("faint", readable(mix(ground, ink, 0.4), ink, ground, 3.0)),
        ("muted", text(mix(ground, ink, 0.58), mix(ground, ink, 0.13))),
        ("inverseSurface", ink),
        ("inverseOnSurface", ground),
        ("inversePrimary", mix(accent, ground, 0.5)),
        ("shadow", black),
        ("scrim", black),
        ("surfaceTint", accent),
        ("success", green),
        ("onSuccess", over(green)),
        ("successContainer", mix(ground, green, 0.3)),
        ("onSuccessContainer", text(green, mix(ground, green, 0.3))),
        ("klink", text(blue, highest)),
        ("kvisited", text(mauve, highest)),
        ("knegative", text(alarm, highest)),
        ("kneutral", text(yellow, highest)),
        ("kpositive", text(green, highest)),
        ("klinkSelection", chosen(blue)),
        ("kvisitedSelection", chosen(mauve)),
        ("knegativeSelection", chosen(alarm)),
        ("kneutralSelection", chosen(yellow)),
        ("kpositiveSelection", chosen(green)),
        ("rosewater", hue(35.0, 90.0)),
        ("flamingo", hue(20.0, 84.0)),
        ("pink", pink),
        ("mauve", mauve),
        ("red", red),
        ("maroon", hue(12.0, 76.0)),
        ("peach", hue(55.0, 78.0)),
        ("yellow", yellow),
        ("green", green),
        ("teal", teal),
        ("sky", hue(220.0, 82.0)),
        ("sapphire", hue(235.0, 76.0)),
        ("blue", blue),
        ("lavender", hue(285.0, 80.0)),
        ("text", ink),
        ("subtext1", mix(middle, ink, 0.6)),
        ("subtext0", text(mix(middle, ink, 0.3), ground)),
        ("overlay2", readable(middle, ink, ground, 4.0)),
        ("overlay1", mix(ground, middle, 0.8)),
        ("overlay0", mix(ground, middle, 0.65)),
        ("surface2", mix(ground, middle, 0.45)),
        ("surface1", mix(ground, middle, 0.32)),
        ("surface0", layer(0.5)),
        ("base", ground),
        ("mantle", mix(ground, deep, 0.25)),
        ("crust", mix(ground, deep, 0.5)),
        ("term0", if light { ink } else { highest }),
        ("term1", red),
        ("term2", green),
        ("term3", yellow),
        ("term4", blue),
        ("term5", mauve),
        ("term6", teal),
        (
            "term7",
            if light {
                mix(ground, middle, 0.5)
            } else {
                mix(middle, ink, 0.7)
            },
        ),
        (
            "term8",
            readable(mix(ground, middle, 0.75), ink, ground, 3.5),
        ),
        ("term9", brighter(red)),
        ("term10", brighter(green)),
        ("term11", brighter(yellow)),
        ("term12", brighter(blue)),
        ("term13", brighter(mauve)),
        ("term14", brighter(teal)),
        ("term15", if light { highest } else { ink }),
    ];
    let mut named: Vec<(String, Rgb)> = Vec::new();
    for (name, colour) in [
        ("primary", accent),
        ("secondary", middle),
        ("tertiary", tertiary),
        ("error", alarm),
    ] {
        let plate = mix(ground, colour, 0.25);
        let upper = format!("{}{}", name[..1].to_uppercase(), &name[1..]);
        let dim = mix(colour, ground, 0.12);
        named.extend([
            (name.to_owned(), colour),
            (format!("{name}Dim"), dim),
            (format!("on{upper}"), over(colour)),
            (format!("{name}Container"), plate),
            (format!("on{upper}Container"), text(colour, plate)),
            (format!("{name}Fixed"), brighter(colour)),
            (format!("{name}FixedDim"), colour),
            (format!("on{upper}Fixed"), over(colour)),
            (format!("on{upper}FixedVariant"), over(colour)),
            (format!("{name}PaletteKeyColor"), colour),
        ]);
    }
    list.drain(..)
        .map(|(name, colour)| (name.to_owned(), colour))
        .chain(named)
        .map(|(name, colour)| {
            let hex = format!("{:02x}{:02x}{:02x}", colour.red, colour.green, colour.blue);
            (name, hex)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tube(colours: [&str; 6]) -> Tube {
        colours.map(|hex| hex.parse().unwrap())
    }

    /// Some of the palettes of the shell: a loud one, a grey one and a soft one.
    fn palettes() -> [Tube; 4] {
        [
            tube([
                "#05070b", "#1d3c66", "#3f8fdc", "#b4ecff", "#ff2f7d", "#ff5a3c",
            ]),
            tube([
                "#050505", "#262626", "#808080", "#d6d6d6", "#f4f4f4", "#d96c6c",
            ]),
            tube([
                "#232a2e", "#475258", "#9da9a0", "#d3c6aa", "#a7c080", "#e67e80",
            ]),
            tube([
                "#0a0502", "#6e1c10", "#e0521c", "#ffc65e", "#3fe0c8", "#ff2d2d",
            ]),
        ]
    }

    #[test]
    fn letters_can_be_read_on_their_plates() {
        for tube in palettes() {
            for mode in [Mode::Dark, Mode::Light] {
                let all = colours(&tube, mode);
                let colour = |name: &str| all[name].parse::<Rgb>().unwrap();
                for (letters, plate, least) in [
                    ("onSurface", "surface", 7.0),
                    ("onSurface", "surfaceContainerHighest", 4.5),
                    ("onSurface", "primaryContainer", 4.5),
                    ("onSurface", "secondaryContainer", 4.5),
                    ("onSecondaryContainer", "surfaceContainerHighest", 4.0),
                    ("onSurface", "raised", 4.5),
                    ("muted", "raised", 4.5),
                    ("muted", "surfaceContainerHighest", 4.5),
                    ("muted", "secondaryContainer", 3.5),
                    ("onPrimary", "muted", 3.0),
                    ("onSecondaryContainer", "raised", 3.8),
                    ("onSurfaceVariant", "surfaceContainerHighest", 4.5),
                    ("onPrimary", "primary", 4.0),
                    ("onSecondary", "secondary", 4.0),
                    ("onError", "error", 4.0),
                    ("onPrimaryContainer", "primaryContainer", 4.5),
                    ("onSecondaryContainer", "secondaryContainer", 4.5),
                    ("onErrorContainer", "errorContainer", 4.5),
                    ("klink", "surfaceContainer", 4.5),
                    ("outline", "surface", 3.0),
                    ("term1", "surface", 4.5),
                    ("term2", "surface", 4.5),
                    ("term3", "surface", 4.5),
                    ("term4", "surface", 4.5),
                    ("term8", "surface", 3.0),
                ] {
                    let found = contrast(colour(letters), colour(plate));
                    assert!(
                        found >= least,
                        "{letters} on {plate}: {found:.1}, {mode:?}, {tube:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn every_place_of_our_templates_is_filled() {
        let all = colours(&palettes()[0], Mode::Dark);
        for template in [
            GTK, THUNAR, QT, BTOP, KITTY, NEOVIM, FIREFOX, TELEGRAM, CAVA, HYPRFM,
            KAMINA,
        ] {
            assert!(!fill(template, &all, "dark").contains("{{"));
        }
    }

    #[test]
    fn the_profile_of_the_installed_firefox_is_taken() {
        let text = "[Profile0]\nPath=a\nDefault=1\n\n[Install4F96]\nDefault=b.release\nLocked=1\n";
        assert_eq!(main_profile(text), Some("b.release"));
        assert_eq!(main_profile("[Profile0]\nDefault=1\n"), None);
    }

    #[test]
    fn the_plate_of_telegram_is_as_bright_as_the_rest_of_its_window() {
        let check = |tube: Tube, mode: Mode| {
            let all = colours(&tube, mode);
            let picture = plate(&all).unwrap();
            let wanted: Rgb = all["surfaceContainerLow"].parse().unwrap();
            for (i, wanted) in [wanted.red, wanted.green, wanted.blue].into_iter().enumerate() {
                let sum: u64 = picture.as_raw().iter().skip(i).step_by(3).map(|part| u64::from(*part)).sum();
                let mean = sum as f64 / f64::from(PLATE * PLATE);
                assert!(
                    (mean - f64::from(wanted)).abs() < 3.0,
                    "{mean:.1}, not {wanted}, {mode:?}, {tube:?}"
                );
            }
        };
        thread::scope(|scope| {
            for tube in palettes() {
                for mode in [Mode::Dark, Mode::Light] {
                    scope.spawn(move || check(tube, mode));
                }
            }
        });
    }

    #[test]
    fn checksums_are_those_of_zip() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }

    #[test]
    fn unknown_places_stay() {
        let all = Colours::from([("primary".to_owned(), "ff8000".to_owned())]);
        assert_eq!(
            fill(
                "{{ {{ primary.rgb }} {{mode}} {{ nobody.hex }} {{",
                &all,
                "light"
            ),
            "{{ rgb(255, 128, 0) light {{ nobody.hex }} {{"
        );
    }

    #[test]
    fn only_one_section_changes() {
        let text = "font=Mono\n[colors]\ntext=old\n[border]\nwidth=2\n";
        assert_eq!(
            replace_section(text, "[colors]", "text=new\n"),
            "font=Mono\n[colors]\ntext=new\n\n[border]\nwidth=2\n"
        );
        assert_eq!(
            replace_section("a=1\n", "[colors]", "text=new\n"),
            "a=1\n\n[colors]\ntext=new\n"
        );
    }
}
