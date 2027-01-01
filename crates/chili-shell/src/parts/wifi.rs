use std::time::{Duration, Instant};

use chili_gfx::Pass;
use chili_ipc::{Request, Visibility};

use super::{
    Part,
    list::{Done, ListPart, Row},
};
use crate::{
    shell::Shell,
    system::{
        status::{Action, Guard, Network, act},
        wifi::{Attempt, Joining, Refused, join, plausible},
    },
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
    /// The network that is being joined, or was the last one.
    attempt: Option<Attempt>,
    /// Its refusal has opened the field already.
    judged: bool,
}

const SCAN: Duration = Duration::from_secs(10);

/// It can look around now. While it joins a network a scan would only disturb.
fn scans(network: &Network) -> bool {
    network.wifi_enabled && !network.device.is_empty() && !network.around.iter().any(|w| w.connecting)
}

impl Wifi {
    pub fn new(shell: &Shell) -> Self {
        Self {
            list: ListPart::new("Wi-Fi", "No networks nearby", shell.system.network.wifi_enabled),
            scanned: None,
            asking: None,
            password: Field::secret(),
            attempt: None,
            judged: false,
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
            .map(|w| (w, self.attempt.as_ref().filter(|a| a.ssid == w.ssid).map(Attempt::state)))
            .map(|(w, attempt)| Row {
                id: w.ssid.clone(),
                icon: if w.strength > 66 {
                    "wifi"
                } else if w.strength > 33 {
                    "wifi_2_bar"
                } else {
                    "wifi_1_bar"
                }
                .into(),
                title: w.ssid.clone(),
                detail: if w.connecting || attempt == Some(Joining::Going) {
                    "Connecting"
                } else if w.active {
                    "Connected"
                } else if self.asking.as_ref() == Some(&w.ssid) && self.password.failed && !self.password.text.is_empty() {
                    "At least 8 characters"
                } else {
                    match attempt {
                        Some(Joining::Refused(Refused::Password)) => "Check the password",
                        Some(Joining::Refused(Refused::Gone)) => "Out of reach",
                        Some(Joining::Refused(Refused::Address)) => "It gave no address",
                        Some(Joining::Refused(Refused::Other)) => "Did not connect",
                        _ if w.guard == Guard::Foreign && !w.known => "Needs more than a password",
                        _ => "",
                    }
                }
                .into(),
                active: w.active,
                busy: w.connecting || attempt == Some(Joining::Going),
                extra: if self.asking.as_ref() == Some(&w.ssid) { 56.0 } else { 0.0 },
            })
            .collect()
    }

    /// Joins the network that asked, with what was typed.
    fn join(&mut self, shell: &Shell) {
        let Some(ssid) = self.asking.clone() else {
            return;
        };
        let guard = shell.system.network.around.iter().find(|w| w.ssid == ssid).map_or(Guard::Psk, |w| w.guard);
        if !plausible(guard, &self.password.text) {
            self.password.failed = true;
            return;
        }
        let password = std::mem::take(&mut self.password.text);
        self.ask(shell, None);
        self.attempt = Some(join(&shell.runtime, ssid, Some(password)));
    }

    /// Opens the field for the password of a network, or closes it.
    fn ask(&mut self, shell: &Shell, ssid: Option<String>) {
        self.password.clear();
        self.password.failed = false;
        self.asking = ssid;
        // A tablet has nothing else to type with.
        if shell.tablet() {
            let keyboard = if self.asking.is_some() { Visibility::Show } else { Visibility::Hide };
            shell.ask(Request::Keyboard { keyboard });
        }
    }

    /// A network that did not like its password asks for another one.
    fn judge(&mut self, shell: &Shell) {
        let Some(attempt) = &self.attempt else {
            return;
        };
        match attempt.state() {
            Joining::Refused(Refused::Password) if !self.judged => {
                self.judged = true;
                let ssid = attempt.ssid.clone();
                // Somebody may be writing the password of another one already.
                if self.asking.is_none() {
                    self.ask(shell, Some(ssid));
                    self.password.failed = true;
                }
            }
            Joining::Going => self.judged = false,
            _ => {}
        }
    }

    fn clicked(&mut self, shell: &Shell, ssid: String) {
        let network = &shell.system.network;
        let Some(wifi) = network.around.iter().find(|w| w.ssid == ssid) else {
            return;
        };
        let going = self.attempt.as_ref().is_some_and(|a| a.ssid == ssid && a.state() == Joining::Going);
        // Another click would only begin it again.
        if wifi.connecting || going {
            return;
        }
        if wifi.active {
            self.attempt = None;
            act(&shell.runtime, Action::Disconnect(network.device.clone()));
        } else if self.asking.as_ref() == Some(&ssid) {
            self.ask(shell, None);
        } else if wifi.known || wifi.guard == Guard::Open {
            if self.asking.is_some() {
                self.ask(shell, None);
            }
            self.attempt = Some(join(&shell.runtime, ssid, None));
        } else if wifi.guard != Guard::Foreign {
            self.ask(shell, Some(ssid));
        }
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
        self.judge(shell);
        let going = self.attempt.as_ref().is_some_and(|a| a.state() == Joining::Going);
        if self.scanned.is_none_or(|at| at.elapsed() >= SCAN) {
            // The time goes on even if there is nothing to scan with: one that stays in the past
            // would draw the panel without a pause.
            self.scanned = Some(Instant::now());
            if scans(network) && !going {
                act(&shell.runtime, Action::Scan(network.device.clone()));
            }
        }
        self.list.update(network.wifi_enabled, dt)
    }

    fn deadline(&self) -> Option<Instant> {
        let scan = self.scanned.map(|at| at + SCAN);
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
            Some(Done::Clicked(ssid)) => self.clicked(shell, ssid),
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
