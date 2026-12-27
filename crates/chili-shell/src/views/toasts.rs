//! Notifications as they come: cards at the top right that fly in, wait and fly out.

use std::time::{Duration, Instant, SystemTime};

use chili_gfx::{Pass, TextureId, renderer::Renderer};

use crate::{
    shell::Shell,
    system::{
        notifications::{Note, Notes, Urgency},
        time,
    },
    ui::{
        field::{Edit, Field},
        input::{Fingers, Input, Key, Keysym, LEFT, MIDDLE, Stroke, inside},
        marks::Plate,
        motion::{Spring, crisp},
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS, alpha},
        tube::Tube,
    },
};

const GAP: f32 = 10.0;

#[derive(Debug, Clone, PartialEq)]
pub enum Hit {
    Card,
    Close,
    Action(String),
    /// The field of a written answer.
    Reply,
    /// Sends the answer.
    Send,
}

/// The time a card has left, by the clock: frames come only while something moves.
struct Countdown {
    left: Duration,
    /// Since when it runs; `None` while it waits.
    since: Option<Instant>,
}

impl Countdown {
    fn new(seconds: f32) -> Self {
        Self { left: Duration::from_secs_f32(seconds), since: None }
    }

    /// Lets it run or wait from now on; returns whether the time is over.
    fn step(&mut self, now: Instant, runs: bool) -> bool {
        if let Some(since) = self.since {
            self.left = self.left.saturating_sub(now.duration_since(since));
        }
        self.since = runs.then_some(now);
        runs && self.left.is_zero()
    }

    fn ends(&self) -> Option<Instant> {
        self.since.map(|since| since + self.left)
    }
}

struct Card {
    id: u32,
    tube: Tube,
    /// From 0 behind the right edge to 1 in place.
    out: Spring,
    /// Pushed aside by the hand.
    side: Spring,
    /// Where it stands, following the others.
    y: Spring,
    height: f32,
    /// How long it stays on the screen; `None` is until it is closed.
    left: Option<Countdown>,
    leaving: bool,
    thrown: bool,
    picture: Option<TextureId>,
    hovered: bool,
    hits: Vec<(Hit, [f32; 4])>,
}

impl Card {
    fn new(id: u32, y: f32, lifetime: f32) -> Self {
        let mut out = Spring::new(0.0, 420.0, 40.0).precision(0.002);
        out.set(1.0);
        Self {
            id,
            tube: Tube::new(),
            out,
            side: Spring::new(0.0, 520.0, 44.0).precision(0.1),
            y: Spring::new(y, 420.0, 40.0).precision(0.1),
            height: 72.0,
            left: (lifetime > 0.0).then(|| Countdown::new(lifetime)),
            leaving: false,
            thrown: false,
            picture: None,
            hovered: false,
            hits: Vec::new(),
        }
    }

    fn x(&self, right: f32, width: f32) -> f32 {
        crisp(right - width + (1.0 - self.out.value) * (width + 40.0) + self.side.value, self.out.moving() || self.side.moving())
    }

    fn gone(&self, width: f32) -> bool {
        self.leaving
            && ((!self.thrown && self.out.value <= 0.002 && !self.out.moving())
                || (self.thrown && (self.side.value.abs() > width * 1.15 || !self.side.moving())))
    }
}

/// The cards of one screen.
pub struct Toasts {
    cards: Vec<Card>,
    width: f32,
    right: f32,
    top: f32,
    at: Option<[f32; 2]>,
    /// Where the hand took a card, and the card.
    grab: Option<(u32, f32, bool)>,
    last_move: Option<(Instant, f32)>,
    speed: f32,
    /// The card an answer is written in.
    typing: Option<(u32, Field)>,
    fingers: Fingers,
    /// The card two fingers push.
    pushed: Option<u32>,
}

impl Toasts {
    pub fn new() -> Self {
        Self {
            cards: Vec::new(),
            width: 400.0,
            right: 0.0,
            top: 0.0,
            at: None,
            grab: None,
            last_move: None,
            speed: 0.0,
            typing: None,
            fingers: Fingers::default(),
            pushed: None,
        }
    }

    pub fn any(&self) -> bool {
        !self.cards.is_empty()
    }

    fn shown(shell: &Shell, screen: &str) -> bool {
        let focused = shell.hypr.focused().map_or(true, |m| m.name == screen);
        let panels = shell.panels.borrow();
        focused && !panels.part_open("news") && !shell.state.locked
    }

    pub fn update(&mut self, shell: &Shell, screen: &str, area: [f32; 2], top: f32, dt: f32) -> bool {
        if let Some(stroke) = self.fingers.rest() {
            self.follow(shell, stroke);
        }
        self.width = 400.0_f32.min(area[0] - 48.0);
        self.right = area[0] - 24.0 - shell.thickness();
        self.top = top + 34.0;
        let shown = Self::shown(shell, screen);
        let mut expired = Vec::new();
        let mut busy = false;
        {
            let notes = shell.notes.borrow();
            let popups: Vec<u32> = if shown { notes.popups.clone() } else { Vec::new() };
            for id in &popups {
                if !self.cards.iter().any(|c| c.id == *id && !c.leaving)
                    && let Some(note) = notes.get(*id)
                {
                    let lifetime = Notes::lifetime(note, shell.config.notifications.timeout);
                    self.cards.retain(|c| c.id != *id);
                    let at = self.cards.iter().position(|c| !c.leaving).unwrap_or(0);
                    self.cards.insert(at.min(self.cards.len()), Card::new(*id, self.top, lifetime));
                }
            }
            for card in &mut self.cards {
                if !card.leaving && !popups.contains(&card.id) {
                    card.leaving = true;
                    card.out.set(if card.thrown { 1.0 } else { 0.0 });
                }
            }
            // The newest first, from the top down.
            let order: Vec<u32> = popups.clone();
            let mut y = self.top;
            for id in order {
                if let Some(card) = self.cards.iter_mut().find(|c| c.id == id) {
                    card.y.set(y);
                    y += card.height + GAP;
                }
            }
        }
        let width = self.width;
        let now = Instant::now();
        for card in &mut self.cards {
            busy |= card.out.step(dt);
            busy |= card.side.step(dt);
            busy |= card.y.step(dt);
            let held = self.grab.is_some_and(|g| g.0 == card.id && g.2) || self.pushed == Some(card.id);
            card.tube.warm = if card.leaving {
                1.0
            } else {
                (card.out.value * 1.3 - 0.15).clamp(0.0, 1.0)
            };
            card.tube.opacity = (1.0 - card.side.value.abs() / (width * 1.2)).max(0.0);
            card.tube.moving = card.out.moving() || card.side.moving() || card.y.moving();
            card.tube.place = [card.x(self.right, width), card.y.value];
            busy |= card.tube.step(dt, &shell.theme);
            let typed = self.typing.as_ref().is_some_and(|(id, _)| *id == card.id);
            let runs = !card.leaving && !card.hovered && !held && !typed;
            if card.left.as_mut().is_some_and(|left| left.step(now, runs)) {
                expired.push(card.id);
            }
        }
        if self.typing.as_ref().is_some_and(|(id, _)| !self.cards.iter().any(|c| c.id == *id && !c.leaving)) {
            self.typing = None;
        }
        if !expired.is_empty() {
            let mut notes = shell.notes.borrow_mut();
            for id in expired {
                notes.hide(id);
            }
        }
        busy
    }

    /// An answer is written in one of the cards: the keys come here.
    pub fn typing(&self) -> bool {
        self.typing.is_some()
    }

    pub fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        let Some((id, field)) = self.typing.as_mut() else {
            return false;
        };
        if key.sym == Keysym::Escape {
            self.typing = None;
            return true;
        }
        match field.key(key) {
            Edit::Accepted => {
                let (id, text) = (*id, field.text.trim().to_owned());
                if !text.is_empty() {
                    self.typing = None;
                    shell.notes.borrow_mut().reply(id, &text);
                }
                true
            }
            Edit::Nothing => false,
            _ => true,
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        let blink = self.typing.as_ref().and_then(|(_, f)| f.deadline(true));
        self.cards
            .iter()
            .filter(|c| !c.leaving && !c.hovered)
            .filter_map(|c| c.left.as_ref()?.ends())
            .chain(blink)
            .chain(self.fingers.rest_at())
            .min()
    }

    fn card_at(&self, p: [f32; 2]) -> Option<usize> {
        self.cards.iter().position(|c| {
            !c.leaving && inside([c.x(self.right, self.width), c.y.value, self.width, c.height], p)
        })
    }

    pub fn hovered(&self) -> bool {
        self.at.is_some_and(|p| self.card_at(p).is_some()) || self.grab.is_some()
    }

    /// Two fingers push the card under them aside; returns whether they are for one.
    pub fn fingers(&mut self, shell: &Shell, delta: Option<[f32; 2]>) -> bool {
        match self.fingers.feed(delta) {
            Some(stroke) => self.follow(shell, stroke),
            None => false,
        }
    }

    pub fn going(&self) -> bool {
        self.pushed.is_some()
    }

    fn follow(&mut self, shell: &Shell, stroke: Stroke) -> bool {
        if self.pushed.is_none() && !stroke.upright && !stroke.done {
            self.pushed = self.at.and_then(|p| self.card_at(p)).map(|i| self.cards[i].id);
        }
        let Some(id) = self.pushed else {
            return false;
        };
        if let Some(card) = self.cards.iter_mut().find(|c| c.id == id) {
            card.side.hold(true);
            card.side.jump(stroke.far * 1.6);
        }
        if stroke.done {
            self.pushed = None;
            self.let_go(shell, id, stroke.speed * 1.6);
        }
        true
    }

    fn let_go(&mut self, shell: &Shell, id: u32, speed: f32) {
        let width = self.width;
        if let Some(card) = self.cards.iter_mut().find(|c| c.id == id) {
            let far = card.side.target + speed * 0.16;
            card.side.hold(false);
            if far.abs() > width * 0.35 {
                card.thrown = true;
                card.side.set(far.signum() * card.side.target.abs().max(width * 1.2));
                shell.notes.borrow_mut().dismiss(id);
            } else {
                card.side.set(0.0);
            }
        }
    }

    pub fn input(&mut self, shell: &Shell, input: Input) -> bool {
        match input {
            Input::Move(p) => self.at = Some(p),
            Input::Leave => self.at = None,
            _ => {}
        }
        let under = self.at.and_then(|p| self.card_at(p));
        for (i, card) in self.cards.iter_mut().enumerate() {
            card.hovered = Some(i) == under;
        }
        let local_hit = |cards: &Vec<Card>, at: Option<[f32; 2]>, right: f32, width: f32| -> Option<(u32, Hit)> {
            let p = at?;
            let i = cards.iter().position(|c| !c.leaving && inside([c.x(right, width), c.y.value, width, c.height], p))?;
            let card = &cards[i];
            let local = [p[0] - card.x(right, width), p[1] - card.y.value];
            let hit = card
                .hits
                .iter()
                .find(|(_, r)| inside(*r, local))
                .map_or(Hit::Card, |(h, _)| h.clone());
            Some((card.id, hit))
        };
        match input {
            Input::Press(LEFT) => {
                if let (Some(p), Some(i)) = (self.at, under) {
                    self.grab = Some((self.cards[i].id, p[0], false));
                    self.speed = 0.0;
                    self.last_move = None;
                }
            }
            Input::Move(p) => {
                if let Some((id, from, dragging)) = self.grab {
                    let far = p[0] - from;
                    if !dragging && far.abs() > 5.0 {
                        self.grab = Some((id, from, true));
                    }
                    if self.grab.is_some_and(|g| g.2) {
                        let now = Instant::now();
                        if let Some((then, before)) = self.last_move {
                            let dt = now.duration_since(then).as_secs_f32().max(0.001);
                            self.speed += ((far - before) / dt - self.speed) * 0.5;
                        }
                        self.last_move = Some((now, far));
                        if let Some(card) = self.cards.iter_mut().find(|c| c.id == id) {
                            card.side.hold(true);
                            card.side.jump(far);
                            card.side.set(far);
                        }
                    }
                }
            }
            Input::Release(LEFT) => {
                if let Some((id, _, dragging)) = self.grab.take() {
                    if dragging {
                        let speed = self.speed;
                        self.let_go(shell, id, speed);
                    } else if let Some((hit_id, hit)) = local_hit(&self.cards, self.at, self.right, self.width)
                        && hit_id == id
                    {
                        let mut notes = shell.notes.borrow_mut();
                        match hit {
                            Hit::Close => notes.dismiss(id),
                            Hit::Action(key) => notes.invoke(id, &key),
                            Hit::Card => notes.activate(id),
                            Hit::Reply => {
                                if self.typing.as_ref().is_none_or(|t| t.0 != id) {
                                    self.typing = Some((id, Field::default()));
                                }
                            }
                            Hit::Send => {
                                let text = self.typing.as_ref().filter(|t| t.0 == id).map(|t| t.1.text.trim().to_owned());
                                if let Some(text) = text.filter(|t| !t.is_empty()) {
                                    self.typing = None;
                                    notes.reply(id, &text);
                                }
                            }
                        }
                    }
                }
            }
            Input::Release(MIDDLE) => {
                if let Some(i) = under {
                    shell.notes.borrow_mut().dismiss(self.cards[i].id);
                }
            }
            _ => {}
        }
        true
    }

    pub fn draw(&mut self, shell: &Shell, paint: &mut Paint, passes: &mut Vec<Pass>) {
        let width = self.width;
        for card in self.cards.iter_mut().filter(|c| c.gone(width)) {
            card.tube.free(paint.renderer);
            if let Some(texture) = card.picture.take() {
                paint.renderer.remove(texture);
            }
        }
        self.cards.retain(|c| !c.gone(width));
        let notes = shell.notes.borrow();
        let theme = &shell.theme;
        for card in &mut self.cards {
            let Some(note) = notes.get(card.id).cloned().or_else(|| None) else {
                // Closed while it flies away: it keeps no face.
                if card.leaving {
                    continue;
                }
                continue;
            };
            if card.picture.is_none()
                && let Some(image) = &note.image
                && let Ok(texture) = paint.renderer.texture(image.width, image.height, chili_gfx::renderer::FORMAT, false)
            {
                let _ = paint.renderer.write(texture, [0, 0, image.width, image.height], &image.pixels);
                card.picture = Some(texture);
            }
            card.height = height(paint, &note, width, 3);
            let rect = [card.x(self.right, width), card.y.value, width, card.height];
            let hovered = card.hovered;
            let picture = card.picture;
            let mut hits = Vec::new();
            let typing = self.typing.as_mut().filter(|t| t.0 == card.id).map(|t| &mut t.1);
            card.tube.draw(paint, passes, theme, &shell.look, rect, |paint, _| {
                face(shell, paint, &note, [width, rect[3]], Face { hovered, plain: false, divided: false, lines: 3 }, picture, &mut hits, typing);
            });
            card.hits = hits;
        }
    }

    pub fn input_region(&self) -> Vec<[i32; 4]> {
        let mut region: Vec<[i32; 4]> = self
            .cards
            .iter()
            .filter(|c| !c.leaving)
            .map(|c| {
                [
                    c.x(self.right, self.width) as i32,
                    c.y.value as i32,
                    self.width as i32,
                    c.height as i32,
                ]
            })
            .collect();
        if self.grab.is_some() || self.pushed.is_some() {
            region.push([0, 0, 1 << 15, 1 << 15]);
        }
        region
    }

    pub fn free(&mut self, renderer: &mut Renderer) {
        for card in &mut self.cards {
            card.tube.free(renderer);
            if let Some(texture) = card.picture.take() {
                renderer.remove(texture);
            }
        }
    }
}

fn body_width(width: f32) -> f32 {
    width - 72.0 - 14.0
}

/// How a card is drawn.
#[derive(Debug, Clone, Copy)]
pub struct Face {
    pub hovered: bool,
    /// A row of a list, without a plate of its own.
    pub plain: bool,
    /// A line above it.
    pub divided: bool,
    /// The most lines of its body.
    pub lines: u32,
}

pub fn height(paint: &mut Paint, note: &Note, width: f32, lines: u32) -> f32 {
    let line = paint.measure("A", Font::mono(LETTERS))[1];
    let mut content = line;
    if !note.body.is_empty() {
        let body = paint.layout(&note.body, Font::mono(LETTERS), Some(body_width(width)));
        content += 2.0 + body.height.min(line * lines as f32);
    }
    if note.buttons().next().is_some() {
        content += 6.0 + 32.0 + 4.0;
    }
    if note.reply.is_some() {
        content += 6.0 + 34.0 + 4.0;
    }
    let mate = if note.mate.is_some() { MATE } else { 0.0 };
    (content + 26.0).max(72.0) + mate
}

/// The name or the file of its icon.
pub fn icon(shell: &Shell, note: &Note) -> String {
    if !note.image_path.is_empty() {
        return note.image_path.clone();
    }
    if !note.icon.is_empty() {
        return note.icon.trim_start_matches("file://").to_owned();
    }
    let apps = shell.apps.borrow();
    let wanted = if note.desktop.is_empty() { &note.app } else { &note.desktop };
    let app = apps.list.iter().find(|e| e.id.eq_ignore_ascii_case(wanted) || e.name.eq_ignore_ascii_case(wanted));
    app.map(|e| e.icon.clone()).unwrap_or_default()
}

/// Above one of another computer stands its name, so tall.
const MATE: f32 = 26.0;

pub fn face(
    shell: &Shell,
    paint: &mut Paint,
    note: &Note,
    size: [f32; 2],
    look: Face,
    picture: Option<TextureId>,
    hits: &mut Vec<(Hit, [f32; 4])>,
    typing: Option<&mut Field>,
) {
    let theme = &shell.theme;
    let [w, h] = size;
    let hovered = look.hovered;
    if !look.plain {
        Plate {
            bright: hovered,
            ..Plate::default()
        }
        .draw(paint, theme, shell.look.drift, [0.0, 0.0, w, h]);
    }
    if look.divided {
        paint.rect([0.0, 0.0, w, 1.0], theme.edge(), 0.0);
    }
    let urgent = note.urgency == Urgency::Critical;
    let mut y = 12.0;
    if let Some(mate) = &note.mate {
        // A tint, a stripe at the side and the name of the computer.
        paint.rect([1.0, 1.0, w - 2.0, h - 2.0], alpha(theme.accent, 0.08), if look.plain { 0.0 } else { RADIUS });
        paint.rect([0.0, RADIUS, 4.0, h - 2.0 * RADIUS], theme.accent, 2.0);
        let font = Font::mono(LETTERS - 2.0);
        let name = paint.elided(&mate.name.to_uppercase(), font, w - 90.0);
        let size = paint.measure(&name, font);
        let tag = [14.0, 10.0, 8.0 + 16.0 + 6.0 + size[0] + 8.0, 20.0];
        paint.rect(tag, theme.accent, RADIUS.min(6.0));
        paint.centered("computer", Font::icons(16.0), [tag[0] + 8.0, tag[1], 16.0, tag[3]], theme.surface);
        paint.label(&name, font, tag[0] + 30.0, tag[1] + (tag[3] - size[1]) / 2.0, theme.surface);
        y += MATE;
    }
    let icon_box = [14.0, y + 2.0, 44.0, 44.0];
    paint.rect(icon_box, if urgent { theme.error } else { theme.field() }, RADIUS);
    let image = picture.or_else(|| {
        let name = icon(shell, note);
        shell.icons.borrow_mut().get(&name, (88.0 * paint.scale / 2.0).round() as u32 * 2)
    });
    match image {
        Some(texture) => paint.image(texture, icon_box, RADIUS, 1.0),
        None => paint.centered(
            if urgent { "priority_high" } else { "notifications" },
            Font::icons(20.0),
            icon_box,
            if urgent { theme.surface } else { theme.text },
        ),
    }
    let font = Font::mono(LETTERS);
    let x = 72.0;
    let right = w - 14.0;
    let summary = if note.summary.is_empty() { &note.app } else { &note.summary };
    let stamp = {
        let since = note.arrived.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
        let local = time::at(since);
        format!("{}:{}", local.hours(), local.minutes())
    };
    let side = if hovered { "×".to_owned() } else { stamp };
    let side_size = paint.measure(&side, font);
    let side_x = right - side_size[0].max(if hovered { 22.0 } else { 0.0 });
    let line = side_size[1];
    paint.with_clip([x, y, (side_x - 8.0 - x).max(0.0), line], |paint| {
        paint.label(summary, font, x, y, if urgent { theme.error } else { theme.accent });
    });
    if hovered {
        let close = [side_x - 8.0, y - 8.0, right - side_x + 16.0, line + 16.0];
        let over = false;
        paint.label("×", font, right - side_size[0], y, if over { theme.error } else { theme.text });
        hits.push((Hit::Close, close));
    } else {
        paint.label(&side, font, side_x, y, theme.text_dim);
    }
    y += line + 2.0;
    if !note.body.is_empty() {
        let body = paint.layout(&note.body, font, Some(body_width(w)));
        let tall = body.height.min(line * look.lines as f32);
        paint.with_clip([x, y, body_width(w), tall], |paint| {
            paint.draw_layout(&body, x, y, theme.text);
        });
        y += tall;
    }
    let buttons: Vec<&(String, String)> = note.buttons().collect();
    if !buttons.is_empty() {
        y += 6.0;
        let mut bx = x;
        for (key, label) in buttons {
            let words = label.to_uppercase();
            let size = paint.measure(&words, font);
            let bw = size[0] + 24.0;
            if bx + bw > right && bx > x {
                break;
            }
            let rect = [bx, y, bw, 32.0];
            paint.outline(rect, [0.0; 4], theme.edge(), 1.0, RADIUS);
            paint.label(&words, font, bx + 12.0, y + (32.0 - size[1]) / 2.0, theme.text);
            hits.push((Hit::Action(key.clone()), rect));
            bx += bw + 12.0;
        }
        y += 32.0;
    }
    if let Some(hint) = &note.reply {
        y += 6.0;
        let send = [right - 34.0, y, 34.0, 34.0];
        let field = [x, y, send[0] - 8.0 - x, 34.0];
        let focused = typing.is_some();
        paint.rect(field, theme.field(), RADIUS);
        if focused {
            paint.outline(field, [0.0; 4], theme.accent, 1.0, RADIUS);
        }
        let inner = [field[0] + 10.0, field[1], field[2] - 20.0, field[3]];
        let empty = typing.as_ref().is_none_or(|f| f.text.is_empty());
        match typing {
            Some(typing) => typing.draw(paint, theme, inner, 1.0, hint, true),
            None => {
                let size = paint.measure(hint, font);
                paint.with_clip(inner, |paint| {
                    paint.label(hint, font, inner[0], inner[1] + (inner[3] - size[1]) / 2.0, theme.text_dim);
                });
            }
        }
        paint.outline(send, [0.0; 4], theme.edge(), 1.0, RADIUS);
        paint.centered("send", Font::icons(18.0), send, if empty { theme.text_dim } else { theme.accent });
        hits.push((Hit::Reply, field));
        hits.push((Hit::Send, send));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_goes_by_the_clock_and_not_by_the_frames() {
        let start = Instant::now();
        let after = |seconds: u64| start + Duration::from_secs(seconds);
        let mut left = Countdown::new(5.0);
        assert!(!left.step(start, true));
        assert_eq!(left.ends(), Some(after(5)));
        // One frame in all this time.
        assert!(left.step(after(5), true));
    }

    #[test]
    fn a_card_waits_under_the_pointer() {
        let start = Instant::now();
        let after = |seconds: u64| start + Duration::from_secs(seconds);
        let mut left = Countdown::new(5.0);
        left.step(start, true);
        assert!(!left.step(after(2), false));
        assert_eq!(left.ends(), None);
        assert!(!left.step(after(60), true));
        assert_eq!(left.ends(), Some(after(63)));
        assert!(left.step(after(63), true));
    }
}
