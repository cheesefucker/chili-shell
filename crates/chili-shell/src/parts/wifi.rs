use std::time::{Duration, Instant};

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

/// The networks around, to join one.
pub struct Wifi {
    list: ListPart,
    /// Scans while it is open.
    scanned: Option<Instant>,
}

impl Wifi {
    pub fn new(shell: &Shell) -> Self {
        Self {
            list: ListPart::new("Wi-Fi", "No networks nearby", shell.system.network.wifi_enabled),
            scanned: None,
        }
    }

    fn rows(shell: &Shell) -> Vec<Row> {
        let network = &shell.system.network;
        if !network.wifi_enabled {
            return Vec::new();
        }
        network
            .around
            .iter()
            .map(|w| Row {
                id: w.path.clone(),
                icon: if w.strength > 66 {
                    "wifi"
                } else if w.strength > 33 {
                    "wifi_2_bar"
                } else {
                    "wifi_1_bar"
                }
                .into(),
                title: w.ssid.clone(),
                detail: if w.connecting {
                    "Connecting".into()
                } else if w.active {
                    "Connected".into()
                } else {
                    String::new()
                },
                active: w.active,
                busy: w.connecting,
            })
            .collect()
    }
}

impl Part for Wifi {
    fn update(&mut self, shell: &Shell, dt: f32) -> bool {
        let network = &shell.system.network;
        if network.wifi_enabled
            && !network.device.is_empty()
            && self.scanned.is_none_or(|at| at.elapsed() > Duration::from_secs(10))
        {
            self.scanned = Some(Instant::now());
            act(&shell.runtime, Action::Scan(network.device.clone()));
        }
        self.list.update(network.wifi_enabled, dt)
    }

    fn deadline(&self) -> Option<Instant> {
        let scan = self.scanned.map(|at| at + Duration::from_secs(10));
        [self.list.deadline(), scan].into_iter().flatten().min()
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        let (changed, done) = self.list.input(input);
        let network = &shell.system.network;
        match done {
            Some(Done::Toggled) => {
                act(&shell.runtime, Action::WifiEnabled(!network.wifi_enabled));
            }
            Some(Done::Clicked(path)) => {
                if let Some(wifi) = network.around.iter().find(|w| w.path == path) {
                    if wifi.active {
                        act(&shell.runtime, Action::Disconnect(network.device.clone()));
                    } else if wifi.known || !wifi.secure {
                        act(
                            &shell.runtime,
                            Action::Connect {
                                device: network.device.clone(),
                                point: path,
                                password: None,
                                known: wifi.known,
                            },
                        );
                    } else {
                        log::info!("a password is needed for {}", wifi.ssid);
                    }
                }
            }
            None => {}
        }
        changed
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _: &mut Vec<Pass>, size: [f32; 2]) {
        let rows = Self::rows(shell);
        self.list
            .draw(shell, paint, size, shell.system.network.wifi_enabled, &rows);
    }
}
