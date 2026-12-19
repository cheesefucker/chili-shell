//! Folders in the home directory for the launcher.

use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use chili_ipc::Item;

use crate::config;

const MAX_AGE: Duration = Duration::from_secs(60);
const DEPTH: usize = 4;
const MAX_FOLDERS: usize = 20_000;
const MAX_RESULTS: usize = 6;
/// Full of folders that nobody opens by hand.
const SKIPPED: [&str; 6] = [
    "node_modules",
    "target",
    "Library",
    "__pycache__",
    "venv",
    "build",
];

#[derive(Default)]
pub struct Folders {
    cache: Mutex<Option<(Instant, Vec<PathBuf>)>>,
}

impl Folders {
    pub fn search(&self, text: &str) -> Vec<Item> {
        let Some(home) = env::home_dir() else {
            return Vec::new();
        };
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        let fresh = cache
            .take()
            .filter(|(time, _)| time.elapsed() < MAX_AGE)
            .unwrap_or_else(|| (Instant::now(), scan(&home)));
        let items = find(&fresh.1, text);
        *cache = Some(fresh);
        items
    }
}

/// Goes level by level, so that the limit cuts off the deepest folders.
fn scan(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut level = vec![root.to_path_buf()];
    for _ in 0..DEPTH {
        let next: Vec<PathBuf> = level
            .iter()
            .filter_map(|dir| fs::read_dir(dir).ok())
            .flatten()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .filter(|entry| {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                !name.starts_with('.') && !SKIPPED.contains(&&*name)
            })
            .map(|entry| entry.path())
            .take(MAX_FOLDERS - found.len())
            .collect();
        found.extend(next.iter().cloned());
        level = next;
    }
    found
}

/// The best matches: from the beginning of the name, then short names close to home.
fn find(folders: &[PathBuf], text: &str) -> Vec<Item> {
    let text = text.trim().to_lowercase();
    if text.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<_> = folders
        .iter()
        .filter_map(|path| {
            let name = path.file_name()?.to_string_lossy().into_owned();
            let at = name.to_lowercase().find(&text)?;
            let depth = path.components().count();
            Some(((at > 0, name.chars().count(), depth), name, path))
        })
        .collect();
    found.sort();
    found
        .into_iter()
        .take(MAX_RESULTS)
        .map(|(_, name, path)| Item {
            id: path.to_string_lossy().into_owned(),
            title: name,
            detail: config::shorten_home(path.parent().unwrap_or(path)),
            icon: "folder_open".into(),
            ..Item::default()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_found_by_a_part_of_the_name() {
        let root = env::temp_dir().join(format!("chili-folders-{}", std::process::id()));
        for dir in [
            "Charts/old charts",
            ".hidden/charts",
            "node_modules/charts",
            "Flowchart",
        ] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        let folders = scan(&root);
        fs::remove_dir_all(&root).unwrap();
        let titles: Vec<String> = find(&folders, "CHART")
            .into_iter()
            .map(|item| item.title)
            .collect();
        assert_eq!(titles, ["Charts", "Flowchart", "old charts"]);
        assert!(find(&folders, " ").is_empty());
    }
}
