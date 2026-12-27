//! The screen of one computer in a window of another one, with its sound. The graphics card of the
//! one makes a video of it that is told frame by frame, and mpv shows it on the other.

use std::{os::fd::AsRawFd, path::Path, process::Stdio, time::Duration};

use anyhow::{Context, Result, ensure};
use chili_ipc::link::{Quality, RIM, Sound, Stream};
use tokio::{net::TcpStream, process::Command};

use crate::hyprland::Shown;

const RECORDER: &str = "gpu-screen-recorder";
const PLAYER: &str = "mpv";
/// Both ends of it, made for this. The two above are for a computer where it does not run.
const OWN: &str = "chili-view";
/// Pixels of a second that take a kilobit, at 60 frames.
const PIXELS: u64 = 10_000 / 60;
/// Kilobits in a second.
const RATES: [u32; 2] = [1_500, 50_000];
/// A computer that is so far away is not in the same house, and the way to it is narrow.
const FAR: u16 = 40;
/// What the compositor calls the window.
pub const WINDOW: &str = "chili-view";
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

/// Whether the program of the shell for screens runs. It does not when ffmpeg is missing, or is of
/// another version than it was made for.
pub fn own() -> bool {
    std::process::Command::new(OWN).arg("check").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Films this screen, without a rim of so many pixels. Its pieces come out of its output.
pub fn film(shown: &Shown, rim: i32, size: [u32; 2], rate: u32, stream: Stream) -> Command {
    let mut command = Command::new(OWN);
    let rim = (f64::from(rim) * f64::from(shown.size[0]) / f64::from(shown.place[2].max(1))).round();
    command
        .args(["film", "--output", &shown.name, "--size", &format!("{}x{}", size[0], size[1]), "--rim", &rim.to_string()])
        .args(["--frames", &stream.frames.clamp(10, 240).to_string(), "--rate", &rate.clamp(RATES[0], RATES[1]).to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .kill_on_drop(true);
    command
}

/// What is played here, as it is: two channels of 48000 numbers in a second.
pub fn listen(sink: Option<&str>) -> Command {
    let mut command = Command::new("parec");
    command
        .arg(format!("--device={}", sink.map_or("@DEFAULT_MONITOR@".to_owned(), |sink| format!("{sink}.monitor"))))
        .args(["--raw", "--format=s16le", "--rate=48000", "--channels=2", "--latency-msec=20", "--client-name=chili-shell"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    command
}

/// The window for these pieces.
pub fn show(name: &str, stream: Stream) -> Command {
    let mut command = Command::new(OWN);
    command.args(["show", "--name", name]).env("CHILI_STREAM", chosen(stream)).stdin(Stdio::piped()).stdout(Stdio::null()).kill_on_drop(true);
    command
}

/// And their sound.
pub fn play() -> Command {
    let mut command = Command::new(OWN);
    command.arg("sound").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true);
    command
}

/// What the menu shows as chosen.
fn chosen(stream: Stream) -> String {
    format!("{} {:?} {:?} {:?}", stream.frames, stream.quality, stream.sound, stream.screen).to_lowercase()
}

/// Does something once this is dropped, and also when the shell falls: it is done by another program,
/// which only waits for that.
struct Back(Option<std::process::Child>);

impl Back {
    fn new(words: &str) -> Result<Self> {
        use std::os::unix::process::CommandExt;
        let mut command = std::process::Command::new("sh");
        // What ends the shell does not end this one.
        command.args(["-c", &format!("trap '' TERM INT HUP; cat; {words}")]).process_group(0).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        Ok(Self(Some(command.spawn()?)))
    }

    /// The same, and waits until it is done.
    fn now(mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.wait();
        }
    }
}

impl Drop for Back {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            drop(child.stdin.take());
            std::thread::spawn(move || child.wait());
        }
    }
}

/// A screen that has no monitor: it is only seen on another computer.
pub struct Virtual {
    pub shown: Shown,
    size: [u32; 2],
    alone: bool,
    frames: u32,
    back: Back,
}

/// How the compositor calls it.
const EXTRA: &str = "chili";

/// The focused screen among those with a monitor.
pub fn monitor() -> Result<Shown> {
    crate::hyprland::focused_but(EXTRA)
}

impl Virtual {
    pub fn new(size: [u32; 2], frames: u32, alone: bool) -> Result<Self> {
        // The card films only even sides.
        let size = size.map(|side| side.clamp(320, 7680) / 2 * 2);
        let extra = crate::hyprland::extra(EXTRA)?;
        // Before anything is changed.
        let back = Back::new(&extra.back)?;
        let frames = frames.clamp(30, 240);
        let shown = extra.make(EXTRA, size, frames, alone)?;
        Ok(Self { shown, size, alone, frames, back })
    }

    pub fn is(&self, size: [u32; 2], frames: u32, alone: bool) -> bool {
        (self.size, self.frames, self.alone) == (size.map(|side| side.clamp(320, 7680) / 2 * 2), frames.clamp(30, 240), alone)
    }

    /// Everything is as it was once this returns.
    pub fn end(self) {
        self.back.now();
    }
}

/// The programs play to nobody here until this is dropped, and it is heard only there.
pub struct Elsewhere(#[allow(dead_code, reason = "it is only held")] Back);

impl Elsewhere {
    pub const SINK: &str = "chili-elsewhere";

    /// Begins as loud as the output here, or as loud as it can be, when there it is only a source like any other.
    pub fn new(full: bool) -> Result<Self> {
        let default = || pactl(&["get-default-sink"]).filter(|s| !s.is_empty()).context("there is no sound");
        let mut old = default()?;
        // The last one may be on its way out.
        for _ in 0..20 {
            if old != Self::SINK {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
            old = default()?;
        }
        ensure!(old != Self::SINK, "the sound is on another computer already");
        let plain: String = old.chars().filter(|c| c.is_ascii_alphanumeric() || "._-:@+".contains(*c)).collect();
        let loud = pactl(&["get-sink-volume", &old]).and_then(|v| v.split_whitespace().find(|w| w.ends_with('%')).map(str::to_owned));
        let module = pactl(&["load-module", "module-null-sink", &format!("sink_name={}", Self::SINK), "sink_properties=device.description=Another_computer"]).context("no other output for the sound")?;
        let module: u32 = module.parse().context("no other output for the sound")?;
        let back = Back::new(&format!("pactl set-default-sink {plain}; pactl unload-module {module}"))?;
        if let Some(loud) = loud.filter(|_| !full) {
            pactl(&["set-sink-volume", Self::SINK, &loud]);
        }
        pactl(&["set-default-sink", Self::SINK]).context("no other output for the sound")?;
        Ok(Self(back))
    }
}

pub fn can_show() -> Result<()> {
    ensure!(own() || found(RECORDER), "{RECORDER} is not installed there");
    Ok(())
}

pub fn can_view() -> Result<()> {
    ensure!(own() || found(PLAYER), "{PLAYER} is not installed");
    Ok(())
}

/// The rate that a video of this size needs, in kilobits.
pub fn rate(size: [u32; 2], ping: Option<u16>, quality: Quality) -> u32 {
    let whole = u64::from(size[0]) * u64::from(size[1]) / PIXELS;
    let wanted = match quality {
        Quality::Low => whole / 3,
        Quality::Medium => whole,
        Quality::High => whole.saturating_mul(5) / 2,
    };
    let rate = if ping.is_some_and(|ping| ping >= FAR) { wanted / 3 } else { wanted };
    u32::try_from(rate).unwrap_or(u32::MAX).clamp(RATES[0], RATES[1])
}

/// The part of a screen that is seen: all but its rim, which tells who sits there that it is seen.
fn part([x, y, w, h]: [i32; 4]) -> String {
    let rim = RIM as i32;
    format!("{}x{}+{}+{}", (w - 2 * rim).max(2), (h - 2 * rim).max(2), x + rim, y + rim)
}

/// Makes a video of a screen, no larger than the one it is seen on. It comes out of its output.
pub fn record(place: [i32; 4], size: [u32; 2], rate: u32, stream: Stream, pointer: bool) -> Command {
    let mut command = Command::new(RECORDER);
    let size = size.map(|side| side.clamp(320, 7680));
    command
        .args(["-w", "region", "-region", &part(place), "-s", &format!("{}x{}", size[0], size[1]), "-f", &stream.frames.clamp(10, 240).to_string()])
        .args(["-k", "h264", "-tune", "performance", "-fallback-cpu-encoding", "yes"])
        .args(["-bm", "cbr", "-q", &rate.clamp(RATES[0], RATES[1]).to_string()])
        .args(["-cursor", if pointer { "yes" } else { "no" }])
        // This one tells every frame at once, where others gather some.
        .args(["-c", "mpegts", "-v", "no", "-o", "/dev/stdout"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    match stream.sound {
        // The output is silent then, and so would be what is recorded there: it comes from the
        // programs themselves, from all but one that does not exist.
        Sound::Here => command.args(["-a", "app-inverse:chili-nobody", "-ac", "opus"]),
        Sound::Both => command.args(["-a", "default_output", "-ac", "opus"]),
        Sound::There => &mut command,
    };
    command
}

/// The pointer is not in the video until this is dropped.
pub struct Apart(i64);

fn apart() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| Path::new(&dir).join("chili-pointer-apart"))
}

impl Apart {
    /// Nothing if it is so already.
    pub fn new() -> Result<Option<Self>> {
        let was = crate::hyprland::pointer_apart()?;
        if was == 0 {
            return Ok(None);
        }
        std::fs::write(apart().context("XDG_RUNTIME_DIR is not set")?, was.to_string())?;
        crate::hyprland::set_pointer_apart(0)?;
        Ok(Some(Self(was)))
    }
}

impl Drop for Apart {
    fn drop(&mut self) {
        if let Err(error) = crate::hyprland::set_pointer_apart(self.0) {
            log::warn!("{error:#}");
        }
        if let Some(path) = apart() {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Gives back what a shell that fell has left changed.
pub fn restore() {
    unhush();
    if let Some(was) = apart().and_then(|path| std::fs::read_to_string(path).ok()).and_then(|was| was.trim().parse().ok()) {
        drop(Apart(was));
    }
}

fn pactl(words: &[&str]) -> Option<String> {
    let out = std::process::Command::new("pactl").args(words).env("LC_ALL", "C").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// The output of this computer is silent until this is dropped.
pub struct Hush(String);

fn hushed() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| Path::new(&dir).join("chili-hushed"))
}

impl Hush {
    /// Nothing if it is silent already: then it stays so.
    pub fn new() -> Option<Self> {
        let sink = pactl(&["get-default-sink"]).filter(|s| !s.is_empty())?;
        if pactl(&["get-sink-mute", &sink])? != "Mute: no" {
            return None;
        }
        // If the shell falls, the next one gives the sound back.
        std::fs::write(hushed()?, &sink).ok()?;
        pactl(&["set-sink-mute", &sink, "1"])?;
        Some(Self(sink))
    }
}

impl Drop for Hush {
    fn drop(&mut self) {
        pactl(&["set-sink-mute", &self.0, "0"]);
        if let Some(path) = hushed() {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Gives back the sound that a shell which fell has taken.
fn unhush() {
    if let Some(sink) = hushed().and_then(|path| std::fs::read_to_string(path).ok()) {
        drop(Hush(sink));
    }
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
pub fn picture(name: &str, script: &Path, stream: Stream) -> Command {
    let mut command = player(script);
    command
        .args(["--no-audio", "--untimed", "--hwdec=vulkan,auto-safe", "--swapchain-depth=1", "--vulkan-swap-mode=mailbox"])
        .args(["--no-osc", "--osd-level=0", "--no-input-default-bindings", "--force-window=immediate", "--fullscreen", &format!("--wayland-app-id={WINDOW}")])
        .arg(format!("--title={}", name.replace('$', "")))
        .arg("-")
        .env("CHILI_VIEW", name)
        .env("CHILI_STREAM", chosen(stream));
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
        let rate = |size, ping| super::rate(size, ping, Quality::Medium);
        let own = rate([1920, 1080], Some(3));
        assert!((12_000..13_000).contains(&own));
        assert!(rate([2560, 1440], None) > own);
        assert!(rate([1920, 1080], Some(80)) < own / 2);
        assert_eq!(rate([100, 100], None), RATES[0]);
        assert_eq!(rate([u32::MAX, u32::MAX], None), RATES[1]);
        let [low, high] = [Quality::Low, Quality::High].map(|q| super::rate([1920, 1080], None, q));
        assert!(low < own && own < high);
    }

    #[test]
    fn the_rim_is_left_out() {
        assert_eq!(part([0, 0, 2560, 1440]), "2550x1430+5+5");
        assert_eq!(part([-1920, 100, 1920, 1080]), "1910x1070+-1915+105");
    }
}
