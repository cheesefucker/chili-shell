//! Index of the directories the user works in.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};

use chili_ipc::Item;

use crate::config;

/// How long the state of the repositories stays fresh.
const MAX_AGE: Duration = Duration::from_secs(5);
const WORKERS: usize = 4;

#[derive(Default)]
pub struct Projects {
    cache: Mutex<Option<(Instant, config::Projects, Vec<Item>)>>,
}

impl Projects {
    /// Lists the projects, the recently changed ones first.
    pub fn list(&self, config: &config::Projects) -> Vec<Item> {
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((time, used, items)) = &*cache
            && time.elapsed() < MAX_AGE
            && used == config
        {
            return items.clone();
        }
        let items = scan(config);
        *cache = Some((Instant::now(), config.clone(), items.clone()));
        items
    }
}

fn scan(config: &config::Projects) -> Vec<Item> {
    let mut paths: Vec<PathBuf> = config
        .dirs
        .iter()
        .map(|dir| config::expand_home(dir))
        .filter_map(|dir| fs::read_dir(dir).ok())
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.is_dir() && !file_name(path).starts_with('.'))
        .collect();
    paths.sort_by_key(|path| std::cmp::Reverse(last_change(path)));

    // Asking git is slow on big repositories, so several are asked at once.
    let chunk = paths.len().div_ceil(WORKERS).max(1);
    thread::scope(|scope| {
        let workers: Vec<_> = paths
            .chunks(chunk)
            .map(|paths| {
                scope.spawn(|| {
                    paths
                        .iter()
                        .map(|path| describe(path, config))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap_or_default())
            .collect()
    })
}

fn describe(path: &Path, config: &config::Projects) -> Item {
    let name = file_name(path);
    let kind = Kind::of(path);
    let mut detail = vec![config::shorten_home(path.parent().unwrap_or(path))];
    let mut changes = None;
    if let Some(branch) = branch(path) {
        detail.push(branch);
        changes = count_changes(path);
    }
    let run = config
        .sets
        .get(&name)
        .or_else(|| config.sets.get(kind.name()))
        .cloned()
        .unwrap_or_else(|| vec![config.open.clone()]);
    Item {
        id: path.to_string_lossy().into_owned(),
        title: name,
        detail: detail.join(" · "),
        icon: kind.icon().into(),
        tag: kind.name().into(),
        count: changes,
        image: None,
        run,
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Git touches its index on most actions, unlike the directory itself.
fn last_change(path: &Path) -> Option<std::time::SystemTime> {
    [path.join(".git/index"), path.join(".git/HEAD"), path.into()]
        .iter()
        .filter_map(|file| fs::metadata(file).ok()?.modified().ok())
        .max()
}

fn branch(path: &Path) -> Option<String> {
    let mut git = path.join(".git");
    // In worktrees and submodules `.git` is a file that points to the directory.
    if git.is_file() {
        let link = fs::read_to_string(&git).ok()?;
        git = path.join(link.strip_prefix("gitdir:")?.trim());
    }
    let head = fs::read_to_string(git.join("HEAD")).ok()?;
    let head = head.trim();
    Some(match head.strip_prefix("ref: refs/heads/") {
        Some(branch) => branch.to_owned(),
        None => head.chars().take(8).collect(),
    })
}

fn count_changes(path: &Path) -> Option<u32> {
    let output = Command::new("git")
        .args(["status", "--porcelain"])
        .env("GIT_OPTIONAL_LOCKS", "0")
        .current_dir(path)
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    let lines = output.stdout.iter().filter(|byte| **byte == b'\n').count();
    Some(lines as u32)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Unity,
    Rust,
    Web,
    Python,
    Go,
    Other,
}

impl Kind {
    fn of(path: &Path) -> Self {
        let has = |file: &str| path.join(file).exists();
        if has("ProjectSettings/ProjectVersion.txt") || is_unity_package(path) {
            Self::Unity
        } else if has("Cargo.toml") {
            Self::Rust
        } else if has("package.json") {
            Self::Web
        } else if has("pyproject.toml") || has("requirements.txt") {
            Self::Python
        } else if has("go.mod") {
            Self::Go
        } else {
            Self::Other
        }
    }

    /// The name used in the config.
    fn name(self) -> &'static str {
        match self {
            Self::Unity => "unity",
            Self::Rust => "rust",
            Self::Web => "web",
            Self::Python => "python",
            Self::Go => "go",
            Self::Other => "",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Unity => "view_in_ar",
            Self::Rust => "settings_suggest",
            Self::Web => "web",
            Self::Python | Self::Go => "code_blocks",
            Self::Other => "folder_code",
        }
    }
}

/// Both npm and Unity describe packages in `package.json`.
fn is_unity_package(path: &Path) -> bool {
    fs::read_to_string(path.join("package.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .is_some_and(|package| package.get("unity").is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_are_described() {
        let root = std::env::temp_dir().join(format!("chili-projects-{}", std::process::id()));
        let game = root.join("game");
        fs::create_dir_all(game.join("ProjectSettings")).unwrap();
        fs::write(game.join("ProjectSettings/ProjectVersion.txt"), "").unwrap();
        let tool = root.join("tool");
        fs::create_dir_all(&tool).unwrap();
        fs::create_dir_all(root.join(".hidden")).unwrap();
        fs::write(tool.join("Cargo.toml"), "").unwrap();
        let git = Command::new("git")
            .args(["init", "-q", "-b", "trunk"])
            .current_dir(&tool)
            .status();
        assert!(git.unwrap().success());

        let mut config = config::Projects {
            dirs: vec![root.to_string_lossy().into_owned()],
            ..Default::default()
        };
        config.sets.insert("unity".into(), vec!["editor".into()]);
        let mut items = scan(&config);
        items.sort_by(|a, b| a.title.cmp(&b.title));
        fs::remove_dir_all(&root).unwrap();

        assert_eq!(items.len(), 2);
        assert_eq!(items[0].tag, "unity");
        assert_eq!(items[0].run, ["editor"]);
        assert_eq!(items[0].count, None);
        assert!(items[1].detail.ends_with("trunk"));
        assert_eq!(items[1].count, Some(1));
        assert_eq!(items[1].run, [config.open]);
    }
}
