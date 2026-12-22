use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::{
    shell::Shell,
    ui::{
        input::{Input, LEFT, Pointer, inside},
        marks::charge,
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS},
    },
};

use super::words;

const ROW: f32 = 58.0;

/// A line of a list of devices.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: String,
    pub icon: String,
    pub title: String,
    pub detail: String,
    pub active: bool,
    pub busy: bool,
    /// Room under the row for more.
    pub extra: f32,
}

#[derive(Debug, Clone, PartialEq)]
enum Hit {
    Toggle,
    Row(String),
    Extra(String),
}

/// What the hand did to the list.
#[derive(Debug, Clone, PartialEq)]
pub enum Done {
    Toggled,
    Clicked(String),
    /// The button under a row.
    Extra(String),
}

/// A popup with a title, a switch and a list of devices under them.
pub struct ListPart {
    pub title: &'static str,
    pub empty: &'static str,
    knob: Spring,
    scroll: Spring,
    pointer: Pointer,
    hits: Vec<(Hit, [f32; 4])>,
    pressed: Option<Hit>,
    /// The list is longer than its room by this much.
    more: f32,
    busy: bool,
    /// How tall the line with the title and the switch is; without one somebody else draws them.
    pub head: f32,
    /// Room between the title and the rows, for a card the owner draws.
    pub top: f32,
}

impl ListPart {
    pub fn new(title: &'static str, empty: &'static str, checked: bool) -> Self {
        Self {
            title,
            empty,
            knob: Spring::new(if checked { 1.0 } else { 0.0 }, 620.0, 27.0),
            scroll: Spring::new(0.0, 520.0, 40.0).precision(0.1),
            pointer: Pointer::default(),
            hits: Vec::new(),
            pressed: None,
            more: 0.0,
            busy: false,
            head: 46.0,
            top: 0.0,
        }
    }

    pub fn update(&mut self, checked: bool, dt: f32) -> bool {
        self.knob.set(if checked { 1.0 } else { 0.0 });
        let a = self.knob.step(dt);
        let b = self.scroll.step(dt);
        a || b
    }

    /// The spinner of a busy row turns.
    pub fn deadline(&self) -> Option<Instant> {
        if !self.busy {
            return None;
        }
        let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let left = 110 - (since.as_millis() % 110) as u64;
        Some(Instant::now() + Duration::from_millis(left))
    }

    pub fn scrolls(&self) -> bool {
        self.more > 1.0
    }

    pub fn input(&mut self, input: Input) -> (bool, Option<Done>) {
        self.pointer.feed(input);
        let hit = self
            .pointer
            .at
            .and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p)))
            .map(|(h, _)| h.clone());
        match input {
            Input::Move(_) | Input::Leave => (true, None),
            Input::Press(LEFT) => {
                self.pressed = hit;
                (true, None)
            }
            Input::Release(LEFT) => {
                let pressed = self.pressed.take();
                let done = match (pressed, hit) {
                    (Some(a), Some(b)) if a == b => Some(match a {
                        Hit::Toggle => Done::Toggled,
                        Hit::Row(id) => Done::Clicked(id),
                        Hit::Extra(id) => Done::Extra(id),
                    }),
                    _ => None,
                };
                (true, done)
            }
            Input::Scroll { dy, fingers } => {
                let step = crate::ui::input::scrolled(dy, fingers, 58.0);
                let to = (self.scroll.target + step).clamp(0.0, self.more.max(0.0));
                if fingers {
                    self.scroll.jump(to);
                } else {
                    self.scroll.set(to);
                }
                (true, None)
            }
            _ => (false, None),
        }
    }

    pub fn draw(
        &mut self,
        shell: &Shell,
        paint: &mut Paint,
        size: [f32; 2],
        checked: bool,
        rows: &[Row],
        mut extra: impl FnMut(&mut Paint, &Row, [f32; 4]),
    ) {
        let theme = &shell.theme;
        let [w, h] = size;
        self.hits.clear();
        if self.head > 0.0 {
            let title = paint.measure(&self.title.to_uppercase(), Font::mono(LETTERS));
            words(
                paint,
                self.title,
                LETTERS,
                18.0,
                (46.0 - title[1]) / 2.0,
                if checked { theme.text } else { theme.text_dim },
            );
            // The switch.
            let toggle = [w - 38.0 - 18.0, 14.0, 38.0, 19.0];
            let pressed = self.pressed == Some(Hit::Toggle);
            paint.outline(
                toggle,
                if checked { theme.text } else { theme.surface },
                if checked { theme.text } else { theme.text_dim },
                1.0,
                9.5,
            );
            let run = toggle[2] - 19.0;
            let knob_w = 11.0 + (self.knob.velocity.abs() * 0.9).min(9.0) + if pressed { 3.0 } else { 0.0 };
            let kx = (4.0 + run * self.knob.value - (knob_w - 11.0) / 2.0)
                .clamp(3.0, toggle[2] - knob_w - 3.0);
            paint.rect(
                [toggle[0] + kx, toggle[1] + 4.0, knob_w, 11.0],
                if checked { theme.surface } else { theme.text_dim },
                5.5,
            );
            self.hits.push((Hit::Toggle, [toggle[0] - 8.0, toggle[1] - 8.0, toggle[2] + 16.0, toggle[3] + 16.0]));
        }

        let area = [6.0, self.head + self.top, w - 12.0, h - self.head - self.top - 6.0];
        self.more = rows.iter().map(|r| ROW + r.extra).sum::<f32>() - area[3];
        if self.scroll.target > self.more.max(0.0) {
            self.scroll.set(self.more.max(0.0));
        }
        if rows.is_empty() {
            let text = if checked { self.empty } else { "Off" };
            let m = paint.measure(text, Font::mono(LETTERS));
            paint.label(text, Font::mono(LETTERS), (w - m[0]) / 2.0, area[1] + 60.0, theme.text_dim);
        }
        self.busy = rows.iter().any(|r| r.busy);
        let spin = (SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            / 110
            % 4) as usize;
        let at = self.pointer.at;
        paint.with_clip(area, |paint| {
            let mut y = area[1] - self.scroll.value;
            for row in rows {
                let top = y;
                y += ROW + row.extra;
                if row.extra > 0.0 {
                    let under = [area[0], top + ROW, area[2], row.extra];
                    extra(paint, row, under);
                    // The button at the end of it.
                    let button = [under[0] + under[2] - 12.0 - 40.0, under[1], 40.0, under[3] - 12.0];
                    self.hits.push((Hit::Extra(row.id.clone()), button));
                }
                let y = top;
                if y + ROW < area[1] || y > area[1] + area[3] {
                    continue;
                }
                let rect = [area[0], y, area[2], ROW];
                let hovered = at.is_some_and(|p| inside(rect, p) && inside(area, p));
                if row.active {
                    charge(paint, theme, shell.look.drift, rect, RADIUS);
                } else if hovered {
                    paint.rect(rect, theme.hover(), RADIUS);
                }
                let icon = paint.layout(&row.icon, Font::icons(20.0), None);
                paint.draw_layout(&icon, rect[0] + 14.0, y + (ROW - icon.height) / 2.0, theme.text);
                let text_w = rect[2] - 50.0 - 48.0;
                let title = paint.layout(&row.title, Font::mono(LETTERS), Some(text_w));
                let detail = (!row.detail.is_empty())
                    .then(|| paint.layout(&row.detail, Font::mono(LETTERS), Some(text_w)));
                let line = title.height.min(LETTERS * 1.4);
                let total = line + detail.as_ref().map_or(0.0, |_| line);
                let ty = y + (ROW - total) / 2.0;
                paint.with_clip([rect[0] + 50.0, y, text_w, ROW], |paint| {
                    paint.draw_layout(&title, rect[0] + 50.0, ty, theme.text);
                    if let Some(detail) = &detail {
                        paint.draw_layout(
                            detail,
                            rect[0] + 50.0,
                            ty + line,
                            if row.active { theme.text } else { theme.dull() },
                        );
                    }
                });
                if row.busy {
                    let mark = ["|", "/", "-", "\\"][spin];
                    let m = paint.measure(mark, Font::mono(LETTERS));
                    paint.label(mark, Font::mono(LETTERS), rect[0] + rect[2] - 14.0 - m[0], y + (ROW - m[1]) / 2.0, theme.accent);
                }
                self.hits.push((Hit::Row(row.id.clone()), rect));
            }
        });
        // Rows hidden by the clip are not to be hit.
        self.hits.retain(|(hit, r)| {
            *hit == Hit::Toggle || (r[1] + r[3] > area[1] && r[1] < area[1] + area[3])
        });
    }
}
