//! What happens when nobody touches the computer: it locks, the screens go out, it sleeps. A short
//! rest of 20 seconds, past the inhibitors, stops what only moves to look nice.

use chili_ipc::Request;
use smithay_client_toolkit::reexports::{
    client::{Connection, Proxy, QueueHandle, protocol::wl_seat::WlSeat},
    protocols::ext::idle_notify::v1::client::{
        ext_idle_notification_v1::{self, ExtIdleNotificationV1},
        ext_idle_notifier_v1::ExtIdleNotifierV1,
    },
};

use crate::{app::App, system::hyprland};

/// Seconds without the hand before the moving things rest.
const REST: u32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Lock,
    Screens,
    Sleep,
    Rest,
}

/// The timeouts asked for, in seconds; 0 is never.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Times {
    lock: u32,
    screens: u32,
    sleep: u32,
}

#[derive(Default)]
pub struct Idle {
    notifier: Option<ExtIdleNotifierV1>,
    times: Option<Times>,
    watching: Vec<ExtIdleNotificationV1>,
    rest: Option<ExtIdleNotificationV1>,
    /// Nobody touched anything for a while.
    pub resting: bool,
    /// The screens were put out.
    dark: bool,
}

impl Idle {
    pub fn new(notifier: Option<ExtIdleNotifierV1>) -> Self {
        Self { notifier, ..Self::default() }
    }

    /// The screens are on again, whoever put them out.
    pub fn lit(&mut self) {
        self.dark = false;
    }

    /// Follows the timeouts of the config and the battery.
    pub fn sync(app: &mut App, qh: &QueueHandle<App>) {
        let config = &app.shell.config.idle;
        let off = std::env::var_os("CHILI_NO_IDLE").is_some();
        let times = Times {
            lock: if off { 0 } else { config.lock },
            screens: if off { 0 } else { config.screen_off },
            sleep: if off {
                0
            } else if app.shell.system.on_battery {
                config.sleep_on_battery
            } else {
                config.sleep
            },
        };
        let Some(seat) = app.seats.seats().next() else { return };
        let idle = &mut app.idle_watch;
        let Some(notifier) = idle.notifier.clone() else { return };
        if idle.rest.is_none() {
            let rest = if notifier.version() >= 2 {
                notifier.get_input_idle_notification(REST * 1000, &seat, qh, Kind::Rest)
            } else {
                notifier.get_idle_notification(REST * 1000, &seat, qh, Kind::Rest)
            };
            idle.rest = Some(rest);
        }
        if idle.times == Some(times) {
            return;
        }
        idle.times = Some(times);
        for old in idle.watching.drain(..) {
            old.destroy();
        }
        let add = |idle: &mut Idle, seconds: u32, kind: Kind, seat: &WlSeat| {
            if seconds > 0 {
                idle.watching.push(notifier.get_idle_notification(seconds * 1000, seat, qh, kind));
            }
        };
        add(idle, times.lock, Kind::Lock, &seat);
        add(idle, times.screens, Kind::Screens, &seat);
        add(idle, times.sleep, Kind::Sleep, &seat);
    }
}

impl smithay_client_toolkit::dispatch2::Dispatch2<ExtIdleNotificationV1, App> for Kind {
    fn event(
        &self,
        app: &mut App,
        _: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        let idle = matches!(event, ext_idle_notification_v1::Event::Idled);
        log::info!("idle {self:?}: {idle}");
        match self {
            Kind::Rest => {
                app.idle_watch.resting = idle;
                if !idle {
                    app.look_at = std::time::Instant::now();
                    for screen in &mut app.screens {
                        screen.ticked();
                    }
                }
            }
            Kind::Lock if idle => {
                app.locker.quiet = !app.locker.active;
                app.shell.ask(Request::Lock);
            }
            // A server neither sleeps nor lights up when somebody pushes the mouse.
            Kind::Screens | Kind::Sleep if app.serving.on() => {}
            Kind::Screens => {
                if idle != app.idle_watch.dark {
                    app.idle_watch.dark = idle;
                    chili_services::power::screens(idle);
                    hyprland::run(hyprland::Do::Screens(!idle));
                }
            }
            Kind::Sleep if idle => {
                let _ = std::process::Command::new("systemctl").arg("suspend").spawn();
            }
            _ => {}
        }
    }
}
