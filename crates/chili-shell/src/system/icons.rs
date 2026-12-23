//! Icons of programs from the icon theme, found and decoded away from the screen.

use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
    sync::mpsc,
};

/// Pixels ready for a texture: premultiplied, in the order of `B8G8R8A8`.
#[derive(Clone)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// One folder of a theme.
#[derive(Debug, Clone)]
struct Folder {
    path: String,
    size: u32,
    scale: u32,
    scalable: bool,
    min: u32,
    max: u32,
}

#[derive(Debug, Clone, Default)]
struct Theme {
    roots: Vec<PathBuf>,
    folders: Vec<Folder>,
    inherits: Vec<String>,
}

fn bases() -> Vec<PathBuf> {
    let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let mut bases = vec![
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"))
            .join("icons"),
        home.join(".icons"),
    ];
    let shared = env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    bases.extend(shared.split(':').filter(|d| !d.is_empty()).map(|d| Path::new(d).join("icons")));
    bases
}

fn read_theme(name: &str, bases: &[PathBuf]) -> Option<Theme> {
    let roots: Vec<PathBuf> = bases.iter().map(|b| b.join(name)).filter(|p| p.is_dir()).collect();
    let index = roots.iter().find_map(|r| fs::read_to_string(r.join("index.theme")).ok())?;
    let mut theme = Theme {
        roots,
        ..Theme::default()
    };
    let mut section = String::new();
    let mut folders: HashMap<String, Folder> = HashMap::new();
    let mut listed = Vec::new();
    for line in index.lines() {
        let line = line.trim();
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name.to_owned();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if section == "Icon Theme" {
            match key {
                "Inherits" => theme.inherits = value.split(',').map(|s| s.trim().to_owned()).collect(),
                "Directories" | "ScaledDirectories" => {
                    listed.extend(value.split(',').map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()))
                }
                _ => {}
            }
            continue;
        }
        let folder = folders.entry(section.clone()).or_insert(Folder {
            path: section.clone(),
            size: 0,
            scale: 1,
            scalable: false,
            min: 0,
            max: 0,
        });
        let number = value.parse::<u32>().unwrap_or(0);
        match key {
            "Size" => folder.size = number,
            "Scale" => folder.scale = number.max(1),
            "MinSize" => folder.min = number,
            "MaxSize" => folder.max = number,
            "Type" => folder.scalable = value == "Scalable",
            _ => {}
        }
    }
    theme.folders = listed.iter().filter_map(|name| folders.get(name).cloned()).collect();
    for f in &mut theme.folders {
        if f.min == 0 {
            f.min = f.size;
        }
        if f.max == 0 {
            f.max = if f.scalable { 512 } else { f.size };
        }
    }
    Some(theme)
}

/// Finds files of icons, theme after theme.
pub struct Finder {
    bases: Vec<PathBuf>,
    chain: Vec<Theme>,
}

impl Finder {
    pub fn new(theme: &str) -> Self {
        let bases = bases();
        let mut chain = Vec::new();
        let mut queue = vec![theme.to_owned()];
        let mut seen = Vec::new();
        while let Some(name) = queue.pop() {
            if seen.contains(&name) {
                continue;
            }
            seen.push(name.clone());
            if let Some(theme) = read_theme(&name, &bases) {
                for parent in theme.inherits.iter().rev() {
                    queue.push(parent.clone());
                }
                chain.push(theme);
            }
        }
        if !seen.iter().any(|n| n == "hicolor")
            && let Some(theme) = read_theme("hicolor", &bases)
        {
            chain.push(theme);
        }
        // The chosen theme may be not installed or not have everything: then any that is there.
        for name in ["breeze-dark", "breeze", "Adwaita", "AdwaitaLegacy"] {
            if !seen.iter().any(|n| n == name)
                && let Some(theme) = read_theme(name, &bases)
            {
                chain.push(theme);
            }
        }
        Self { bases, chain }
    }

    /// The file of an icon for `size` pixels.
    pub fn find(&self, name: &str, size: u32) -> Option<PathBuf> {
        if name.starts_with('/') {
            return Path::new(name).is_file().then(|| PathBuf::from(name));
        }
        for theme in &self.chain {
            let mut best: Option<(u32, PathBuf)> = None;
            for folder in &theme.folders {
                let fits = folder.scalable && (folder.min..=folder.max).contains(&size);
                let distance = if fits {
                    0
                } else {
                    let have = folder.size * folder.scale;
                    // Bigger pictures shrink better than small ones grow.
                    if have >= size { have - size } else { (size - have) * 4 }
                };
                if best.as_ref().is_some_and(|(d, _)| *d <= distance) {
                    continue;
                }
                for root in &theme.roots {
                    for ending in ["svg", "png"] {
                        let path = root.join(&folder.path).join(format!("{name}.{ending}"));
                        if path.is_file() {
                            best = Some((distance, path));
                            break;
                        }
                    }
                    if best.as_ref().is_some_and(|(d, _)| *d == distance) {
                        break;
                    }
                }
            }
            if let Some((_, path)) = best {
                return Some(path);
            }
        }
        for base in self.bases.iter().map(|b| b.with_file_name("pixmaps")).chain([PathBuf::from("/usr/share/pixmaps")]) {
            for ending in ["svg", "png"] {
                let path = base.join(format!("{name}.{ending}"));
                if path.is_file() {
                    return Some(path);
                }
            }
        }
        None
    }
}

fn premultiply_bgra(rgba: &mut [u8], premultiplied: bool) {
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3] as u32;
        let (r, g, b) = if premultiplied {
            (px[0], px[1], px[2])
        } else {
            (
                ((px[0] as u32 * a + 127) / 255) as u8,
                ((px[1] as u32 * a + 127) / 255) as u8,
                ((px[2] as u32 * a + 127) / 255) as u8,
            )
        };
        px[0] = b;
        px[1] = g;
        px[2] = r;
    }
}

fn svg(path: &Path, size: u32) -> Option<Picture> {
    let data = fs::read(path).ok()?;
    let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default()).ok()?;
    let view = tree.size();
    let scale = size as f32 / view.width().max(view.height());
    let width = (view.width() * scale).round().max(1.0) as u32;
    let height = (view.height() * scale).round().max(1.0) as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let mut pixels = pixmap.take();
    premultiply_bgra(&mut pixels, true);
    Some(Picture {
        width,
        height,
        pixels,
    })
}

pub fn png(path: &Path) -> Option<Picture> {
    let file = fs::File::open(path).ok()?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buffer).ok()?;
    let bytes = &buffer[..info.buffer_size()];
    let mut pixels = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::GrayscaleAlpha => bytes
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Rgb => bytes.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::Grayscale => bytes.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    premultiply_bgra(&mut pixels, false);
    Some(Picture {
        width: info.width,
        height: info.height,
        pixels,
    })
}

/// Added to a size: the picture is cut like a screen, 16 to 9, and not square.
const WIDE: u32 = 1 << 31;

/// Reads a picture of an icon, `size` pixels across.
pub fn load(path: &Path, size: u32) -> Option<Picture> {
    if size & WIDE != 0 {
        let width = size & !WIDE;
        return super::picture::cover(path, width, (width * 9).div_ceil(16));
    }
    match path.extension().and_then(|e| e.to_str()) {
        Some("svg") | Some("svgz") => svg(path, size),
        Some("png") => png(path),
        // Covers and photos: cut square to the size asked.
        Some("jpg" | "jpeg" | "webp") => super::picture::cover(path, size, size),
        _ => None,
    }
}

/// The name of the icon theme of the desktop.
pub fn theme_name() -> String {
    std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "icon-theme"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().trim_matches('\'').to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "hicolor".into())
}

/// Asks for icons and gets them back as messages, decoded on a thread of its own.
pub struct Loader {
    ask: mpsc::Sender<(String, u32)>,
}

impl Loader {
    pub fn spawn(send: impl Fn(String, u32, Option<Picture>) + Send + 'static) -> Self {
        let (ask, asked) = mpsc::channel::<(String, u32)>();
        std::thread::Builder::new()
            .name("chili-icons".into())
            .spawn(move || {
                let finder = Finder::new(&theme_name());
                for (name, size) in asked {
                    let picture = finder.find(&name, size).and_then(|path| load(&path, size));
                    if picture.is_none() {
                        log::debug!("no icon {name}");
                    }
                    send(name, size, picture);
                }
            })
            .expect("a thread for icons");
        Self { ask }
    }

    pub fn ask(&self, name: &str, size: u32) {
        let _ = self.ask.send((name.to_owned(), size));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_and_reads_icons_of_this_machine() {
        let finder = Finder::new(&theme_name());
        for name in ["firefox", "org.gnome.Nautilus", "utilities-terminal", "application-x-executable"] {
            if let Some(path) = finder.find(name, 48) {
                let picture = load(&path, 48);
                eprintln!("{name}: {} {:?}", path.display(), picture.as_ref().map(|p| (p.width, p.height)));
                assert!(picture.is_some());
            }
        }
    }
}

/// What is known of one icon at one size.
enum Slot {
    Asked,
    Ready(chili_gfx::TextureId),
    Missing,
}

/// The icons that were drawn, as textures, and those on their way.
pub struct Icons {
    loader: Loader,
    map: HashMap<(String, u32), Slot>,
    /// Which picture is behind the names of `put`.
    prints: HashMap<String, u64>,
}

impl Icons {
    pub fn new(loader: Loader) -> Self {
        Self {
            loader,
            map: HashMap::new(),
            prints: HashMap::new(),
        }
    }

    /// The texture of an icon `px` pixels across; it is asked for if it is not there yet.
    pub fn get(&mut self, name: &str, px: u32) -> Option<chili_gfx::TextureId> {
        if name.is_empty() {
            return None;
        }
        let key = (name.to_owned(), px);
        match self.map.get(&key) {
            Some(Slot::Ready(texture)) => Some(*texture),
            Some(Slot::Asked) => None,
            Some(Slot::Missing) => None,
            None => {
                self.loader.ask(name, px);
                self.map.insert(key, Slot::Asked);
                None
            }
        }
    }

    /// The picture in a file, `px` pixels across and cut like a screen.
    pub fn wide(&mut self, path: &str, px: u32) -> Option<chili_gfx::TextureId> {
        self.get(path, px | WIDE)
    }

    /// The icon, or the one of any program while it is missing.
    pub fn get_or_any(&mut self, name: &str, px: u32) -> Option<chili_gfx::TextureId> {
        let missing = matches!(self.map.get(&(name.to_owned(), px)), Some(Slot::Missing)) || name.is_empty();
        if missing {
            self.get("application-x-executable", px)
        } else {
            self.get(name, px)
        }
    }

    /// A picture that came with a name of its own, not from the theme. Another `print` under the
    /// same name takes the place of the old one.
    pub fn put(&mut self, renderer: &mut chili_gfx::Renderer, name: &str, print: u64, picture: &Picture) -> Option<chili_gfx::TextureId> {
        let same = self.prints.insert(name.to_owned(), print) == Some(print);
        if let Some(Slot::Ready(texture)) = self.map.get(&(name.to_owned(), 0)) {
            if same {
                return Some(*texture);
            }
            renderer.remove(*texture);
        }
        self.arrived(renderer, name.to_owned(), 0, Some(picture.clone()));
        match self.map.get(&(name.to_owned(), 0)) {
            Some(Slot::Ready(texture)) => Some(*texture),
            _ => None,
        }
    }

    /// An icon came from the loader.
    pub fn arrived(&mut self, renderer: &mut chili_gfx::Renderer, name: String, px: u32, picture: Option<Picture>) {
        let slot = picture
            .and_then(|p| {
                let texture = renderer
                    .texture(p.width, p.height, chili_gfx::renderer::FORMAT, false)
                    .ok()?;
                renderer
                    .write(texture, [0, 0, p.width, p.height], &p.pixels)
                    .ok()?;
                Some(Slot::Ready(texture))
            })
            .unwrap_or(Slot::Missing);
        self.map.insert((name, px), slot);
    }
}
