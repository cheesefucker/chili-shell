//! Switches of the system as tiles, with the wireless ones wide on top.

use chili_gfx::Pass;
use chili_ipc::{Area, Mode, ModeRequest, Request, RotationRequest, Visibility};

use super::{Part, words};
use crate::{
    shell::{LookChange, Shell},
    system::status::{Action, act, set_profile},
    ui::{
        button::Button,
        input::{Input, LEFT, Pointer, RIGHT, inside},
        marks::charge,
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS},
    },
};

struct Tile {
    name: &'static str,
    icon: String,
    title: String,
    detail: String,
    active: bool,
    page: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
enum Hit {
    Mode(&'static str),
    Page(&'static str),
    Foot(&'static str),
}

/// The modes this computer has.
pub fn names(shell: &Shell) -> Vec<&'static str> {
    let mut all = Vec::new();
    if shell.system.network.has_wifi {
        all.push("wifi");
    }
    if shell.system.bluetooth.is_some() {
        all.push("bluetooth");
    }
    let tools = shell.tools.borrow();
    all.push("silent");
    if tools.has_night {
        all.push("night");
    }
    all.extend(["awake", "rotation", "tablet", "keyboard"]);
    if shell.has_llama {
        all.push("models");
    }
    if !shell.system.profiles.is_empty() {
        all.push("power");
    }
    all.push("screenshot");
    if tools.has_recorder {
        all.push("recording");
    }
    all.extend(["phosphor", "effects"]);
    all
}

/// How tall it is for these modes.
pub fn height(shell: &Shell) -> f32 {
    let small = names(shell).iter().filter(|n| !matches!(**n, "wifi" | "bluetooth")).count();
    138.0 + small.div_ceil(5) as f32 * 68.0
}

fn tile(shell: &Shell, name: &'static str) -> Tile {
    let system = &shell.system;
    let state = &shell.state;
    let t = |icon: &str, title: &str, active: bool| Tile {
        name,
        icon: icon.to_owned(),
        title: title.to_owned(),
        detail: String::new(),
        active,
        page: None,
    };
    match name {
        "wifi" => {
            let on = system.network.wifi_enabled;
            Tile {
                detail: if !on {
                    "Off".into()
                } else {
                    system.network.wifi.as_ref().map_or("Not connected".into(), |w| w.ssid.clone())
                },
                page: Some("wifi"),
                ..t(if on { "wifi" } else { "wifi_off" }, "Wi-Fi", on)
            }
        }
        "bluetooth" => {
            let on = system.bluetooth.as_ref().is_some_and(|b| b.enabled);
            let names: Vec<String> = system
                .bluetooth
                .iter()
                .flat_map(|b| b.devices.iter().filter(|d| d.connected).map(|d| d.name.clone()))
                .collect();
            Tile {
                detail: if !on {
                    "Off".into()
                } else if names.is_empty() {
                    "Not connected".into()
                } else {
                    names.join(", ")
                },
                page: Some("bluetooth"),
                ..t(
                    if !on {
                        "bluetooth_disabled"
                    } else if names.is_empty() {
                        "bluetooth"
                    } else {
                        "bluetooth_connected"
                    },
                    "Bluetooth",
                    on,
                )
            }
        }
        "silent" => {
            let silent = shell.notes.borrow().silent;
            t(if silent { "notifications_off" } else { "notifications" }, "Silent", silent)
        }
        "rotation" => t("screen_rotation", "Rotate", !state.rotation_locked),
        "tablet" => t(
            "tablet",
            if state.forced.is_some() { "Tablet!" } else { "Tablet" },
            state.mode == Mode::Tablet,
        ),
        "keyboard" => t("keyboard", "Keys", state.keyboard_visible),
        "night" => t("bedtime", "Night", shell.tools.borrow_mut().night()),
        "awake" => t("coffee", "Awake", shell.awake.get()),
        "models" => Tile {
            page: Some("models"),
            ..t("neurology", "Models", shell.panels.borrow().part_open("models"))
        },
        "recording" => {
            let on = shell.tools.borrow_mut().recording().is_some();
            t(if on { "stop_circle" } else { "screen_record" }, "Record", on)
        }
        "phosphor" => Tile {
            page: shell.panels.borrow().wallpapers.then_some("wallpapers"),
            ..t("palette", shell.theme.tube().name, false)
        },
        "effects" => Tile {
            page: Some("effects"),
            ..t("crt", "Effects", shell.theme.saved.effects)
        },
        "power" => match system.profile.as_str() {
            "power-saver" => t("energy_savings_leaf", "Saver", true),
            "performance" => t("bolt", "Turbo", true),
            _ => t("speed", "Normal", false),
        },
        _ => t("screenshot_region", "Shot", false),
    }
}

fn run(shell: &Shell, name: &str) {
    let system = &shell.system;
    let state = &shell.state;
    match name {
        "wifi" => act(&shell.runtime, Action::WifiEnabled(!system.network.wifi_enabled)),
        "bluetooth" => {
            if let Some(b) = &system.bluetooth {
                act(&shell.runtime, Action::Powered(b.adapter.clone(), !b.enabled));
            }
        }
        "silent" => {
            let mut notes = shell.notes.borrow_mut();
            notes.silent = !notes.silent;
        }
        "rotation" => shell.ask(Request::Rotate {
            rotate: if state.rotation_locked { RotationRequest::Auto } else { RotationRequest::Lock },
        }),
        "tablet" => shell.ask(Request::Mode {
            mode: if state.forced.is_some() { ModeRequest::Auto } else { ModeRequest::Toggle },
        }),
        "keyboard" => shell.ask(Request::Keyboard { keyboard: Visibility::Toggle }),
        "power" => {
            let mut order = vec!["balanced", "power-saver"];
            if system.profiles.iter().any(|p| p == "performance") {
                order.push("performance");
            }
            let at = order.iter().position(|p| *p == system.profile).unwrap_or(0);
            set_profile(&shell.runtime, order[(at + 1) % order.len()].to_owned());
        }
        "night" => {
            let mut tools = shell.tools.borrow_mut();
            let on = tools.night();
            tools.set_night(!on);
        }
        "awake" => shell.awake.set(!shell.awake.get()),
        "phosphor" => shell.change_look(LookChange::Next),
        "effects" => shell.change_look(LookChange::Toggle("effects")),
        "models" => {
            let screen = shell.panels.borrow().parts_screen.clone();
            shell.panels.borrow_mut().part("models", &screen);
        }
        "recording" => {
            let mut tools = shell.tools.borrow_mut();
            if tools.recording().is_none() {
                shell.panels.borrow_mut().close();
            }
            tools.toggle_recording(&shell.focused_screen());
        }
        "screenshot" => {
            shell.panels.borrow_mut().close();
            shell.ask(Request::Screenshot { area: Area::Region });
        }
        _ => {}
    }
}

pub struct Modes {
    pointer: Pointer,
    hits: Vec<(Hit, [f32; 4])>,
    pressed: Option<Hit>,
}

impl Modes {
    pub fn new() -> Self {
        Self {
            pointer: Pointer::default(),
            hits: Vec::new(),
            pressed: None,
        }
    }

    fn hit(&self) -> Option<Hit> {
        let p = self.pointer.at?;
        self.hits.iter().find(|(_, r)| inside(*r, p)).map(|(h, _)| h.clone())
    }

    fn open(shell: &Shell, page: &str) {
        let mut panels = shell.panels.borrow_mut();
        // In the shade of a tablet the page opens inside it.
        if panels.open == "shade" {
            panels.shade_page = if panels.shade_page.as_deref() == Some(page) { None } else { Some(page.to_owned()) };
            panels.changed = true;
            return;
        }
        let screen = panels.parts_screen.clone();
        panels.part(page, &screen);
    }
}

impl Part for Modes {
    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        let hit = self.hit();
        match input {
            Input::Press(LEFT) => self.pressed = hit,
            Input::Release(LEFT) => {
                if self.pressed.take().is_some_and(|p| Some(&p) == hit.as_ref()) {
                    match hit {
                        Some(Hit::Mode(name)) => run(shell, name),
                        Some(Hit::Page(page)) => Self::open(shell, page),
                        Some(Hit::Foot(what)) => match what {
                            "settings" | "power" => {
                                let mut panels = shell.panels.borrow_mut();
                                let screen = panels.parts_screen.clone();
                                panels.show(what, &screen, shell.tablet());
                            }
                            "lock" => shell.ask(Request::Lock),
                            _ => {}
                        },
                        None => {}
                    }
                }
            }
            Input::Release(RIGHT) => {
                if let Some(Hit::Mode(name)) = hit
                    && let Some(page) = tile(shell, name).page
                {
                    Self::open(shell, page);
                }
            }
            _ => {}
        }
        true
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        let hovered = self.hit();
        let mut hits = Vec::new();
        let all = names(shell);
        let wide: Vec<&str> = all.iter().copied().filter(|n| matches!(*n, "wifi" | "bluetooth")).collect();
        let small: Vec<&str> = all.iter().copied().filter(|n| !wide.contains(n)).collect();
        let panels = shell.panels.borrow();
        if !wide.is_empty() {
            let width = (w - 24.0 - (wide.len() - 1) as f32 * 6.0) / wide.len() as f32;
            for (i, name) in wide.iter().enumerate() {
                let mode = tile(shell, name);
                let rect = [12.0 + i as f32 * (width + 6.0), 12.0, width, 60.0];
                let page = mode.page.unwrap_or("");
                let button = [rect[0] + rect[2] - 36.0, rect[1] + 15.0, 30.0, 30.0];
                let over = hovered == Some(Hit::Mode(mode.name));
                let over_page = hovered == Some(Hit::Page(page));
                paint.outline(
                    rect,
                    if over || over_page { theme.hover() } else { [0.0; 4] },
                    if over || over_page { theme.text } else { theme.edge() },
                    1.0,
                    RADIUS,
                );
                if mode.active {
                    charge(paint, theme, shell.look.drift, rect, RADIUS);
                }
                let ink = if mode.active { theme.text } else { theme.dull() };
                paint.centered(&mode.icon, Font::icons(20.0), [rect[0] + 4.0, rect[1], 32.0, rect[3]], ink);
                words(paint, &mode.title, LETTERS, rect[0] + 46.0, rect[1] + 9.0, ink);
                paint.with_clip([rect[0] + 46.0, rect[1] + 28.0, (rect[2] - 86.0).max(0.0), 24.0], |paint| {
                    paint.label(&mode.detail, Font::mono(14.0), rect[0] + 46.0, rect[1] + 31.0, ink);
                });
                if over_page || panels.part_open(page) {
                    paint.rect(button, if panels.part_open(page) { theme.text } else { theme.hover() }, RADIUS);
                }
                paint.centered(
                    "chevron_left",
                    Font::icons(20.0),
                    button,
                    if panels.part_open(page) { theme.surface } else { theme.text },
                );
                hits.push((Hit::Page(page), button));
                hits.push((Hit::Mode(mode.name), rect));
            }
        }
        let grid_w = w - 24.0;
        let tile_w = ((grid_w - 24.0) / 5.0).floor();
        for (i, name) in small.iter().enumerate() {
            let mode = tile(shell, name);
            let rect = [
                12.0 + (i % 5) as f32 * (tile_w + 6.0),
                78.0 + (i / 5) as f32 * (62.0 + 6.0),
                tile_w,
                62.0,
            ];
            crate::ui::tile::Tile {
                icon: &mode.icon,
                title: &mode.title,
                active: mode.active,
                hovered: hovered == Some(Hit::Mode(mode.name)),
                paged: mode.page.is_some(),
                tone: None,
            }
            .draw(paint, theme, shell.look.drift, rect);
            hits.push((Hit::Mode(mode.name), rect));
        }
        let foot = [("settings", "settings"), ("lock", "lock"), ("power", "power_settings_new")];
        let part = (grid_w - 12.0) / 3.0;
        for (i, (what, icon)) in foot.iter().enumerate() {
            let rect = [12.0 + i as f32 * (part + 6.0), h - 12.0 - 34.0, part, 34.0];
            let mut button = Button::icon(icon);
            button.hovered = hovered == Some(Hit::Foot(what));
            button.pressed = button.hovered && self.pressed == Some(Hit::Foot(what));
            button.draw(paint, theme, rect);
            hits.push((Hit::Foot(what), rect));
        }
        self.hits = hits;
    }
}
