//! Programs the shell runs for some modes: the night light, the recorder of the screen and screenshots.

use std::{
    path::Path,
    process::{Child, Command},
    time::Instant,
};

pub fn found(tool: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| std::env::split_paths(&paths).any(|dir| Path::new(&dir).join(tool).is_file()))
}

pub struct Tools {
    pub has_night: bool,
    pub has_recorder: bool,
    night: Option<Child>,
    recorder: Option<(Child, Instant)>,
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            has_night: found("hyprsunset"),
            has_recorder: found("gpu-screen-recorder"),
            night: None,
            recorder: None,
        }
    }
}

fn alive(child: &mut Option<Child>) -> bool {
    if let Some(running) = child
        && matches!(running.try_wait(), Ok(None))
    {
        return true;
    }
    *child = None;
    false
}

impl Tools {
    pub fn night(&mut self) -> bool {
        alive(&mut self.night)
    }

    pub fn set_night(&mut self, on: bool) {
        if on == self.night() {
            return;
        }
        if on {
            self.night = Command::new("hyprsunset").args(["--temperature", "4200"]).spawn().ok();
        } else if let Some(mut child) = self.night.take() {
            // It gives the colours back when it is asked to end.
            unsafe {
                libc::kill(child.id() as i32, libc::SIGTERM);
            }
            let _ = child.wait();
        }
    }

    /// Since when it records, if it does.
    pub fn recording(&mut self) -> Option<Instant> {
        let mut child = self.recorder.as_mut().map(|(c, _)| c);
        let running = child.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None)));
        if !running {
            self.recorder = None;
        }
        self.recorder.as_ref().map(|(_, at)| *at)
    }

    /// Starts to record the output, or stops: the video goes into the folder of videos.
    pub fn toggle_recording(&mut self, output: &str) {
        if self.recording().is_some() {
            if let Some((child, _)) = &self.recorder {
                unsafe {
                    libc::kill(child.id() as i32, libc::SIGINT);
                }
            }
            return;
        }
        let name = {
            let now = super::time::now();
            format!("{}-{:02}-{:02}_{:02}-{:02}-{:02}", now.year, now.month, now.day, now.hour, now.minute, now.second)
        };
        let script = r#"dir="$(xdg-user-dir VIDEOS 2>/dev/null || echo "$HOME/Videos")"; mkdir -p "$dir"; exec gpu-screen-recorder -w "$1" -f 60 -a default_output -o "$dir/$2.mp4""#;
        if let Ok(child) = Command::new("sh").args(["-c", script, "sh", output, &name]).spawn() {
            self.recorder = Some((child, Instant::now()));
        }
    }
}

impl Drop for Tools {
    fn drop(&mut self) {
        self.set_night(false);
    }
}

/// Saves a screenshot and opens it for drawing, or only saves and copies it without an editor.
const SHOT: &str = r#"
dir="$(xdg-user-dir PICTURES 2>/dev/null || echo "$HOME/Pictures")/Screenshots"
file="$dir/$(date +%Y-%m-%d_%H-%M-%S).png"
if [ "$1" = region ]; then
    area="$(slurp)" || exit 0
    set -- -g "$area"
else
    set -- -o "$2"
fi
mkdir -p "$dir"
if command -v satty >/dev/null; then
    grim "$@" - | satty --filename - --output-filename "$file" --copy-command wl-copy --early-exit
elif command -v swappy >/dev/null; then
    grim "$@" - | swappy -f - -o "$file"
else
    grim "$@" "$file" && wl-copy -t image/png < "$file"
fi
"#;

/// Takes a screenshot of a part of the screen or of the whole output, after the panels have left.
pub fn screenshot(area: chili_ipc::Area, output: String) {
    let area = match area {
        chili_ipc::Area::Region => "region",
        chili_ipc::Area::Screen => "screen",
    };
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(220));
        super::apps::start(&["sh".into(), "-c".into(), SHOT.into(), "sh".into(), area.into(), output], None);
    });
}
