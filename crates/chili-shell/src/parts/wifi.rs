use std::time::{Duration, Instant};

use chili_gfx::Pass;
use chili_ipc::{Request, Visibility};

use super::{
    Part,
    list::{Done, ListPart, Row},
};
use crate::{
    shell::Shell,
    system::status::{Action, act},
    ui::{
        field::{Edit, Field},
        input::{Input, Key},
        paint::Paint,
        text::Font,
    },
};

/// The networks around, to join one.
pub struct Wifi {
    list: ListPart,
    /// Scans while it is open.
    scanned: Option<Instant>,
    /// The network that asks for a password.
    asking: Option<String>,
    password: Field,
}

impl Wifi {
    pub fn new(shell: &Shell) -> Self {
        Self {
            list: ListPart::new("Wi-Fi", "No networks nearby", shell.system.network.wifi_enabled),
            scanned: None,
            asking: None,
            password: Field::secret(),
        }
    }

    fn rows(&self, shell: &Shell) -> Vec<Row> {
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
                extra: if self.asking.as_ref() == Some(&w.path) { 56.0 } else { 0.0 },
            })
            .collect()
    }

    /// Joins the network that asked, with what was typed.
    fn join(&mut self, shell: &Shell) {
        let Some(point) = self.asking.take() else {
            return;
        };
        if shell.tablet() {
            shell.ask(Request::Keyboard { keyboard: Visibility::Hide });
        }
        let password = std::mem::take(&mut self.password.text);
        self.password.clear();
        act(
            &shell.runtime,
            Action::Connect {
                device: shell.system.network.device.clone(),
                point,
                password: Some(password),
                known: false,
            },
        );
    }
}

impl Part for Wifi {
    fn bare(&mut self) {
        self.list.head = 0.0;
    }

    fn typing(&self) -> bool {
        self.asking.is_some()
    }

    fn scrolls(&self) -> bool {
        self.list.scrolls()
    }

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
            Some(Done::Extra(_)) => self.join(shell),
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
                        self.password.clear();
                        self.asking = if self.asking.as_ref() == Some(&path) {
                            None
                        } else {
                            Some(path)
                        };
                        // A tablet has nothing else to type with.
                        if shell.tablet() {
                            let keyboard = if self.asking.is_some() { Visibility::Show } else { Visibility::Hide };
                            shell.ask(Request::Keyboard { keyboard });
                        }
                    }
                }
            }
            None => {}
        }
        changed
    }

    fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        if self.asking.is_none() {
            return false;
        }
        match self.password.key(key) {
            Edit::Accepted => {
                self.join(shell);
                true
            }
            Edit::Nothing => false,
            _ => true,
        }
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _: &mut Vec<Pass>, size: [f32; 2]) {
        let rows = self.rows(shell);
        let theme = &shell.theme;
        let password = &mut self.password;
        self.list.draw(
            shell,
            paint,
            size,
            shell.system.network.wifi_enabled,
            &rows,
            |paint, _, rect| {
                let inner = [rect[0] + 12.0, rect[1], rect[2] - 24.0, rect[3] - 12.0];
                let button = [inner[0] + inner[2] - 40.0, inner[1], 40.0, inner[3]];
                password.draw(
                    paint,
                    theme,
                    [inner[0], inner[1], inner[2] - 48.0, inner[3]],
                    1.0,
                    "Password",
                    true,
                );
                paint.rect(button, theme.text, crate::ui::theme::RADIUS);
                let arrow = paint.layout("arrow_forward", Font::icons(20.0), None);
                paint.draw_layout(
                    &arrow,
                    button[0] + (button[2] - arrow.width) / 2.0,
                    button[1] + (button[3] - arrow.height) / 2.0,
                    theme.surface,
                );
            },
        );
    }
}
