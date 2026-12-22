//! Notifications that were not closed.

use std::collections::HashMap;

use chili_gfx::{Pass, TextureId, renderer::Renderer};

use super::{Part, rule, words, words_width};
use crate::{
    shell::Shell,
    ui::{
        button::Button,
        input::{Input, LEFT, MIDDLE, Pointer, Stroke, inside},
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::LETTERS,
    },
    views::toasts::{self, Face, Hit as CardHit},
};

#[derive(Debug, Clone, PartialEq)]
enum Hit {
    Silent,
    Clear,
    Card(u32, CardHit),
}

pub struct News {
    pointer: Pointer,
    scroll: Spring,
    more: f32,
    /// How tall the line with the title is; without one somebody else draws it.
    head: f32,
    /// All of the rows.
    total: f32,
    hits: Vec<(Hit, [f32; 4])>,
    pressed: Option<Hit>,
    /// Rows pushed aside by the hand.
    sides: HashMap<u32, Spring>,
    /// The row the hand drags, and where it took it.
    drag: Option<(u32, f32, bool)>,
    /// The row two fingers push.
    pushed: Option<u32>,
    pictures: HashMap<u32, TextureId>,
}

impl News {
    pub fn new() -> Self {
        Self {
            pointer: Pointer::default(),
            scroll: Spring::new(0.0, 520.0, 40.0).precision(0.1),
            more: 0.0,
            head: 50.0,
            total: 0.0,
            hits: Vec::new(),
            pressed: None,
            sides: HashMap::new(),
            drag: None,
            pushed: None,
            pictures: HashMap::new(),
        }
    }

    fn push(&mut self, id: u32, far: f32) {
        let side = self.sides.entry(id).or_insert_with(|| Spring::new(0.0, 520.0, 44.0).precision(0.1));
        side.hold(true);
        side.jump(far);
        side.set(far);
    }

    /// Far enough it is gone.
    fn let_go(&mut self, shell: &Shell, id: u32, speed: f32) {
        if let Some(side) = self.sides.get_mut(&id) {
            side.hold(false);
            if (side.target + speed * 0.16).abs() > 140.0 {
                shell.notes.borrow_mut().dismiss(id);
                self.sides.remove(&id);
            } else {
                side.set(0.0);
            }
        }
    }

    fn hit(&self) -> Option<Hit> {
        let p = self.pointer.at?;
        self.hits.iter().find(|(_, r)| inside(*r, p)).map(|(h, _)| h.clone())
    }
}

impl Part for News {
    fn update(&mut self, _shell: &Shell, dt: f32) -> bool {
        let mut busy = self.scroll.step(dt);
        for side in self.sides.values_mut() {
            busy |= side.step(dt);
        }
        self.sides.retain(|_, s| s.moving() || s.value.abs() > 0.1 || s.target != 0.0);
        busy
    }

    fn fingers(&mut self, shell: &Shell, stroke: Stroke) -> bool {
        if self.pushed.is_none() {
            let Some(Hit::Card(id, _)) = self.hit().filter(|_| !stroke.upright && !stroke.done) else {
                return false;
            };
            self.pushed = Some(id);
        }
        let Some(id) = self.pushed else {
            return false;
        };
        self.push(id, stroke.far * 1.6);
        if stroke.done {
            self.pushed = None;
            self.let_go(shell, id, stroke.speed * 1.6);
        }
        true
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        let hit = self.hit();
        match input {
            Input::Press(LEFT) => {
                self.pressed = hit.clone();
                if let (Some(Hit::Card(id, _)), Some(p)) = (hit, self.pointer.at) {
                    self.drag = Some((id, p[0], false));
                }
            }
            Input::Move(p) => {
                if let Some((id, from, dragging)) = self.drag {
                    let far = p[0] - from;
                    if dragging || far.abs() > 5.0 {
                        self.drag = Some((id, from, true));
                        self.push(id, far);
                    }
                }
            }
            Input::Release(LEFT) => {
                let pressed = self.pressed.take();
                if let Some((id, _, true)) = self.drag.take() {
                    self.let_go(shell, id, 0.0);
                    return true;
                }
                if pressed.is_some() && pressed == hit {
                    let mut notes = shell.notes.borrow_mut();
                    match hit {
                        Some(Hit::Silent) => notes.silent = !notes.silent,
                        Some(Hit::Clear) => notes.dismiss_all(),
                        Some(Hit::Card(id, CardHit::Close)) => notes.dismiss(id),
                        Some(Hit::Card(id, CardHit::Action(key))) => notes.invoke(id, &key),
                        Some(Hit::Card(id, CardHit::Card | CardHit::Reply | CardHit::Send)) => notes.activate(id),
                        None => {}
                    }
                }
            }
            Input::Release(MIDDLE) => {
                if let Some(Hit::Card(id, _)) = hit {
                    shell.notes.borrow_mut().dismiss(id);
                }
            }
            Input::Scroll { dy, fingers } => {
                let step = crate::ui::input::scrolled(dy, fingers, 72.0);
                let to = (self.scroll.target + step).clamp(0.0, self.more.max(0.0));
                if fingers {
                    self.scroll.jump(to);
                } else {
                    self.scroll.set(to);
                }
            }
            _ => {}
        }
        true
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        let notes = shell.notes.borrow();
        let count = notes.list.len();
        let mut hits = Vec::new();
        let line = paint.measure("A", Font::mono(LETTERS))[1];
        if self.head > 0.0 {
            let title_y = (50.0 - line) / 2.0;
            words(paint, "Notifications", LETTERS, 18.0, title_y, theme.text);
            if count > 0 {
                let x = 18.0 + words_width(paint, "Notifications", LETTERS) + 10.0;
                paint.label(&count.to_string(), Font::mono(LETTERS), x, title_y, theme.accent);
            }
            let hovered = self.hit();
            let pressed = self.pressed.clone();
            let mut clear = Button::words("CLEAR");
            clear.enabled = count > 0;
            clear.hovered = hovered == Some(Hit::Clear);
            clear.pressed = pressed == Some(Hit::Clear) && clear.hovered;
            let clear_w = clear.width(paint);
            let clear_rect = [w - 14.0 - clear_w, 9.0, clear_w, 32.0];
            clear.draw(paint, theme, clear_rect);
            if count > 0 {
                hits.push((Hit::Clear, clear_rect));
            }
            let mut silent = Button::icon(if notes.silent { "notifications_off" } else { "notifications" });
            silent.active = notes.silent;
            silent.hovered = hovered == Some(Hit::Silent);
            silent.pressed = pressed == Some(Hit::Silent) && silent.hovered;
            let silent_rect = [clear_rect[0] - 8.0 - 46.0, 9.0, 46.0, 32.0];
            silent.draw(paint, theme, silent_rect);
            hits.push((Hit::Silent, silent_rect));
            rule(paint, theme, 0.0, 50.0, w, false);
            if count == 0 {
                let mid = 50.0 + (h - 50.0) / 2.0;
                paint.centered(
                    if notes.silent { "notifications_off" } else { "notifications" },
                    Font::icons(40.0),
                    [0.0, mid - 40.0, w, 40.0],
                    theme.text_dim,
                );
                paint.centered(
                    if notes.silent { "SILENT" } else { "NOTHING NEW" },
                    Font::mono(LETTERS),
                    [0.0, mid + 6.0, w, line],
                    theme.text_dim,
                );
            }
        }
        // Pictures of notifications that are gone go too.
        let gone: Vec<u32> = self.pictures.keys().copied().filter(|id| notes.get(*id).is_none()).collect();
        for id in gone {
            if let Some(texture) = self.pictures.remove(&id) {
                paint.renderer.remove(texture);
            }
        }
        let list = [4.0, self.head + 4.0, w - 8.0, h - self.head - 10.0];
        let mut y = list[1] - self.scroll.value;
        let mut total = 0.0;
        let at = self.pointer.at;
        let dragged = self.drag.filter(|d| d.2).map(|d| d.0);
        paint.with_clip(list, |paint| {
            for (index, note) in notes.list.iter().enumerate() {
                let tall = toasts::height(paint, note, list[2], 12);
                total += tall;
                let side = self.sides.get(&note.id).map_or(0.0, |s| s.value);
                let rect = [list[0] + side, y, list[2], tall];
                let visible = y + tall > list[1] && y < list[1] + list[3];
                if visible {
                    if !self.pictures.contains_key(&note.id)
                        && let Some(image) = &note.image
                        && let Ok(texture) =
                            paint.renderer.texture(image.width, image.height, chili_gfx::renderer::FORMAT, false)
                    {
                        let _ = paint.renderer.write(texture, [0, 0, image.width, image.height], &image.pixels);
                        self.pictures.insert(note.id, texture);
                    }
                    let over = dragged.map_or_else(
                        || at.is_some_and(|p| inside(list, p) && inside([list[0], y, list[2], tall], p)),
                        |d| d == note.id,
                    );
                    let mut card_hits = Vec::new();
                    paint.with_origin([rect[0], rect[1]], |paint| {
                        toasts::face(
                            shell,
                            paint,
                            note,
                            [rect[2], rect[3]],
                            Face { hovered: over, plain: true, divided: index > 0, lines: 12 },
                            self.pictures.get(&note.id).copied(),
                            &mut card_hits,
                            None,
                        );
                    });
                    let mut taken: Vec<(Hit, [f32; 4])> = card_hits
                        .into_iter()
                        .map(|(hit, r)| (Hit::Card(note.id, hit), [r[0] + rect[0], r[1] + rect[1], r[2], r[3]]))
                        .collect();
                    taken.push((Hit::Card(note.id, CardHit::Card), rect));
                    for (hit, r) in taken {
                        let top = r[1].max(list[1]);
                        let bottom = (r[1] + r[3]).min(list[1] + list[3]);
                        if bottom > top {
                            hits.push((hit, [r[0], top, r[2], bottom - top]));
                        }
                    }
                }
                y += tall;
            }
        });
        self.total = total;
        self.more = total - list[3];
        if self.scroll.target > self.more.max(0.0) {
            self.scroll.set(self.more.max(0.0));
        }
        self.hits = hits;
    }

    fn scrolls(&self) -> bool {
        self.more > 1.0
    }

    fn bare(&mut self) {
        self.head = 0.0;
    }

    fn natural(&self) -> Option<f32> {
        (self.total > 0.0).then_some(self.head + self.total + 10.0)
    }

    fn close(&mut self, _shell: &Shell) {
        self.drag = None;
    }

    fn free(&mut self, renderer: &mut Renderer) {
        for (_, texture) in self.pictures.drain() {
            renderer.remove(texture);
        }
    }
}
