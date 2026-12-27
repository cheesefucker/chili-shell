//! The two ends of a screen that is seen on another computer. `film` makes a video of a screen, also
//! of one that has no monitor, `show` is the window it is seen in, and `sound` lets it be heard. They
//! only read and write: who is on the other side is a matter of the shell.
//!
//! It is a program of its own because of ffmpeg: when a new version of it does not fit any more, the
//! shell still starts.

mod av;
mod film;
mod menu;
mod show;
mod sound;
mod wayland;

use std::collections::HashMap;

use anyhow::{Context, Result, bail, ensure};

fn pair(text: &str) -> Option<[i32; 2]> {
    let (w, h) = text.split_once('x')?;
    Some([w.parse().ok()?, h.parse().ok()?])
}

fn main() -> Result<()> {
    // SAFETY: nothing else runs yet. The card knows better what it needs than a variable for another one.
    unsafe {
        std::env::remove_var("LIBVA_DRIVER_NAME");
        // It does not outlive the shell.
        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
    }
    let mut words = std::env::args().skip(1);
    let what = words.next().unwrap_or_default();
    let mut said = HashMap::new();
    while let Some(name) = words.next() {
        said.insert(name.trim_start_matches("--").to_owned(), words.next().unwrap_or_default());
    }
    let word = |name: &str| said.get(name).cloned().with_context(|| format!("--{name} is missing"));
    let number = |name: &str| word(name)?.parse::<u32>().with_context(|| format!("--{name} is no number"));
    match what.as_str() {
        "film" => {
            let most = pair(&word("size")?).context("--size is no size")?;
            ensure!(most.iter().all(|v| (64..=8192).contains(v)), "--size is no size");
            film::run(&film::Want { output: word("output")?, most, frames: number("frames")?.clamp(1, 240), rate: number("rate")?.max(100), rim: number("rim").unwrap_or(0) })
        }
        "show" => show::run(&word("name")?),
        "sound" => sound::run(),
        // That it runs says that all its libraries are there.
        "check" => Ok(()),
        _ => bail!("film, show or sound"),
    }
}
