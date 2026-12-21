use std::{collections::HashSet, ffi::OsString, fs, path::Path, sync::Arc};

use anyhow::{Context, Result};
use chili_ipc::Event;
use inotify::{Inotify, WatchMask};

use crate::{config::Config, hub::Hub, palette, programs};

/// Reloads the config whenever it is saved. Directories are watched instead of the
/// file because editors replace it, and the symlink target because dotfiles are linked.
pub fn run(path: &Path, hub: &Arc<Hub>) -> Result<()> {
    let mut inotify = Inotify::init()?;
    let mut names: HashSet<OsString> = HashSet::new();
    for file in [Some(path.to_path_buf()), fs::canonicalize(path).ok()]
        .into_iter()
        .flatten()
    {
        let dir = file.parent().context("config path has no directory")?;
        fs::create_dir_all(dir)?;
        inotify.watches().add(
            dir,
            WatchMask::CLOSE_WRITE | WatchMask::MOVED_TO | WatchMask::CREATE | WatchMask::DELETE,
        )?;
        names.extend(file.file_name().map(OsString::from));
    }

    let mut buffer = [0; 4096];
    loop {
        let touched = inotify
            .read_events_blocking(&mut buffer)?
            .any(|event| event.name.is_some_and(|name| names.contains(name)));
        if touched {
            match Config::load(path) {
                Ok(config) => {
                    hub.set_config(config);
                    palette::refresh(hub);
                    programs::refresh(hub, false);
                }
                Err(error) => {
                    log::error!("{error:#}; keeping the previous config");
                    let message = format!("{error:#}");
                    if let Err(error) = hub.send(&Event::Error { message }) {
                        log::debug!("{error}");
                    }
                }
            }
        }
    }
}
