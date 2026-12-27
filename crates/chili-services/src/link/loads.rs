//! The files the pointer carries to another computer. They lie in the cache there, so that whatever
//! program they are dropped on finds them, and go to the downloads when none has taken them.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use anyhow::{Context, Result, ensure};
use chili_ipc::link::{Load, Thing};
use tokio::{
    fs,
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    process::Command,
    time::timeout,
};

/// More files than that are better packed first.
const MOST: usize = 10_000;
/// Letters of a text or of a page.
const LETTERS: usize = 4 * 1024 * 1024;
/// The other one says nothing for so long.
const STUCK: Duration = Duration::from_secs(20);
/// A program may look at a file again some days after it was dropped there.
const STAYS: Duration = Duration::from_secs(7 * 24 * 60 * 60);

pub fn cache() -> Result<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let base = base.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".cache"))).context("HOME is not set")?;
    Ok(base.join("chili-shell/carried"))
}

/// The folder of a load. Its number was looked at with `fits`.
pub fn place(id: &str) -> Result<PathBuf> {
    Ok(cache()?.join(&id[..16]))
}

/// Those of old loads go.
pub fn sweep() {
    let Ok(all) = cache().and_then(|dir| Ok(std::fs::read_dir(dir)?)) else { return };
    for dir in all.flatten() {
        let old = dir.metadata().and_then(|m| m.modified()).is_ok_and(|at| SystemTime::now().duration_since(at).is_ok_and(|d| d > STAYS));
        if old {
            let _ = std::fs::remove_dir_all(dir.path());
        }
    }
}

/// What is there to be carried, and where it lies.
pub fn survey(paths: &[String]) -> Result<Vec<(Thing, PathBuf)>> {
    let mut all = Vec::new();
    let mut names = HashSet::new();
    for path in paths {
        let path = PathBuf::from(path);
        let name = path.file_name().context("it has no name")?.to_string_lossy().into_owned();
        // Two of different folders may have the same name.
        let mut own = name.clone();
        for count in 1.. {
            if names.insert(own.clone()) {
                break;
            }
            own = format!("{count} {name}");
        }
        let about = std::fs::metadata(&path).with_context(|| path.display().to_string())?;
        add(&mut all, own, path, &about)?;
    }
    Ok(all)
}

fn add(all: &mut Vec<(Thing, PathBuf)>, name: String, path: PathBuf, about: &std::fs::Metadata) -> Result<()> {
    ensure!(all.len() < MOST, "more than {MOST} files");
    if about.is_dir() {
        all.push((Thing { name: name.clone(), size: 0, folder: true }, path.clone()));
        for one in std::fs::read_dir(&path).with_context(|| path.display().to_string())? {
            let one = one?;
            // A link inside of a folder may lead anywhere, and back into it.
            let about = one.metadata()?;
            if about.is_dir() || about.is_file() {
                add(all, format!("{name}/{}", one.file_name().to_string_lossy()), one.path(), &about)?;
            }
        }
    } else if about.is_file() {
        all.push((Thing { name, size: about.len(), folder: false }, path));
    }
    Ok(())
}

/// It comes from another computer, and must not leave its folder.
pub fn fits(load: &Load) -> Result<()> {
    ensure!(load.id.len() == 64 && load.id.bytes().all(|b| b.is_ascii_hexdigit()), "a wrong load");
    ensure!(load.files.len() <= MOST, "too many files");
    ensure!([&load.text, &load.html, &load.link, &load.title].iter().all(|t| t.len() <= LETTERS), "too long a text");
    let plain = |part: &str| !part.is_empty() && part.len() <= 255 && part != "." && part != ".." && !part.chars().any(char::is_control);
    let mut names = HashSet::new();
    ensure!(load.files.iter().all(|f| f.name.len() <= 4000 && f.name.split('/').all(plain) && names.insert(&f.name)), "a wrong name of a file");
    Ok(())
}

/// What a program is told of: the files themselves, and the folders without what is in them.
pub fn tops(dir: &Path, files: &[Thing]) -> Vec<String> {
    files.iter().filter(|f| !f.name.contains('/')).map(|f| dir.join(&f.name).to_string_lossy().into_owned()).collect()
}

pub async fn give(files: &[(Thing, PathBuf)], to: &mut (impl AsyncWrite + Unpin)) -> Result<()> {
    for (thing, path) in files.iter().filter(|(t, _)| !t.folder) {
        let file = fs::File::open(path).await.with_context(|| path.display().to_string())?;
        // One that grows meanwhile goes as it was, and one that shrinks can not go.
        let gone = tokio::io::copy(&mut file.take(thing.size), to).await?;
        ensure!(gone == thing.size, "{} has changed on the way", thing.name);
    }
    to.flush().await?;
    Ok(())
}

/// Writes the files as they come, and tells how much of them is here.
pub async fn take(files: &[Thing], dir: &Path, from: &mut (impl AsyncRead + Unpin), tell: impl Fn(f32)) -> Result<()> {
    fs::create_dir_all(dir).await?;
    let whole = files.iter().map(|f| f.size).fold(0u64, u64::saturating_add).max(1);
    let mut here = 0;
    let mut bytes = vec![0; 256 * 1024];
    for thing in files {
        let path = dir.join(&thing.name);
        if thing.folder {
            fs::create_dir_all(&path).await?;
            continue;
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).await?;
        }
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&path).await?;
        let mut left = thing.size;
        while left > 0 {
            let most = bytes.len().min(usize::try_from(left).unwrap_or(usize::MAX));
            let got = timeout(STUCK, from.read(&mut bytes[..most])).await.context("the connection is stuck")??;
            ensure!(got > 0, "{} was cut off", thing.name);
            file.write_all(&bytes[..got]).await?;
            left -= got as u64;
            here += got as u64;
            tell(here as f32 / whole as f32);
        }
        file.flush().await?;
    }
    Ok(())
}

/// Moves all of it to this folder, and tells the names it has there.
pub async fn keep(from: &Path, to: &Path) -> Result<Vec<PathBuf>> {
    let mut names = Vec::new();
    let mut all = fs::read_dir(from).await?;
    while let Some(one) = all.next_entry().await? {
        let name = one.file_name().to_string_lossy().into_owned();
        let free = (0..1000).map(|count| to.join(if count == 0 { name.clone() } else { format!("{count} {name}") })).find(|p| p.symlink_metadata().is_err());
        let free = free.context("there are too many files with this name")?;
        // It may be another disk.
        let moved = Command::new("mv").args(["-n", "-T", "--"]).arg(one.path()).arg(&free).status().await?;
        ensure!(moved.success() && one.path().symlink_metadata().is_err(), "{name} can not be moved");
        names.push(free);
    }
    let _ = fs::remove_dir(from).await;
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(names: &[&str]) -> Load {
        let files = names.iter().map(|n| Thing { name: (*n).into(), ..Thing::default() }).collect();
        Load { id: "a".repeat(64), files, ..Load::default() }
    }

    #[test]
    fn a_load_stays_in_its_folder() {
        assert!(fits(&load(&["a", "a/.git", "b.txt"])).is_ok());
        for name in ["../a", "/etc/a", "a//b", "a/..", "", "a\n"] {
            assert!(fits(&load(&[name])).is_err(), "{name:?}");
        }
        assert!(fits(&load(&["a", "a"])).is_err());
        assert!(fits(&Load { id: "../../".into(), ..Load::default() }).is_err());
        assert_eq!(tops(Path::new("/c"), &load(&["a", "a/b", "c"]).files), ["/c/a", "/c/c"]);
    }

    #[tokio::test]
    async fn a_folder_goes_over_whole() {
        let base = std::env::temp_dir().join(format!("chili-loads-{}", std::process::id()));
        let from = base.join("from/folder");
        std::fs::create_dir_all(from.join("in")).unwrap();
        std::fs::write(from.join("in/b"), "bcd").unwrap();
        std::fs::write(from.join("a"), "").unwrap();
        std::os::unix::fs::symlink("/", from.join("out")).unwrap();
        std::fs::write(base.join("folder"), "other").unwrap();
        let paths = [from, base.join("folder")].map(|p| p.to_string_lossy().into_owned());
        let all = survey(&paths).unwrap();
        let things: Vec<Thing> = all.iter().map(|(t, _)| t.clone()).collect();
        assert_eq!(things.len(), 5, "{things:?}");
        assert!(things.iter().any(|t| t.name == "1 folder"));
        let mut bytes = Vec::new();
        give(&all, &mut bytes).await.unwrap();
        let there = base.join("there");
        take(&things, &there, &mut &bytes[..], |_| {}).await.unwrap();
        assert_eq!(std::fs::read(there.join("folder/in/b")).unwrap(), b"bcd");
        assert!(take(&things, &base.join("half"), &mut &bytes[..4], |_| {}).await.is_err());
        // What nobody took does not write over anything.
        let kept = base.join("kept");
        std::fs::create_dir_all(kept.join("folder")).unwrap();
        let names = keep(&there, &kept).await.unwrap();
        assert_eq!(names.len(), 2);
        assert!(!there.exists() && names.iter().all(|n| n.exists() && *n != kept.join("folder")));
        std::fs::remove_dir_all(base).unwrap();
    }
}
