//! The files that others send here: a window that shows how much of each has come, saves them where
//! the person wants, and lets them be dragged to any program.

use std::{
    collections::HashMap,
    path::Path,
    time::{Duration, Instant},
};

use chili_gfx::{Pass, renderer::Renderer};
use chili_ipc::{
    Request,
    link::{LinkAsk, Load, Parcel, Stage, Thing},
};
use chili_services::link::measure;

use crate::{
    parts::meter,
    shell::{Message, Shell},
    system::apps,
    ui::{
        button::Button,
        input::{Input, LEFT, inside},
        marks::Plate,
        motion::{Spring, crisp},
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS},
        tube::Tube,
    },
};

const WIDE: f32 = 500.0;
const PAD: f32 = 16.0;
const HEAD: f32 = 34.0;
const ROW: f32 = 64.0;
const GAP: f32 = 6.0;
const FOOT: f32 = 36.0;
/// More of them are only counted.
const ROWS: usize = 6;
/// So long it tells that everything is done.
const TELLS: Duration = Duration::from_secs(8);
/// The hand has to go so far before it drags.
const HOLDS: f32 = 6.0;
const PICTURES: [&str; 6] = ["png", "jpg", "jpeg", "webp", "gif", "heic"];
const FILMS: [&str; 5] = ["mp4", "mkv", "mov", "webm", "avi"];

struct Entry {
    told: Parcel,
    /// A program has taken it out of the window.
    taken: bool,
    /// Nothing is left to be done with it, and then it goes.
    until: Option<Instant>,
}

impl Entry {
    /// It is still to be said where it goes.
    fn waits(&self) -> bool {
        match self.told.stage {
            Stage::Offered | Stage::Failed { .. } | Stage::Here => !self.taken,
            Stage::Coming { .. } => self.told.to.is_none(),
            Stage::Saved => false,
        }
    }

    fn done(&self) -> bool {
        self.told.stage == Stage::Saved || self.taken && self.told.stage == Stage::Here
    }
}

/// All files that are sent here, on whatever screen they are seen.
#[derive(Default)]
pub struct Parcels {
    list: Vec<Entry>,
    /// A folder is chosen in a dialog, which would be under the window.
    choosing: bool,
    /// The window was closed while these were on the way to their folder, or to a program that has taken them.
    unseen: HashMap<String, bool>,
}

impl Parcels {
    /// Returns the number of one that nobody waits to see any more.
    pub fn told(&mut self, told: Parcel) -> Option<String> {
        if let Some(taken) = self.unseen.get(&told.id) {
            match told.stage {
                Stage::Coming { .. } => return None,
                Stage::Here if !taken => self.unseen.remove(&told.id),
                Stage::Here | Stage::Saved => {
                    self.unseen.remove(&told.id);
                    return Some(told.id);
                }
                // It did not get there, so it is seen again.
                _ => self.unseen.remove(&told.id),
            };
        }
        self.choosing = false;
        match self.list.iter_mut().find(|e| e.told.id == told.id) {
            Some(entry) => entry.told = told,
            None => self.list.push(Entry { told, taken: false, until: None }),
        }
        self.settle();
        None
    }

    /// The window is closed. What is on the way to a folder still gets there, and nothing else is wanted.
    fn close(&mut self) -> Vec<LinkAsk> {
        let mut asks = Vec::new();
        for entry in std::mem::take(&mut self.list) {
            let id = entry.told.id.clone();
            if entry.done() {
                asks.push(LinkAsk::Release { id });
            } else if matches!(entry.told.stage, Stage::Coming { .. }) && (entry.told.to.is_some() || entry.taken) {
                self.unseen.insert(id, entry.taken);
            } else {
                asks.push(LinkAsk::Refuse { id });
            }
        }
        asks
    }

    /// The buttons below the files.
    fn buttons(&self) -> Vec<(Hit, &'static str)> {
        if self.list.iter().any(Entry::waits) {
            return vec![(Hit::Save, "SAVE"), (Hit::Choose, "SAVE TO...")];
        }
        if !self.list.iter().all(Entry::done) {
            return vec![(Hit::Cancel, "CANCEL")];
        }
        match self.list.iter().filter(|e| e.told.stage == Stage::Saved).count() {
            0 => Vec::new(),
            1 => vec![(Hit::Open, "OPEN"), (Hit::Folder, "FOLDER")],
            _ => vec![(Hit::Folder, "FOLDER")],
        }
    }

    pub fn forgotten(&mut self, id: &str) {
        self.unseen.remove(id);
        self.list.retain(|e| e.told.id != id);
    }

    pub fn taken(&mut self, id: &str, taken: bool) {
        if let Some(entry) = self.list.iter_mut().find(|e| e.told.id == id) {
            entry.taken = taken;
        }
        self.settle();
    }

    pub fn get(&self, id: &str) -> Option<&Parcel> {
        self.list.iter().find(|e| e.told.id == id).map(|e| &e.told)
    }

    /// What is done goes with the last one that is.
    fn settle(&mut self) {
        let all = self.list.iter().all(Entry::done);
        for entry in &mut self.list {
            entry.until = if all { entry.until.or(Some(Instant::now() + TELLS)) } else { None };
        }
    }

    /// They stay while the pointer is over them.
    fn stay(&mut self) {
        for until in self.list.iter_mut().filter_map(|e| e.until.as_mut()) {
            *until = (*until).max(Instant::now() + TELLS / 2);
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.list.iter().filter_map(|e| e.until).min()
    }

    fn waiting(&self) -> Vec<String> {
        self.list.iter().filter(|e| e.waits()).map(|e| e.told.id.clone()).collect()
    }

    fn over(&self, now: Instant) -> Vec<String> {
        self.list.iter().filter(|e| e.until.is_some_and(|at| at <= now)).map(|e| e.told.id.clone()).collect()
    }
}

/// What a program is told of a file that is dragged out.
pub fn load(told: &Parcel) -> Load {
    Load {
        id: told.id.clone(),
        title: told.name.clone(),
        files: vec![Thing { name: told.name.clone(), size: told.size, folder: false }],
        paths: vec![told.path.clone()],
        ..Load::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Save,
    Choose,
    /// What is on the way is not wanted any more.
    Cancel,
    Open,
    Folder,
    Close,
}

/// The window on one screen.
pub struct ParcelsView {
    tube: Tube,
    out: Spring,
    height: Spring,
    open: bool,
    rect: [f32; 4],
    at: Option<[f32; 2]>,
    /// The hand holds one of the files, or a button.
    grab: Option<(String, [f32; 2])>,
    pressed: Option<Hit>,
    rows: Vec<(String, [f32; 4])>,
    hits: Vec<(Hit, [f32; 4])>,
}

impl ParcelsView {
    pub fn new() -> Self {
        Self {
            tube: Tube::new(),
            out: Spring::new(0.0, 420.0, 40.0).precision(0.002),
            height: Spring::new(0.0, 420.0, 40.0).precision(0.1),
            open: false,
            rect: [0.0; 4],
            at: None,
            grab: None,
            pressed: None,
            rows: Vec::new(),
            hits: Vec::new(),
        }
    }

    pub fn seen(&self) -> bool {
        self.open || self.out.value > 0.002
    }

    pub fn hovered(&self) -> bool {
        self.open && (self.at.is_some_and(|p| inside(self.rect, p)) || self.grab.is_some() || self.pressed.is_some())
    }

    pub fn input_region(&self) -> Vec<[i32; 4]> {
        if self.open { vec![self.rect.map(|v| v as i32)] } else { Vec::new() }
    }

    pub fn update(&mut self, shell: &Shell, screen: &str, area: [f32; 2], top: f32, dt: f32) -> bool {
        let over = {
            let mut parcels = shell.parcels.borrow_mut();
            if self.hovered() {
                parcels.stay();
            }
            parcels.over(Instant::now())
        };
        for id in over {
            shell.parcels.borrow_mut().forgotten(&id);
            // It stays where it is: a program may still read it.
            shell.ask(Request::Link { link: LinkAsk::Release { id } });
        }
        let (rows, choosing, foot) = {
            let parcels = shell.parcels.borrow();
            (parcels.list.len(), parcels.choosing, if parcels.buttons().is_empty() { 0.0 } else { 8.0 + FOOT })
        };
        let focused = shell.hypr.focused().is_none_or(|m| m.name == screen);
        let open = rows > 0 && !choosing && focused && !shell.state.locked;
        if rows > 0 {
            let more = if rows > ROWS { 24.0 } else { 0.0 };
            let tall = PAD + HEAD + rows.min(ROWS) as f32 * (ROW + GAP) + more + foot + PAD;
            if self.seen() { self.height.set(tall) } else { self.height.jump(tall) }
        }
        if !open {
            self.at = None;
            self.grab = None;
            self.pressed = None;
        }
        self.open = open;
        self.out.set(if open { 1.0 } else { 0.0 });
        let mut busy = self.out.step(dt) | self.height.step(dt);
        let p = self.out.value.max(0.0);
        let wide = WIDE.min(area[0] - 32.0);
        let tall = self.height.value;
        let moving = self.out.moving() || self.height.moving();
        self.rect = [((area[0] - wide) / 2.0).round(), crisp(top + 34.0 - (tall + top + 60.0) * (1.0 - p), moving), wide, crisp(tall, moving)];
        self.tube.warm = (p * 1.15 - 0.1).clamp(0.0, 1.0);
        self.tube.place = [self.rect[0], self.rect[1]];
        self.tube.moving = moving;
        busy |= self.tube.step(dt, &shell.theme);
        busy
    }

    fn local(&self) -> Option<[f32; 2]> {
        self.at.map(|p| [p[0] - self.rect[0], p[1] - self.rect[1]])
    }

    fn hit(&self) -> Option<Hit> {
        let p = self.local()?;
        self.hits.iter().find(|(_, rect)| inside(*rect, p)).map(|(hit, _)| *hit)
    }

    fn row(&self) -> Option<&str> {
        let p = self.local()?;
        self.rows.iter().find(|(_, rect)| inside(*rect, p)).map(|(id, _)| id.as_str())
    }

    pub fn input(&mut self, shell: &Shell, input: Input) {
        match input {
            Input::Move(p) => {
                self.at = Some(p);
                let far = self.grab.as_ref().is_some_and(|(_, from)| (p[0] - from[0]).hypot(p[1] - from[1]) > HOLDS);
                if far && let Some((id, _)) = self.grab.take() {
                    shell.post()(Message::Haul(id));
                }
            }
            Input::Leave => {
                self.at = None;
                // A drag takes the pointer away, and nobody tells that the button is up.
                self.grab = None;
                self.pressed = None;
            }
            Input::Press(LEFT) => {
                self.pressed = self.hit();
                self.grab = self.row().map(str::to_owned).zip(self.at).filter(|_| self.pressed.is_none());
            }
            Input::Release(LEFT) => {
                self.grab = None;
                let pressed = self.pressed.take();
                if let Some(hit) = pressed.filter(|_| pressed == self.hit()) {
                    self.press(shell, hit);
                }
            }
            _ => {}
        }
    }

    fn press(&mut self, shell: &Shell, hit: Hit) {
        let ask = |link| shell.ask(Request::Link { link });
        let open = |path: &Path| apps::start(&["xdg-open".into(), path.to_string_lossy().into_owned()], None);
        let mut parcels = shell.parcels.borrow_mut();
        match hit {
            Hit::Save | Hit::Choose => {
                parcels.choosing = hit == Hit::Choose;
                ask(LinkAsk::Save { ids: parcels.waiting(), choose: hit == Hit::Choose });
            }
            Hit::Cancel => {
                // Those that a folder has are not touched.
                let gone: Vec<(String, bool)> = parcels.list.iter().map(|e| (e.told.id.clone(), e.done())).collect();
                for (id, done) in gone {
                    parcels.forgotten(&id);
                    ask(if done { LinkAsk::Release { id } } else { LinkAsk::Refuse { id } });
                }
            }
            Hit::Open | Hit::Folder => {
                let path = parcels.list.iter().find(|e| e.told.stage == Stage::Saved).map(|e| Path::new(&e.told.path).to_path_buf());
                match path {
                    Some(path) if hit == Hit::Open => open(&path),
                    Some(path) => path.parent().into_iter().for_each(open),
                    None => {}
                }
            }
            Hit::Close => parcels.close().into_iter().for_each(ask),
        }
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>) {
        let parcels = shell.parcels.borrow();
        if !self.seen() || parcels.list.is_empty() {
            return;
        }
        let theme = &shell.theme;
        let drift = shell.look.drift;
        let rect = self.rect;
        let (hovered, held) = (self.hit(), self.pressed);
        let over = self.row().map(str::to_owned);
        let (mut rows, mut hits) = (Vec::new(), Vec::new());
        self.tube.draw(paint, passes, theme, &shell.look, rect, |paint, _| {
            let font = Font::mono(LETTERS);
            let small = Font::mono(14.0);
            let [_, _, w, h] = rect;
            Plate::default().draw(paint, theme, drift, [0.0, 0.0, w, h]);
            let count = parcels.list.len();
            let from = &parcels.list[0].told.from;
            let title = match count {
                1 => format!("A file from {from}"),
                _ if parcels.list.iter().all(|e| e.told.from == *from) => format!("{count} files from {from}"),
                _ => format!("{count} files"),
            };
            paint.centered("download", Font::icons(20.0), [PAD, PAD, 22.0, 22.0], theme.accent);
            let title = paint.elided(&title, font, w - 2.0 * PAD - 72.0);
            paint.label(&title, font, PAD + 32.0, PAD, theme.accent);
            let close = [w - PAD - 30.0, PAD - 5.0, 30.0, 30.0];
            let mut button = Button::icon("close");
            button.hovered = hovered == Some(Hit::Close);
            button.pressed = button.hovered && held == Some(Hit::Close);
            button.draw(paint, theme, close);
            hits.push((Hit::Close, close));
            let mut y = PAD + HEAD;
            for entry in parcels.list.iter().take(ROWS) {
                let row = [PAD, y, w - 2.0 * PAD, ROW];
                let told = &entry.told;
                let lit = over.as_deref() == Some(told.id.as_str());
                paint.rect(row, if lit { theme.hover() } else { theme.field() }, RADIUS);
                let end = told.name.rsplit_once('.').map(|(_, end)| end.to_lowercase()).unwrap_or_default();
                let icon = match end.as_str() {
                    end if PICTURES.contains(&end) => "image",
                    end if FILMS.contains(&end) => "movie",
                    _ => "description",
                };
                paint.centered(icon, Font::icons(26.0), [row[0] + 8.0, y, 44.0, ROW], theme.text);
                let (x, wide) = (row[0] + 62.0, row[2] - 62.0 - 44.0);
                let name = paint.elided(&told.name, font, wide);
                paint.label(&name, font, x, y + 9.0, theme.text);
                let size = measure(told.size);
                let (words, tone) = match &told.stage {
                    Stage::Offered => (size, theme.text_dim),
                    Stage::Coming { part } => {
                        let part = *part;
                        let words = format!("{} of {size}", measure((told.size as f64 * f64::from(part)) as u64));
                        let room = paint.measure(&words, small)[0];
                        meter(paint, theme, [x, y + 38.0, (wide - room - 12.0).max(20.0), 10.0], drift, part, theme.accent);
                        paint.label(&words, small, x + wide - room, y + 34.0, theme.text_dim);
                        (String::new(), theme.text_dim)
                    }
                    Stage::Here if entry.taken => (format!("{size}, handed over"), theme.text_dim),
                    Stage::Here => (format!("{size}, not saved yet"), theme.text_dim),
                    Stage::Saved => (format!("{size}, in {}", folder(&told.path)), theme.text_dim),
                    Stage::Failed { why } => (why.clone(), theme.error),
                };
                let words = paint.elided(&words, small, wide);
                paint.label(&words, small, x, y + 34.0, tone);
                paint.centered("drag_pan", Font::icons(20.0), [row[0] + row[2] - 40.0, y, 32.0, ROW], if lit { theme.text } else { theme.text_dim });
                rows.push((told.id.clone(), row));
                y += ROW + GAP;
            }
            if count > ROWS {
                paint.label(&format!("and {} more", count - ROWS), small, PAD, y, theme.text_dim);
                y += 24.0;
            }
            y += 8.0;
            let mut x = PAD;
            for (hit, words) in parcels.buttons() {
                let mut button = Button::words(words);
                button.hovered = hovered == Some(hit);
                button.pressed = button.hovered && held == Some(hit);
                let place = [x, y, button.width(paint), FOOT];
                button.draw(paint, theme, place);
                hits.push((hit, place));
                x += place[2] + 10.0;
            }
        });
        self.rows = rows;
        self.hits = hits;
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        self.tube.free(renderer);
    }
}

/// The folder of a file, from the home of the person.
fn folder(path: &str) -> String {
    let dir = Path::new(path).parent().unwrap_or(Path::new("/"));
    let home = std::env::var("HOME").unwrap_or_default();
    match dir.strip_prefix(&home) {
        Ok(rest) if !home.is_empty() => Path::new("~").join(rest).to_string_lossy().trim_end_matches('/').to_owned(),
        _ => dir.to_string_lossy().into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parcel(id: &str, stage: Stage) -> Parcel {
        Parcel { id: id.into(), from: "phone".into(), name: "a.mp4".into(), size: 5, path: "/c/a.mp4".into(), to: None, stage }
    }

    #[test]
    fn it_goes_only_when_all_is_done() {
        let mut parcels = Parcels::default();
        parcels.told(parcel("a", Stage::Offered));
        parcels.told(parcel("b", Stage::Offered));
        assert_eq!(parcels.waiting(), ["a", "b"]);
        parcels.told(parcel("a", Stage::Saved));
        assert_eq!((parcels.waiting(), parcels.deadline()), (vec!["b".to_owned()], None));
        // One that was dragged out before it came is done when it is here.
        parcels.taken("b", true);
        assert_eq!(parcels.deadline(), None);
        parcels.told(parcel("b", Stage::Coming { part: 0.5 }));
        assert_eq!(parcels.deadline(), None);
        parcels.told(parcel("b", Stage::Here));
        assert!(parcels.deadline().is_some());
        assert_eq!(parcels.over(Instant::now() + TELLS * 2).len(), 2);
        // It was only held over a program.
        parcels.taken("b", false);
        assert_eq!((parcels.waiting(), parcels.deadline()), (vec!["b".to_owned()], None));
        parcels.told(parcel("c", Stage::Offered));
        assert_eq!(parcels.deadline(), None);
    }

    #[test]
    fn what_is_on_the_way_to_a_folder_gets_there_without_the_window() {
        let mut parcels = Parcels::default();
        let coming = Parcel { to: Some("/d".into()), ..parcel("a", Stage::Coming { part: 0.5 }) };
        parcels.told(coming.clone());
        parcels.told(parcel("b", Stage::Offered));
        parcels.told(parcel("c", Stage::Saved));
        assert_eq!(parcels.close(), [LinkAsk::Refuse { id: "b".into() }, LinkAsk::Release { id: "c".into() }]);
        assert_eq!((parcels.told(coming.clone()), parcels.list.len()), (None, 0));
        assert_eq!((parcels.told(parcel("a", Stage::Saved)), parcels.list.len()), (Some("a".into()), 0));
        // One that did not get there is seen again.
        parcels.told(coming);
        parcels.close();
        parcels.told(parcel("a", Stage::Failed { why: "gone".into() }));
        assert_eq!(parcels.list.len(), 1);
    }

    #[test]
    fn a_program_gets_the_file_itself() {
        let load = load(&parcel("a", Stage::Here));
        assert_eq!((load.paths, load.files.len(), load.title), (vec!["/c/a.mp4".to_owned()], 1, "a.mp4".into()));
        assert_eq!(folder("/c/a.mp4"), "/c");
    }
}
