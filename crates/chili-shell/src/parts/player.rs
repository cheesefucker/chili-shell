//! What plays now: the cover, the track, a field to seek along and the keys of the player.

use chili_gfx::Pass;

use super::{Part, rule, words};
use crate::{
    shell::Shell,
    system::mpris::{Ask, Player as Playing},
    ui::{
        button::Button,
        input::{Input, LEFT, Pointer, Stroke, inside},
        marks::Marks,
        motion::Spring,
        paint::Paint,
        theme::LETTERS,
    },
};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Cover,
    Next,
    Field,
    Key(usize),
}

pub struct Player {
    pointer: Pointer,
    place: Spring,
    grab: Spring,
    /// Where the hand drags the track to, from 0 to 1.
    sought: Option<f32>,
    /// Where it was when two fingers took the field.
    from: Option<f32>,
    hits: Vec<(Hit, [f32; 4])>,
    pressed: Option<Hit>,
    field: [f32; 4],
    loud: Spring,
    listening: bool,
}

fn time(seconds: f64) -> String {
    let total = seconds.max(0.0).floor() as u64;
    let (hours, minutes, rest) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{rest:02}")
    } else {
        format!("{minutes}:{rest:02}")
    }
}

fn finite(player: &Playing) -> bool {
    player.length > 0.0 && player.length < 360000.0
}

impl Player {
    pub fn new() -> Self {
        Self {
            pointer: Pointer::default(),
            place: Spring::new(0.0, 400.0, 40.0).precision(0.0005),
            grab: Spring::new(0.0, 260.0, 20.0),
            sought: None,
            from: None,
            hits: Vec::new(),
            pressed: None,
            field: [0.0; 4],
            loud: Spring::new(0.0, 420.0, 34.0).precision(0.01),
            listening: false,
        }
    }

    fn part_at(&self, x: f32) -> f32 {
        ((x - self.field[0]) / self.field[2]).clamp(0.0, 1.0)
    }
}

impl Part for Player {
    fn busy(&self) -> bool {
        self.sought.is_some()
    }

    fn fingers(&mut self, shell: &Shell, stroke: Stroke) -> bool {
        if self.from.is_none() {
            let over = self.pointer.at.is_some_and(|p| self.hits.iter().any(|(h, r)| *h == Hit::Field && inside(*r, p)));
            let able = shell.players.borrow().active().is_some_and(|p| finite(p) && p.can_seek);
            if stroke.upright || stroke.done || !over || !able {
                return false;
            }
            self.from = Some(self.place.value);
        }
        let from = self.from.unwrap_or(0.0);
        if !stroke.done {
            self.sought = Some((from + stroke.far * 1.3 / self.field[2].max(1.0)).clamp(0.0, 1.0));
            return true;
        }
        self.from = None;
        let players = shell.players.borrow();
        if let Some(part) = self.sought.take()
            && let Some(player) = players.active()
        {
            let _ = shell.music.send(Ask::SetPosition(player.bus.clone(), part as f64 * player.length));
        }
        true
    }

    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        let players = shell.players.borrow();
        let player = players.active();
        let progress = player
            .filter(|p| finite(p))
            .map_or(0.0, |p| (p.now() / p.length).clamp(0.0, 1.0) as f32);
        self.place.hold(self.sought.is_some());
        self.place.set(self.sought.unwrap_or(progress));
        self.grab.set(if self.sought.is_some() { 1.0 } else { 0.0 });
        if !self.listening {
            self.listening = true;
            shell.listen(true);
        }
        let playing = player.is_some_and(|p| p.playing);
        self.loud.set(if playing { (crate::system::audio::peak().powf(0.6) * 1.2).min(1.2) } else { 0.0 });
        let moving = self.place.step(dt) | self.grab.step(dt) | self.loud.step(dt);
        // The field and the time go on while it plays.
        moving || player.is_some_and(|p| p.playing)
    }

    fn close(&mut self, shell: &Shell) {
        if self.listening {
            self.listening = false;
            shell.listen(false);
        }
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        let hit = self.pointer.at.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(h, _)| *h);
        let mut players = shell.players.borrow_mut();
        let Some(player) = players.active().cloned() else {
            return true;
        };
        let bus = player.bus.clone();
        let send = |ask: Ask| {
            let _ = shell.music.send(ask);
        };
        match input {
            Input::Press(LEFT) => {
                self.pressed = hit;
                if hit == Some(Hit::Field) && finite(&player) && player.can_seek {
                    self.sought = self.pointer.at.map(|p| self.part_at(p[0]));
                }
            }
            Input::Move(p) => {
                if self.sought.is_some() {
                    self.sought = Some(self.part_at(p[0]));
                }
            }
            Input::Release(LEFT) => {
                if let Some(part) = self.sought.take() {
                    send(Ask::SetPosition(bus.clone(), part as f64 * player.length));
                    return true;
                }
                if self.pressed.take() == hit {
                    match hit {
                        Some(Hit::Cover) if player.can_raise => {
                            shell.panels.borrow_mut().close();
                            send(Ask::Raise(bus));
                        }
                        Some(Hit::Next) => {
                            let all: Vec<String> = players.all.iter().map(|p| p.bus.clone()).collect();
                            if all.len() > 1 {
                                let at = all.iter().position(|b| *b == bus).unwrap_or(0);
                                players.picked = Some(all[(at + 1) % all.len()].clone());
                            }
                        }
                        Some(Hit::Key(0)) => {
                            if let Some(on) = player.shuffle {
                                send(Ask::Shuffle(bus, !on));
                            }
                        }
                        Some(Hit::Key(1)) => send(Ask::Previous(bus)),
                        Some(Hit::Key(2)) => send(Ask::Toggle(bus)),
                        Some(Hit::Key(3)) => send(Ask::Next(bus)),
                        Some(Hit::Key(4)) => {
                            if let Some(state) = &player.looping {
                                let next = match state.as_str() {
                                    "None" => "Playlist",
                                    "Playlist" => "Track",
                                    _ => "None",
                                };
                                send(Ask::Loop(bus, next.into()));
                            }
                        }
                        _ => {}
                    }
                }
            }
            Input::Scroll { dy, fingers: false } => {
                if hit == Some(Hit::Field) && finite(&player) && player.can_seek {
                    let to = (player.now() - dy as f64 * 5.0).clamp(0.0, player.length - 1.0);
                    send(Ask::SetPosition(bus, to));
                }
            }
            _ => {}
        }
        !matches!(input, Input::Scroll { fingers: true, .. })
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, _h] = size;
        let players = shell.players.borrow();
        let player = players.active();
        let playing = player.is_some_and(|p| p.playing);
        let clock = if playing { shell.look.time } else { shell.look.drift };
        let hovered = self.pointer.at.and_then(|p| self.hits.iter().find(|(_, r)| inside(*r, p))).map(|(h, _)| h);
        let mut hits = Vec::new();
        // The cover, melting to the beat, or a scope without one.
        let cover = [18.0, 18.0, 145.0, 145.0];
        let art = player.map(|p| p.art.clone()).unwrap_or_default();
        let texture = shell.art(&art);
        match texture {
            Some(texture) => Marks::new(theme, "melt").texture(1, texture).draw(paint, cover, |u| {
                u.float(clock).float(self.loud.value.clamp(0.0, 1.0));
            }),
            None => Marks::new(theme, "gauge").draw(paint, cover, |u| {
                u.float(clock * 0.6).float(1.0).float(0.1).float(40.0).mat4([0.0; 16]).mat4([0.0; 16]).mat4([0.0; 16]);
            }),
        }
        paint.outline([cover[0] - 4.0, cover[1] - 4.0, cover[2] + 8.0, cover[3] + 8.0], [0.0; 4], theme.text_dim, 1.0, 14.0);
        hits.push((Hit::Cover, cover));
        let x = 185.0;
        let width = w - x - 18.0;
        let title = match player {
            None => "Nothing is playing".to_owned(),
            Some(p) if p.title.is_empty() => p.identity.clone(),
            Some(p) => p.title.clone(),
        };
        paint.with_clip([x, 0.0, width, 200.0], |paint| {
            words(paint, &title, LETTERS, x, 18.0, theme.text);
            if let Some(p) = player {
                words(paint, &p.artist, LETTERS, x, 45.0, theme.text_dim);
                let others = players.all.len() > 1;
                let line = if others {
                    let at = players.all.iter().position(|o| o.bus == p.bus).unwrap_or(0);
                    format!("{} {}/{}", p.identity, at + 1, players.all.len())
                } else {
                    p.album.clone()
                };
                words(paint, &line, LETTERS, x, 73.0, if others { theme.accent } else { theme.text_dim });
                if others {
                    hits.push((Hit::Next, [x - 4.0, 69.0, width + 8.0, 26.0]));
                }
            }
        });
        Marks::new(theme, "bands").draw(paint, [x, 105.0, 320.0_f32.min(width), 58.0], |u| {
            u.float(clock).float(self.loud.value.max(0.0)).float(32.0);
        });
        rule(paint, theme, 0.0, 180.0, w, false);
        // The track, to seek along.
        self.field = [18.0, 188.0, w - 35.0, 60.0];
        let seed = title.chars().fold(0u32, |sum, c| (sum * 31 + c as u32) % 997) as f32 / 99.7;
        let level = if player.is_some_and(finite) { self.place.value.clamp(0.0, 1.0) } else { 0.0 };
        Marks::new(theme, "track")
            .opacity(if player.is_none() { 0.35 } else { 1.0 })
            .draw(paint, self.field, |u| {
                u.float(clock).float(level).float(self.grab.value).float(self.loud.value.clamp(0.0, 1.0)).float(seed);
            });
        hits.push((Hit::Field, [0.0, self.field[1], w, self.field[3]]));
        if let Some(p) = player {
            let now = self.sought.map_or(p.now(), |s| s as f64 * p.length);
            words(paint, &time(now), LETTERS, 18.0, 251.0, theme.text);
            if finite(p) {
                let text = time(p.length);
                let tw = super::words_width(paint, &text, LETTERS);
                words(paint, &text, LETTERS, w - 18.0 - tw, 251.0, theme.text_dim);
            }
        }
        // The keys.
        let looping = player.and_then(|p| p.looping.clone());
        let keys: [(f32, &str, bool, bool); 5] = [
            (73.0, "shuffle", player.is_some_and(|p| p.shuffle.is_some()), player.is_some_and(|p| p.shuffle == Some(true))),
            (103.0, "skip_previous", player.is_some_and(|p| p.can_previous), false),
            (125.0, if playing { "pause" } else { "play_arrow" }, player.is_some_and(|p| p.can_play), true),
            (103.0, "skip_next", player.is_some_and(|p| p.can_next), false),
            (
                73.0,
                if looping.as_deref() == Some("Track") { "repeat_one" } else { "repeat" },
                looping.is_some(),
                looping.as_deref().is_some_and(|l| l != "None"),
            ),
        ];
        let mut kx = 18.0;
        for (i, (kw, icon, enabled, active)) in keys.into_iter().enumerate() {
            let rect = [kx, 280.0, kw, 33.0];
            let mut button = Button::icon(icon);
            button.enabled = enabled;
            button.active = active && enabled;
            button.hovered = hovered == Some(&Hit::Key(i));
            button.pressed = button.hovered && self.pressed == Some(Hit::Key(i));
            button.draw(paint, theme, rect);
            if enabled {
                hits.push((Hit::Key(i), rect));
            }
            kx += kw + 4.0;
        }
        self.hits = hits;
    }
}
