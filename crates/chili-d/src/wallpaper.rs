//! Remembers the wallpaper and finds others.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use chili_ipc::Item;

use crate::config::expand_home;

/// What both the shell and the palette can read.
const FORMATS: [&str; 4] = ["jpg", "jpeg", "png", "webp"];
const DEPTH: usize = 3;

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

/// The pictures in the directories and in the ones inside of them, by name.
pub fn list(dirs: &[String]) -> Vec<Item> {
    let mut found = Vec::new();
    for dir in dirs {
        collect(&expand_home(dir), DEPTH, &mut found);
    }
    found.sort_by_key(|path| {
        let name = path.file_name().map(|name| name.to_ascii_lowercase());
        (name, path.clone())
    });
    found.dedup();
    found
        .iter()
        .filter_map(|path| {
            Some(Item {
                id: path.to_str()?.into(),
                title: path.file_stem()?.to_string_lossy().into(),
                ..Item::default()
            })
        })
        .collect()
}

fn collect(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        // The same form as the path of the current one.
        let Ok(path) = fs::canonicalize(entry.path()) else {
            continue;
        };
        if path.is_dir() {
            if depth > 1 {
                collect(&path, depth - 1, found);
            }
        } else if path.extension().is_some_and(|extension| {
            FORMATS
                .iter()
                .any(|format| extension.eq_ignore_ascii_case(format))
        }) {
            found.push(path);
        }
    }
}

fn stored(file: &Path) -> Option<PathBuf> {
    let image = PathBuf::from(fs::read_to_string(file).ok()?.trim());
    image.is_file().then_some(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pictures_are_listed() {
        let dir = env::temp_dir().join(format!("chili-wallpapers-{}", std::process::id()));
        fs::create_dir_all(dir.join("more")).unwrap();
        for name in ["b.PNG", "a.jpg", "notes.txt", ".hidden.jpg", "more/c.webp"] {
            fs::write(dir.join(name), "").unwrap();
        }
        let dirs = [dir.to_str().unwrap().to_owned(), "/nowhere".into()];
        let titles: Vec<String> = list(&dirs).into_iter().map(|item| item.title).collect();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(titles, ["a", "b", "c"]);
    }
}
