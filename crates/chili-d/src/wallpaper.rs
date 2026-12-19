//! Remembers the wallpaper.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};

/// `$XDG_STATE_HOME/chili-shell`.
pub fn state_dir() -> Result<PathBuf> {
    let base = match env::var_os("XDG_STATE_HOME") {
        Some(dir) => PathBuf::from(dir),
        None => env::home_dir()
            .context("home directory is unknown")?
            .join(".local/state"),
    };
    Ok(base.join("chili-shell"))
}

/// The wallpaper set through chili, or else the one of caelestia.
pub fn current() -> Option<PathBuf> {
    let own = state_dir().ok()?.join("wallpaper");
    let caelestia = env::home_dir()?.join(".local/state/caelestia/wallpaper/path.txt");
    [own, caelestia].iter().find_map(|file| stored(file))
}

pub fn set(image: &Path) -> Result<PathBuf> {
    let image = fs::canonicalize(image).with_context(|| format!("{}", image.display()))?;
    ensure!(image.is_file(), "{} is not a file", image.display());
    let dir = state_dir()?;
    fs::create_dir_all(&dir)?;
    fs::write(
        dir.join("wallpaper"),
        image.to_str().context("the path is not UTF-8")?,
    )?;
    Ok(image)
}

fn stored(file: &Path) -> Option<PathBuf> {
    let image = PathBuf::from(fs::read_to_string(file).ok()?.trim());
    image.is_file().then_some(image)
}
