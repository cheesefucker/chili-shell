//! Short messages about changes in the system: the layout, the locks, the modes, the sound, the
//! power and the connections. Each one jumps into the bottom right corner of the focused screen
//! and leaves by itself.

use std::time::{Duration, Instant};

use chili_services::config::Toast;

use crate::{
    shell::Shell,
    ui::{
        marks::Plate,
        motion::Spring,
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS, alpha},
    },
};

/// The first values after the start are not a change.
const SETTLE: Duration = Duration::from_secs(3);
/// A network may drop for a moment while it is being changed.
const LOST: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq)]
pub struct Brief {
    key: String,
    icon: String,
    /// Words instead of the icon, like the name of a layout.
    badge: String,
    title: String,
    detail: String,
    urgent: bool,
    until: Instant,
}

/// What is watched, to see what changed.
#[derive(Debug, Clone, PartialEq, Default)]
struct Seen {
    layout: String,
    caps: bool,
    num: bool,
    tablet: bool,
    rotation_locked: bool,
    silent: bool,
    awake: bool,
    night: bool,
    recording: bool,
    profile: String,
    source: String,
    mic_muted: bool,
    sink: String,
    charging: Option<bool>,
    wifi: String,
    devices: Vec<(String, String, bool)>,
}

#[derive(Default)]
pub struct Briefs {
    /// Oldest first.
    pub list: Vec<Brief>,
    started: Option<Instant>,
    seen: Option<Seen>,
    /// The network that was connected, and since when it is gone.
    wifi: String,
    lost: Option<Instant>,
    warned: u32,
}

fn on_off(on: bool) -> &'static str {
    if on { "On" } else { "Off" }
}

impl Briefs {
    fn ready(&self) -> bool {
        self.started.is_some_and(|at| at.elapsed() > SETTLE)
    }

    fn show(&mut self, shell: &Shell, kind: Option<Toast>, key: &str, icon: &str, title: &str, detail: &str, urgent: bool) {
        self.show_with(shell, kind, Brief {
            key: key.into(),
            icon: icon.into(),
            badge: String::new(),
            title: title.into(),
            detail: detail.into(),
            urgent,
            until: Instant::now() + Duration::from_millis(if urgent { 6000 } else { 1800 }),
        });
    }

    fn show_with(&mut self, shell: &Shell, kind: Option<Toast>, brief: Brief) {
        if !self.ready() || shell.state.locked {
            return;
        }
        if let Some(kind) = kind {
            if !shell.config.toasts.show.contains(&kind) {
                return;
            }
            // The quick settings show these themselves.
            if matches!(kind, Toast::Modes | Toast::Connections) && shell.panels.borrow().part_open("modes") {
                return;
            }
        }
        match self.list.iter_mut().find(|b| b.key == brief.key) {
            Some(old) => *old = brief,
            None => self.list.push(brief),
        }
        let extra = self.list.len().saturating_sub(3);
        self.list.drain(..extra);
    }

    fn toggled(&mut self, shell: &Shell, kind: Toast, key: &str, icon: &str, title: &str, on: bool) {
        self.show(shell, Some(kind), key, icon, title, on_off(on), false);
    }

    /// What came of a picture with plans.
    pub fn plan(&mut self, shell: &Shell, title: &str, detail: &str, wrong: bool) {
        self.show(shell, None, "plan", if wrong { "warning" } else { "calendar_month" }, title, detail, wrong);
    }

    /// A failure that the services told about.
    pub fn error(&mut self, shell: &Shell, message: &str) {
        self.show(shell, None, "error", "warning", "Error", message, true);
    }

    /// About another computer.
    pub fn link(&mut self, shell: &Shell, title: &str, detail: &str, wrong: bool) {
        self.show(shell, None, "link", if wrong { "warning" } else { "computer" }, title, detail, wrong);
    }

    /// About the language models of the keyboard.
    pub fn model(&mut self, shell: &Shell, message: &str, good: bool) {
        self.show(shell, None, "model", if good { "keyboard" } else { "warning" }, "Keyboard", message, !good);
    }

    pub fn deadline(&self) -> Option<Instant> {
        let settle = self.started.filter(|_| !self.ready()).map(|at| at + SETTLE);
        self.list.iter().map(|b| b.until).chain(self.lost.map(|at| at + LOST)).chain(settle).min()
    }

    /// Looks at the shell for changes and forgets what is old; returns whether the list changed.
    pub fn look(&mut self, shell: &Shell) -> bool {
        self.started.get_or_insert_with(Instant::now);
        let before = self.list.clone();
        let now = Instant::now();
        self.list.retain(|b| b.until > now);
        let (night, recording) = {
            let mut tools = shell.tools.borrow_mut();
            (tools.night(), tools.recording().is_some())
        };
        let silent = shell.notes.borrow().silent;
        let seen = Seen {
            layout: shell.hypr.layout.clone(),
            caps: shell.state.caps_lock,
            num: shell.state.num_lock,
            tablet: shell.tablet(),
            rotation_locked: shell.state.rotation_locked,
            silent,
            awake: shell.awake.get(),
            night,
            recording,
            profile: shell.system.profile.clone(),
            source: shell.audio.source.as_ref().map(|s| s.name.clone()).unwrap_or_default(),
            mic_muted: shell.audio.source.as_ref().is_some_and(|s| s.muted),
            sink: shell.audio.sink.as_ref().map(|s| if s.description.is_empty() { s.name.clone() } else { s.description.clone() }).unwrap_or_default(),
            charging: shell.system.battery.as_ref().map(|_| shell.system.charging()),
            wifi: shell.system.network.wifi.as_ref().map(|w| w.ssid.clone()).unwrap_or_default(),
            devices: shell
                .system
                .bluetooth
                .as_ref()
                .map(|b| b.devices.iter().map(|d| (d.path.clone(), d.name.clone(), d.connected)).collect())
                .unwrap_or_default(),
        };
        let Some(old) = self.seen.replace(seen.clone()) else {
            self.wifi = seen.wifi.clone();
            return self.list != before;
        };
        if seen.layout != old.layout && !seen.layout.is_empty() {
            let title = shell.hypr.layout_title.clone();
            self.show_with(shell, Some(Toast::Layout), Brief {
                key: "layout".into(),
                icon: String::new(),
                badge: seen.layout.clone(),
                title,
                detail: String::new(),
                urgent: false,
                until: now + Duration::from_millis(1800),
            });
        }
        if seen.caps != old.caps {
            self.toggled(shell, Toast::Locks, "caps", "keyboard_capslock", "Caps Lock", seen.caps);
        }
        if seen.num != old.num {
            self.toggled(shell, Toast::Locks, "num", "dialpad", "Num Lock", seen.num);
        }
        if seen.tablet != old.tablet {
            self.toggled(shell, Toast::Modes, "tablet", if seen.tablet { "tablet" } else { "laptop_windows" }, "Tablet mode", seen.tablet);
        }
        if seen.rotation_locked != old.rotation_locked {
            let icon = if seen.rotation_locked { "screen_lock_rotation" } else { "screen_rotation" };
            self.toggled(shell, Toast::Modes, "rotation", icon, "Auto-rotate", !seen.rotation_locked);
        }
        if seen.silent != old.silent {
            self.toggled(shell, Toast::Modes, "silent", if seen.silent { "notifications_off" } else { "notifications" }, "Do not disturb", seen.silent);
        }
        if seen.awake != old.awake {
            self.toggled(shell, Toast::Modes, "awake", "coffee", "Keep awake", seen.awake);
        }
        if seen.night != old.night {
            self.toggled(shell, Toast::Modes, "night", "nightlight", "Night light", seen.night);
        }
        if seen.recording != old.recording {
            let (icon, detail) = if seen.recording { ("screen_record", "Started") } else { ("stop_circle", "Finished") };
            self.show(shell, Some(Toast::Modes), "recorder", icon, "Recording", detail, false);
        }
        if seen.profile != old.profile && !old.profile.is_empty() {
            let (icon, detail) = match seen.profile.as_str() {
                "power-saver" => ("energy_savings_leaf", "Power saver"),
                "performance" => ("bolt", "Performance"),
                _ => ("speed", "Balanced"),
            };
            self.show(shell, Some(Toast::Modes), "profile", icon, "Power", detail, false);
        }
        // A new default device brings a state of its own, which is not a change.
        if seen.mic_muted != old.mic_muted && seen.source == old.source && !seen.source.is_empty() {
            self.toggled(shell, Toast::Sound, "microphone", if seen.mic_muted { "mic_off" } else { "mic" }, "Microphone", !seen.mic_muted);
        }
        if seen.sink != old.sink && !seen.sink.is_empty() && !old.sink.is_empty() {
            self.show(shell, Some(Toast::Sound), "output", "media_output", "Sound output", &seen.sink, false);
        }
        let percent = shell.system.battery.as_ref().map_or(0, |b| b.percent);
        if let (Some(charging), Some(was)) = (seen.charging, old.charging)
            && charging != was
        {
            let (icon, title) = if charging { ("power", "Charger connected") } else { ("power_off", "On battery") };
            self.show(shell, Some(Toast::Power), "power", icon, title, &format!("{percent}%"), false);
        }
        // One warning for every level on the way down.
        if self.ready() {
            let level = match seen.charging {
                Some(false) => [5, 10, 20].into_iter().find(|l| percent <= *l).unwrap_or(100),
                _ => 0,
            };
            // Under the last one the alarm is there, see `alarm.rs`.
            if level > 0 && level < self.warned.max(1) && self.warned != 0 && !shell.system.battery_empty() {
                self.show(shell, Some(Toast::Power), "battery", "battery_alert", "Battery is low", &format!("{percent}%"), true);
            }
            self.warned = if level == 0 { 100 } else { level };
        }
        if seen.wifi != old.wifi {
            if seen.wifi.is_empty() {
                self.lost.get_or_insert(now);
            } else {
                self.lost = None;
                if seen.wifi != self.wifi {
                    self.wifi = seen.wifi.clone();
                    self.show(shell, Some(Toast::Connections), "wifi", "wifi", &seen.wifi, "Connected", false);
                }
            }
        }
        if self.lost.is_some_and(|at| at.elapsed() >= LOST) {
            self.lost = None;
            if !self.wifi.is_empty() {
                let last = std::mem::take(&mut self.wifi);
                self.show(shell, Some(Toast::Connections), "wifi", "wifi_off", &last, "Disconnected", false);
            }
        }
        for (path, name, connected) in &seen.devices {
            let was = old.devices.iter().find(|(p, _, _)| p == path).map(|(_, _, c)| *c);
            if was.is_some_and(|was| was != *connected) {
                let (icon, detail) = if *connected { ("bluetooth_connected", "Connected") } else { ("bluetooth_disabled", "Disconnected") };
                self.show(shell, Some(Toast::Connections), path, icon, name, detail, false);
            }
        }
        self.list != before
    }
}

/// One block on the screen, by the key of its message.
struct Shown {
    brief: Brief,
    come: Spring,
    leaving: bool,
}

/// The messages on one screen.
pub struct BriefsView {
    shown: Vec<Shown>,
}

impl BriefsView {
    pub fn new() -> Self {
        Self { shown: Vec::new() }
    }

    pub fn update(&mut self, shell: &Shell, screen: &str, dt: f32) -> bool {
        let mut changed = shell.briefs.borrow_mut().look(shell);
        let focused = shell.focused_screen() == screen;
        let list = if focused { shell.briefs.borrow().list.clone() } else { Vec::new() };
        for shown in &mut self.shown {
            match list.iter().find(|b| b.key == shown.brief.key) {
                Some(brief) => {
                    shown.brief = brief.clone();
                    shown.leaving = false;
                }
                None => shown.leaving = true,
            }
        }
        for brief in &list {
            if !self.shown.iter().any(|s| s.brief.key == brief.key) {
                self.shown.push(Shown { brief: brief.clone(), come: Spring::new(0.0, 380.0, 26.0).precision(0.003), leaving: false });
            }
        }
        for shown in &mut self.shown {
            shown.come.set(if shown.leaving { 0.0 } else { 1.0 });
            changed |= shown.come.step(dt);
        }
        self.shown.retain(|s| !(s.leaving && s.come.value < 0.01 && !s.come.moving()));
        changed || !self.shown.is_empty() && self.shown.iter().any(|s| s.come.moving())
    }

    pub fn draw(&self, shell: &Shell, paint: &mut Paint, area: [f32; 2], bottom: f32) {
        let theme = &shell.theme;
        let edge = shell.config.frame.thickness as f32;
        let room = (500.0_f32).min(area[0] - 2.0 * edge) - 90.0;
        let mut y = area[1] - bottom - 24.0;
        // New ones at the bottom; the others stay where they are.
        for shown in self.shown.iter().rev() {
            let brief = &shown.brief;
            let p = shown.come.value.clamp(0.0, 1.2);
            let font = Font::mono(LETTERS);
            let small = Font::mono(14.0);
            let title_w = paint.measure(&brief.title, font)[0].min(room - 62.0);
            let detail = (!brief.detail.is_empty()).then(|| paint.layout(&brief.detail, small, Some(room - 62.0)));
            let text_w = title_w.max(detail.as_ref().map_or(0.0, |d| d.width));
            let text_h = 20.0 + detail.as_ref().map_or(0.0, |d| d.height);
            let w = ((38.0 + 12.0 + text_w) / 2.0).ceil() * 2.0 + 28.0;
            let h = text_h.max(38.0) + 24.0;
            let x = area[0] - edge - 24.0 - w + (1.0 - p) * (w + 40.0);
            let top = y - h;
            let fade = p.min(1.0);
            Plate { opacity: fade, ..Plate::default() }.draw(paint, theme, shell.look.drift, [x, top, w, h]);
            let tone = if brief.urgent { theme.error } else { theme.pick_color() };
            let square = [x + 14.0, top + (h - 38.0) / 2.0, 38.0, 38.0];
            paint.rect(square, alpha(tone, tone[3] * fade), RADIUS);
            if brief.badge.is_empty() {
                paint.centered(&brief.icon, Font::icons(22.0), square, alpha(theme.text, fade));
            } else {
                paint.centered(&brief.badge, font, square, alpha(theme.text, fade));
            }
            let tx = x + 14.0 + 38.0 + 12.0;
            let ty = top + (h - text_h) / 2.0;
            paint.with_clip([tx, top, room - 62.0, h], |paint| {
                paint.label(&brief.title, font, tx, ty, alpha(theme.text, fade));
                if let Some(detail) = &detail {
                    paint.draw_layout(detail, tx, ty + 20.0, alpha(if brief.urgent { theme.error } else { theme.text_dim }, fade));
                }
            });
            y = top - 10.0 * fade - (h - h * fade);
        }
    }
}
