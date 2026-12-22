use std::time::Instant;

use chili_gfx::Pass;

use super::{
    Part,
    list::{Done, ListPart, Row},
};
use crate::{
    shell::Shell,
    system::status::{Action, act},
    ui::{input::Input, paint::Paint},
};

/// The devices that are paired or near.
pub struct Bluetooth {
    list: ListPart,
    /// The adapter it searches with while it is open.
    searching: Option<String>,
}

impl Bluetooth {
    pub fn new(shell: &Shell) -> Self {
        let on = shell.system.bluetooth.as_ref().is_some_and(|b| b.enabled);
        Self {
            list: ListPart::new("Bluetooth", "No devices", on),
            searching: None,
        }
    }

    fn rows(shell: &Shell) -> Vec<Row> {
        let Some(bluetooth) = shell.system.bluetooth.as_ref().filter(|b| b.enabled) else {
            return Vec::new();
        };
        bluetooth
            .devices
            .iter()
            .map(|d| Row {
                id: d.path.clone(),
                icon: match d.icon.as_str() {
                    "audio-headset" | "audio-headphones" => "headphones",
                    "input-mouse" => "mouse",
                    "input-keyboard" => "keyboard",
                    "phone" => "smartphone",
                    "input-gaming" => "sports_esports",
                    "audio-card" => "speaker",
                    _ => "bluetooth",
                }
                .into(),
                title: d.name.clone(),
                detail: match (d.connected, d.battery) {
                    (true, Some(b)) => format!("Connected · {b}%"),
                    (true, None) => "Connected".into(),
                    (false, _) if d.paired => "Paired".into(),
                    _ => String::new(),
                },
                active: d.connected,
                busy: false,
                extra: 0.0,
            })
            .collect()
    }
}

impl Part for Bluetooth {
    fn bare(&mut self) {
        self.list.head = 0.0;
    }

    fn scrolls(&self) -> bool {
        self.list.scrolls()
    }

    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        let bluetooth = shell.system.bluetooth.as_ref();
        let on = bluetooth.is_some_and(|b| b.enabled);
        if let Some(b) = bluetooth
            && on
            && self.searching.is_none()
            && !b.discovering
        {
            self.searching = Some(b.adapter.clone());
            act(&shell.runtime, Action::Discover(b.adapter.clone(), true));
        }
        self.list.update(on, dt)
    }

    fn deadline(&self) -> Option<Instant> {
        self.list.deadline()
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        let (changed, done) = self.list.input(input);
        let Some(bluetooth) = shell.system.bluetooth.as_ref() else {
            return changed;
        };
        match done {
            Some(Done::Toggled) => {
                act(
                    &shell.runtime,
                    Action::Powered(bluetooth.adapter.clone(), !bluetooth.enabled),
                );
            }
            Some(Done::Extra(_)) => {}
            Some(Done::Clicked(path)) => {
                if let Some(device) = bluetooth.devices.iter().find(|d| d.path == path) {
                    act(&shell.runtime, Action::Device(path, !device.connected));
                }
            }
            None => {}
        }
        changed
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _: &mut Vec<Pass>, size: [f32; 2]) {
        let rows = Self::rows(shell);
        let on = shell.system.bluetooth.as_ref().is_some_and(|b| b.enabled);
        self.list.draw(shell, paint, size, on, &rows, |_, _, _| {});
    }

    fn close(&mut self, shell: &Shell) {
        if let Some(adapter) = self.searching.take() {
            act(&shell.runtime, Action::Discover(adapter, false));
        }
    }
}
