//! The screen of one computer in a window of another one, with its sound. The graphics card of the
//! one makes a video of it that is told frame by frame, and mpv shows it on the other.

use std::{os::fd::AsRawFd, path::Path, process::Stdio, time::Duration};

use anyhow::{Context, Result, ensure};
use tokio::{net::TcpStream, process::Command};

const RECORDER: &str = "gpu-screen-recorder";
const PLAYER: &str = "mpv";
/// More than most screens show: some frames are always on the way, and so they are there sooner.
const FRAMES: u32 = 120;
/// Pixels of a second that take a kilobit, at 60 frames.
const PIXELS: u64 = 10_000 / 60;
/// Kilobits in a second.
const RATES: [u32; 2] = [1_500, 50_000];
/// A computer that is so far away is not in the same house, and the way to it is narrow.
const FAR: u16 = 40;
/// More than that does not wait on the way: what is late is of no use.
static WAITS: libc::c_int = 256 * 1024;
/// The first frame comes within this time.
pub const BEGINS: Duration = Duration::from_secs(12);
/// Nothing goes out for so long.
pub const STUCK: Duration = Duration::from_secs(10);
/// How the window plays.
const SCRIPT: &str = include_str!("screen.lua");

fn found(tool: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(tool).is_file()))
}

pub fn can_show() -> Result<()> {
    ensure!(found(RECORDER), "{RECORDER} is not installed there");
    Ok(())
}

pub fn can_view() -> Result<()> {
    ensure!(found(PLAYER), "{PLAYER} is not installed");
    Ok(())
}

/// The rate that a video of this size needs, in kilobits.
pub fn rate(size: [u32; 2], ping: Option<u16>) -> u32 {
    let whole = u64::from(size[0]) * u64::from(size[1]) / PIXELS;
    let rate = if ping.is_some_and(|ping| ping >= FAR) { whole / 3 } else { whole };
    u32::try_from(rate).unwrap_or(u32::MAX).clamp(RATES[0], RATES[1])
}

/// Makes a video of a screen, no larger than the one it is seen on. It comes out of its output.
pub fn record(screen: &str, size: [u32; 2], rate: u32) -> Command {
    let mut command = Command::new(RECORDER);
    let size = size.map(|side| side.clamp(320, 7680));
    command
        .args(["-w", screen, "-s", &format!("{}x{}", size[0], size[1]), "-f", &FRAMES.to_string()])
        .args(["-k", "h264", "-tune", "performance", "-fallback-cpu-encoding", "yes"])
        .args(["-bm", "cbr", "-q", &rate.clamp(RATES[0], RATES[1]).to_string()])
        .args(["-a", "default_output", "-ac", "opus"])
        // This one tells every frame at once, where others gather some.
        .args(["-c", "mpegts", "-v", "no", "-o", "/dev/stdout"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    command
}

/// What the picture and the sound have in common. Both get the whole video at their input, and read
/// nothing of what the user has set for films.
fn player(script: &Path) -> Command {
    let mut command = Command::new(PLAYER);
    command
        .args(["--no-config", "--load-scripts=no", "--ytdl=no", "--no-terminal", "--profile=low-latency"])
        .args(["--demuxer=lavf", "--demuxer-lavf-format=mpegts"])
        // The profile looks only at the beginning, and of this kind of video it would show one frame.
        .args(["--demuxer-lavf-probe-info=yes", "--demuxer-lavf-analyzeduration=0.3"])
        .arg(format!("--script={}", script.display()))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    command
}

/// The window. Every frame is seen as soon as it is here, and waits neither for the sound nor for
/// the frames before it.
pub fn picture(name: &str, script: &Path) -> Command {
    let mut command = player(script);
    command
        .args(["--no-audio", "--untimed", "--hwdec=vulkan,auto-safe", "--swapchain-depth=1", "--vulkan-swap-mode=mailbox"])
        .args(["--no-osc", "--osd-level=0", "--no-input-default-bindings", "--force-window=immediate", "--fullscreen", "--wayland-app-id=chili-view"])
        .arg(format!("--title={}", name.replace('$', "")))
        .arg("-")
        .env("CHILI_VIEW", name);
    command
}

/// The sound has a player of its own: it needs a buffer, or it stumbles all the time.
pub fn sound(script: &Path) -> Command {
    let mut command = player(script);
    // It reads all that comes, so that it knows how late it is.
    command.args(["--no-video", "--force-window=no", "--audio-buffer=0.1", "--demuxer-readahead-secs=10", "-"]).env_remove("CHILI_VIEW");
    command
}

/// Lays the script where only this user can write.
pub fn script() -> Result<std::path::PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR is not set")?;
    let path = Path::new(&runtime).join("chili-view.lua");
    std::fs::write(&path, SCRIPT)?;
    Ok(path)
}

/// Keeps little on the way.
pub fn hurry(stream: &TcpStream) {
    // SAFETY: the socket is open, and the number lives through the call.
    let set = unsafe {
        libc::setsockopt(stream.as_raw_fd(), libc::SOL_SOCKET, libc::SO_SNDBUF, (&raw const WAITS).cast(), size_of_val(&WAITS) as libc::socklen_t)
    };
    if set != 0 {
        log::debug!("the screen may be late: {}", std::io::Error::last_os_error());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_larger_screen_needs_more_and_a_far_one_gets_less() {
        let own = rate([1920, 1080], Some(3));
        assert!((12_000..13_000).contains(&own));
        assert!(rate([2560, 1440], None) > own);
        assert!(rate([1920, 1080], Some(80)) < own / 2);
        assert_eq!(rate([100, 100], None), RATES[0]);
        assert_eq!(rate([u32::MAX, u32::MAX], None), RATES[1]);
    }
}
