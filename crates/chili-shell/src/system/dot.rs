//! What is under the pen in place of the arrow: themes of cursors that the shell makes and Hyprland
//! shows while the pen is near. One is a dot. The other has nothing in it, for the time when the
//! shell draws the dot itself together with its tail, see `trail.rs`. What a program draws under the
//! pen, like the size of a brush, stays.

use std::{
    env, fs, io,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{self, RecvTimeoutError, Sender},
    time::Duration,
};

use super::hyprland;

const DOT: &str = "chili-pen";
const CLEAR: &str = "chili-pen-clear";
/// Changed together with the look of the dot, for the files are made only once.
const LOOK: &str = "3";
/// The arrow comes back so long after the pen has gone: a hand that writes lifts it often.
const AWAY: Duration = Duration::from_millis(1500);
/// The sizes of the pictures, for screens with other scales as well.
const SIZES: [u32; 5] = [24, 30, 36, 48, 72];
/// Parts of the size of a cursor: the dot, and the dark rim that shows it on white.
const RADIUS: f32 = 0.125;
const RIM: f32 = 0.05;
/// The names programs and Hyprland ask for.
const SHAPES: &[&str] = &[
    "left_ptr", "arrow", "top_left_arrow", "pointer", "hand", "hand1", "hand2", "pointing_hand", "text", "xterm", "ibeam", "vertical-text",
    "crosshair", "cross", "tcross", "cell", "plus", "context-menu", "help", "question_arrow", "whats_this", "left_ptr_help", "progress", "left_ptr_watch",
    "half-busy", "wait", "watch", "alias", "link", "copy", "dnd-copy", "dnd-link", "dnd-move", "dnd-none", "dnd-ask", "dnd-no-drop", "move", "no-drop",
    "not-allowed", "crossed_circle", "forbidden", "circle", "grab", "openhand", "grabbing", "closedhand", "fleur", "all-scroll", "size_all", "all-resize",
    "e-resize", "n-resize", "ne-resize", "nw-resize", "s-resize", "se-resize", "sw-resize", "w-resize", "ew-resize", "ns-resize", "nesw-resize", "nwse-resize",
    "col-resize", "row-resize", "size_ver", "size_hor", "size_bdiag", "size_fdiag", "split_h", "split_v", "sb_h_double_arrow", "sb_v_double_arrow",
    "h_double_arrow", "v_double_arrow", "left_side", "right_side", "top_side", "bottom_side", "top_left_corner", "top_right_corner", "bottom_left_corner",
    "bottom_right_corner", "zoom-in", "zoom-out", "color-picker", "pencil",
];

/// How much of a point so far from the middle is inside a circle, with a soft edge.
fn inside(far: f32, radius: f32) -> f32 {
    (radius - far + 0.5).clamp(0.0, 1.0)
}

/// The picture as Xcursor wants it: ARGB, with the colour multiplied by its alpha.
fn picture(size: u32, clear: bool) -> Vec<u32> {
    if clear {
        return vec![0; (size * size) as usize];
    }
    let side = size as f32;
    let middle = (size / 2) as f32;
    let whole = |x: u32| x as f32 - middle;
    (0..size * size)
        .map(|i| {
            let far = whole(i % size).hypot(whole(i / size));
            let dot = inside(far, side * RADIUS);
            let alpha = dot + (1.0 - dot) * 0.55 * inside(far, side * (RADIUS + RIM));
            let light = (dot * 255.0).round() as u32;
            (alpha * 255.0).round() as u32 * 0x0100_0000 + light * 0x0001_0101
        })
        .collect()
}

/// The file of a cursor: a header, a table of the sizes, and the pictures.
fn cursor(clear: bool) -> Vec<u8> {
    const IMAGE: u32 = 0xfffd_0002;
    let mut words = vec![16, 0x0001_0000, SIZES.len() as u32];
    let mut place = 16 + 12 * SIZES.len() as u32;
    for size in SIZES {
        words.extend([IMAGE, size, place]);
        place += 36 + size * size * 4;
    }
    for size in SIZES {
        words.extend([36, IMAGE, size, 1, size, size, size / 2, size / 2, 0]);
        words.extend(picture(size, clear));
    }
    let mut file = b"Xcur".to_vec();
    file.extend(words.into_iter().flat_map(u32::to_le_bytes));
    file
}

fn make(dir: &Path, clear: bool) -> io::Result<()> {
    let mark = dir.join("look");
    if fs::read_to_string(&mark).is_ok_and(|look| look == LOOK) {
        return Ok(());
    }
    let cursors = dir.join("cursors");
    fs::create_dir_all(&cursors)?;
    fs::write(dir.join("index.theme"), "[Icon Theme]\nName=Chili pen\nComment=The dot under the pen, made by chili-shell\n")?;
    fs::write(cursors.join("default"), cursor(clear))?;
    for shape in SHAPES {
        match symlink("default", cursors.join(shape)) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
            _ => {}
        }
    }
    fs::write(mark, LOOK)
}

fn home(theme: &str) -> Option<PathBuf> {
    let data = env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    Some(data.or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".local/share")))?.join("icons").join(theme))
}

/// Tells the next shell that this one fell with the dot on: there is the cursor to bring back.
fn mark() -> Option<PathBuf> {
    env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("chili-shell-dot"))
}

/// The cursor of the user: its theme and its size.
fn usual() -> (String, u32) {
    let setting = |key: &str| {
        let answer = Command::new("gsettings").args(["get", "org.gnome.desktop.interface", key]).output().ok()?;
        let text = String::from_utf8(answer.stdout).ok()?;
        Some(text.trim().trim_matches('\'').to_owned()).filter(|t| !t.is_empty())
    };
    let variable = |name: &str| env::var(name).ok().filter(|t| !t.is_empty());
    let theme = setting("cursor-theme").filter(|t| t != DOT && t != CLEAR).or_else(|| variable("XCURSOR_THEME")).unwrap_or_else(|| "default".into());
    let size = variable("XCURSOR_SIZE").or_else(|| setting("cursor-size")).and_then(|s| s.parse().ok()).unwrap_or(24);
    (theme, size)
}

/// What is wanted under the pen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Under {
    Arrow,
    Dot,
    Nothing,
}

impl Under {
    fn theme(self) -> Option<&'static str> {
        match self {
            Self::Arrow => None,
            Self::Dot => Some(DOT),
            Self::Nothing => Some(CLEAR),
        }
    }
}

/// Waits for the pen, and changes the cursor with it.
pub fn spawn() -> Sender<Under> {
    let (sender, pens) = mpsc::channel();
    chili_services::keep::thread("dot", move || {
        // The arrow to bring back, while there is something else.
        let mut arrow = mark().and_then(|m| fs::read_to_string(m).ok()).and_then(|text| {
            let (size, theme) = text.split_once(' ')?;
            Some((theme.to_owned(), size.parse().ok()?))
        });
        let mut shown = None;
        let mut wanted = Under::Arrow;
        loop {
            let waits = arrow.is_some() && wanted == Under::Arrow;
            match if waits { pens.recv_timeout(AWAY) } else { pens.recv().map_err(RecvTimeoutError::from) } {
                Ok(under) => wanted = under,
                Err(RecvTimeoutError::Timeout) => {
                    if let Some((theme, size)) = arrow.take() {
                        hyprland::cursor(&theme, size);
                        if let Some(mark) = mark() {
                            let _ = fs::remove_file(mark);
                        }
                    }
                    shown = None;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let Some(theme) = wanted.theme().filter(|theme| shown != Some(*theme)) else { continue };
            let Some(dir) = home(theme) else { continue };
            if let Err(error) = make(&dir, theme == CLEAR) {
                log::warn!("no dot for the pen: {error}");
                continue;
            }
            let (_, size) = arrow.get_or_insert_with(|| {
                let (theme, size) = usual();
                if let Some(mark) = mark() {
                    let _ = fs::write(mark, format!("{size} {theme}"));
                }
                (theme, size)
            });
            hyprland::cursor(theme, *size);
            shown = Some(theme);
        }
    });
    sender
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dot_is_in_the_middle() {
        for size in SIZES {
            let picture = picture(size, false);
            let at = |x: u32, y: u32| picture[(y * size + x) as usize];
            assert_eq!(at(size / 2, size / 2), 0xffff_ffff);
            assert_eq!(at(0, 0), 0);
            assert_eq!(at(size / 2 + 2, size / 2), at(size / 2 - 2, size / 2));
        }
        assert_eq!(cursor(false).len() as u32, 16 + SIZES.iter().map(|s| 12 + 36 + s * s * 4).sum::<u32>());
    }
}
