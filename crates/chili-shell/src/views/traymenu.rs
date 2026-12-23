//! The menu of an item of the tray, beside the bar at the height of the item.

use std::time::{Duration, Instant};

use chili_gfx::{Pass, renderer::Renderer};

use crate::{
    shell::Shell,
    system::tray::{Ask, Entry, TrayItem},
    ui::{
        input::{Input, LEFT, inside},
        marks::{Marks, Plate, phosphor},
        motion::{Spring, crisp},
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS},
        tube::Tube,
    },
};

const GAP: f32 = 34.0;
const ROW: f32 = 36.0;
const LINE: f32 = 8.0;
const WIDTH: f32 = 300.0;

/// What the bar asks of the menu, and what came for it.
#[derive(Default)]
pub struct Wanted {
    /// The item, the middle of its button and the screen.
    pub want: Option<(String, f32, String)>,
    pub entries: Option<(String, Vec<Entry>)>,
    /// The pointer is over the tray.
    pub bar_hovered: bool,
    /// The menu is out: the tray stays unfolded.
    pub open: bool,
    /// The item whose menu is a page of the controls of a tablet.
    pub page: String,
}

/// The items to show: a passive one has nothing to tell.
pub fn items(shell: &Shell) -> Vec<&TrayItem> {
    shell.tray.iter().filter(|i| i.status != "Passive").collect()
}

/// The colours of a symbolic icon are left to the shell, and it has none: then the icon of the
/// program is wanted, as in the launcher.
fn program(shell: &Shell, item: &TrayItem) -> Option<String> {
    let mut name = item.icon.strip_suffix("-symbolic")?;
    for state in ["-attention", "-mute", "-panel"] {
        name = name.strip_suffix(state).unwrap_or(name);
    }
    let apps = shell.apps.borrow();
    let owner = apps.owner(name).or_else(|| apps.owner(&item.id))?;
    Some(owner.icon.clone()).filter(|icon| !icon.is_empty())
}

/// The icon of an item in its own colours, with a dot while it calls.
pub fn emblem(shell: &Shell, paint: &mut Paint, item: &TrayItem, rect: [f32; 4]) {
    let theme = &shell.theme;
    let px = (rect[2] * 2.0 * paint.scale).round() as u32;
    let program = program(shell, item);
    let texture = match (&program, &item.pixmap) {
        (Some(icon), _) => shell.icons.borrow_mut().get_or_any(icon, px),
        (None, Some(picture)) => shell.icons.borrow_mut().put(paint.renderer, &format!("tray:{}", item.key), item.print, picture),
        (None, None) => shell.icons.borrow_mut().get_or_any(&item.icon, px),
    };
    let Some(texture) = texture else { return };
    if program.is_none() && item.icon.ends_with("-symbolic") {
        Marks::new(theme, "stamp").dot(1.0).texture(1, texture).draw(paint, rect, |_| {});
    } else {
        phosphor(paint, theme, texture, rect, 1.0);
    }
    if item.status == "NeedsAttention" || item.icon.contains("-attention") {
        let side = 8.0;
        paint.outline([rect[0] + rect[2] - side + 2.0, rect[1] - 2.0, side, side], theme.accent, theme.surface, 1.0, side / 2.0);
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Hit {
    Back,
    Entry(usize),
}

pub struct TrayMenu {
    tube: Tube,
    out: Spring,
    key: String,
    center: f32,
    /// The way into nested menus, by index.
    path: Vec<usize>,
    at: Option<[f32; 2]>,
    close_at: Option<Instant>,
    rect: [f32; 4],
    /// Where the bar ends.
    edge: f32,
    hits: Vec<(Hit, [f32; 4])>,
    shown: bool,
}

impl TrayMenu {
    pub fn new() -> Self {
        Self {
            tube: Tube::new(),
            out: Spring::new(0.0, 190.0, 16.0),
            key: String::new(),
            center: 0.0,
            path: Vec::new(),
            at: None,
            close_at: None,
            rect: [0.0; 4],
            edge: 0.0,
            hits: Vec::new(),
            shown: false,
        }
    }

    fn page<'a>(&self, entries: &'a [Entry]) -> Option<&'a [Entry]> {
        let mut list = entries;
        for &i in &self.path {
            list = &list.get(i)?.children;
        }
        Some(list)
    }

    fn rows(list: &[Entry], back: bool) -> Vec<(Option<usize>, f32)> {
        let mut rows = Vec::new();
        if back {
            rows.push((None, ROW));
        }
        for (i, entry) in list.iter().enumerate() {
            rows.push((Some(i), if entry.separator { LINE } else { ROW }));
        }
        rows
    }

    pub fn hovered(&self) -> bool {
        self.out.value > 0.01 && self.at.is_some_and(|p| inside(self.grown(), p))
    }

    /// The room of the menu for the pointer, from the bar on. It comes out from under the bar,
    /// but the bar keeps its own pointer.
    fn grown(&self) -> [f32; 4] {
        let [x, y, w, h] = self.rect;
        [self.edge, y - GAP, (x + w + GAP - self.edge).max(0.0), h + 2.0 * GAP]
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.close_at
    }

    pub fn update(&mut self, shell: &Shell, screen: &str, area: [f32; 2], insets: [f32; 2], dt: f32) -> bool {
        let mut wanted = shell.tray_menu.borrow_mut();
        let now = Instant::now();
        if let Some((key, center, on)) = wanted.want.clone()
            && on == screen
        {
            if key != self.key || !self.shown {
                self.key = key.clone();
                self.path.clear();
                let _ = shell.trays.send(Ask::Menu(key));
            }
            self.center = center;
            self.shown = true;
            wanted.want = None;
            self.close_at = None;
        }
        let over = self.at.is_some_and(|p| inside(self.grown(), p));
        if self.shown && !wanted.bar_hovered && !over {
            if self.close_at.is_none() {
                self.close_at = Some(now + Duration::from_millis(150));
            }
        } else {
            self.close_at = None;
        }
        if self.close_at.is_some_and(|t| now >= t) {
            self.close_at = None;
            self.shown = false;
        }
        let entries = wanted.entries.as_ref().filter(|(k, _)| *k == self.key).map(|(_, e)| e.clone());
        // The bar has to see that, to fold the tray.
        let turned = wanted.open != self.shown;
        wanted.open = self.shown;
        drop(wanted);
        let ready = self.shown && entries.as_ref().is_some_and(|e| !e.is_empty());
        let (stiffness, damping) = if ready { (340.0, 32.0) } else { (420.0, 40.0) };
        self.out.stiffness = stiffness;
        self.out.damping = damping;
        self.out.set(if ready { 1.0 } else { 0.0 });
        let mut busy = self.out.step(dt) | turned;
        let room = area[1] - insets[0] - insets[1] - 2.0 * shell.rounding();
        let list = entries.as_deref().and_then(|e| self.page(e)).unwrap_or(&[]);
        let content: f32 = Self::rows(list, !self.path.is_empty()).iter().map(|r| r.1).sum();
        let h = ((content.min(room - 12.0)) / 2.0).round() * 2.0 + 12.0;
        let w = WIDTH + 12.0;
        let p = self.out.value;
        let edge = shell.bar_edge();
        self.edge = edge;
        let upper = insets[0] + shell.rounding();
        let lower = area[1] - insets[1] - shell.rounding();
        self.rect = [
            crisp(edge + GAP - 60.0 * (1.0 - p), self.out.moving()),
            (self.center - h / 2.0).min(lower - h).max(upper).round(),
            w,
            h,
        ];
        self.tube.warm = (p * 1.1).clamp(0.0, 1.0);
        self.tube.place = [self.rect[0], 0.0];
        self.tube.moving = self.out.moving();
        busy |= self.tube.step(dt, &shell.theme);
        busy
    }

    pub fn input(&mut self, shell: &Shell, input: Input) -> bool {
        match input {
            Input::Move(p) => self.at = Some(p),
            Input::Leave => self.at = None,
            Input::Release(LEFT) => {
                let hit = self.at.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(h, _)| h.clone());
                let entries = shell.tray_menu.borrow().entries.as_ref().filter(|(k, _)| *k == self.key).map(|(_, e)| e.clone());
                match (hit, entries) {
                    (Some(Hit::Back), _) => {
                        self.path.pop();
                    }
                    (Some(Hit::Entry(i)), Some(entries)) => {
                        if let Some(entry) = self.page(&entries).and_then(|l| l.get(i)) {
                            if !entry.children.is_empty() {
                                self.path.push(i);
                            } else if entry.enabled {
                                let _ = shell.trays.send(Ask::Click(self.key.clone(), entry.id));
                                self.shown = false;
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        true
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>) {
        if self.out.value <= 0.01 {
            self.hits.clear();
            return;
        }
        let theme = &shell.theme;
        let entries = shell.tray_menu.borrow().entries.as_ref().filter(|(k, _)| *k == self.key).map(|(_, e)| e.clone()).unwrap_or_default();
        let list = self.page(&entries).unwrap_or(&[]).to_vec();
        let rows = Self::rows(&list, !self.path.is_empty());
        let rect = self.rect;
        let at = self.at.map(|p| [p[0] - rect[0], p[1] - rect[1]]);
        let mut hits = Vec::new();
        let icons = &shell.icons;
        self.tube.draw(paint, passes, theme, &shell.look, rect, |paint, _| {
            Plate::default().draw(paint, theme, shell.look.drift, [0.0, 0.0, rect[2], rect[3]]);
            let font = Font::mono(LETTERS);
            let mut y = 6.0;
            let text_y = (ROW - paint.measure("A", font)[1]) / 2.0;
            paint.with_clip([6.0, 6.0, WIDTH, rect[3] - 12.0], |paint| {
                for (index, height) in rows {
                    let row = [6.0, y, WIDTH, height];
                    match index {
                        None => {
                            if at.is_some_and(|p| inside(row, p)) {
                                paint.rect(row, theme.pick_color(), RADIUS);
                            }
                            paint.centered("chevron_left", Font::icons(20.0), [18.0, y, 22.0, ROW], theme.text);
                            paint.label("Back", font, 50.0, y + text_y, theme.text);
                            hits.push((Hit::Back, [rect[0] + row[0], rect[1] + row[1], row[2], row[3]]));
                        }
                        Some(i) => {
                            let entry = &list[i];
                            if entry.separator {
                                paint.rect([6.0, y + LINE / 2.0, WIDTH, 1.0], theme.edge(), 0.0);
                            } else {
                                let enabled = entry.enabled;
                                if enabled && at.is_some_and(|p| inside(row, p)) {
                                    paint.rect(row, theme.pick_color(), RADIUS);
                                }
                                let ink = if enabled { theme.text } else { [theme.text[0] * 0.45, theme.text[1] * 0.45, theme.text[2] * 0.45, theme.text[3] * 0.45] };
                                let mut x = 18.0;
                                if let Some((_, on)) = &entry.toggle {
                                    paint.centered(if *on { "check_box" } else { "check_box_outline_blank" }, Font::icons(20.0), [x, y, 22.0, ROW], ink);
                                    x += 32.0;
                                } else if !entry.icon.is_empty()
                                    && let Some(texture) = icons.borrow_mut().get(&entry.icon, (36.0 * paint.scale) as u32)
                                {
                                    paint.image(texture, [x, y + 9.0, 18.0, 18.0], 0.0, 1.0);
                                    x += 28.0;
                                }
                                let right = if entry.children.is_empty() { 12.0 } else { 36.0 };
                                paint.with_clip([x, y, WIDTH - x - right, ROW], |paint| {
                                    paint.label(&entry.label, font, x, y + text_y, ink);
                                });
                                if !entry.children.is_empty() {
                                    paint.centered("chevron_right", Font::icons(20.0), [WIDTH - 30.0, y, 22.0, ROW], ink);
                                }
                            }
                            if !entry.separator {
                                hits.push((Hit::Entry(i), [rect[0] + row[0], rect[1] + row[1], row[2], row[3]]));
                            }
                        }
                    }
                    y += height;
                }
            });
        });
        self.hits = hits;
    }

    pub fn input_region(&self) -> Vec<[i32; 4]> {
        if self.out.value <= 0.01 || !self.shown {
            return Vec::new();
        }
        let [x, y, w, h] = self.grown();
        vec![[x as i32, y as i32, w as i32, h as i32]]
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        self.tube.free(renderer);
    }
}
