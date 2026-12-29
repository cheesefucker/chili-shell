use std::{
    io::Write,
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anyhow::{Result, ensure};
use chili_ipc::{link::LinkEvent, Event, Mode, ModeRequest, Panels, RotationRequest, State, Switch, TextField, Visibility};
use tokio::sync::watch;

use crate::{config::Config, leds::Locks};

/// Hears every event in the same process, without encoding.
pub type Listener = Box<dyn Fn(&Event<Config>) + Send>;

/// The time in which a window gets the focus back from a panel.
const FOCUS_RETURN: Duration = Duration::from_millis(600);

/// A field that was touched gets the focus not later than this.
const TOUCHED: Duration = Duration::from_millis(800);
/// Between two fields of one program there is none for a moment.
const BETWEEN: Duration = Duration::from_millis(400);

/// Owns the state and tells subscribers about every change.
pub struct Hub {
    inner: Mutex<Inner>,
}

struct Inner {
    forced: Option<Mode>,
    switch: Option<Mode>,
    /// The pen of another computer draws here, which makes a tablet of this one for the time.
    drawn: bool,
    bar_visible: bool,
    keyboard_visible: bool,
    text_field: Option<TextField>,
    /// Whether the keyboard goes back on the screen after a panel closes.
    keyboard_after_panel: Option<bool>,
    panel_closed: Option<Instant>,
    /// Touches of the programs are seen, so that the keyboard can wait for one.
    touch: bool,
    /// When a program was touched and had no field yet.
    touched: Option<Instant>,
    /// When the keyboard went away with its field.
    lost: Option<Instant>,
    rotation_locked: bool,
    /// Last reading of the accelerometer.
    orientation: Option<u8>,
    transform: u8,
    brightness: Option<u8>,
    locked: bool,
    server: bool,
    pen: bool,
    locks: Locks,
    wallpaper: Option<String>,
    scheme: Option<String>,
    scheme_count: u32,
    panel_launcher: bool,
    panel_dashboard: bool,
    config: Config,
    subscribers: Vec<UnixStream>,
    /// Listeners in the same process: the shell itself.
    listeners: Vec<Listener>,
    watch: watch::Sender<State>,
    /// How the links are, for those who begin to listen later.
    links: Option<Event<Config>>,
}

impl Hub {
    pub fn new(config: Config) -> Self {
        let inner = Inner {
            forced: None,
            switch: None,
            drawn: false,
            bar_visible: !config.bar.autohide,
            keyboard_visible: false,
            text_field: None,
            keyboard_after_panel: None,
            panel_closed: None,
            touch: false,
            touched: None,
            lost: None,
            rotation_locked: !config.rotation.auto,
            orientation: None,
            transform: config.rotation.laptop as u8,
            brightness: None,
            locked: false,
            server: false,
            pen: false,
            locks: Locks::default(),
            wallpaper: None,
            scheme: None,
            scheme_count: 0,
            panel_launcher: false,
            panel_dashboard: false,
            config,
            subscribers: Vec::new(),
            listeners: Vec::new(),
            watch: watch::Sender::new(State::default()),
            links: None,
        };
        inner.watch.send_replace(inner.state());
        Self {
            inner: Mutex::new(inner),
        }
    }

    pub fn state(&self) -> State {
        self.lock().state()
    }

    pub fn config(&self) -> Config {
        self.lock().config.clone()
    }

    /// Follows the state from inside the daemon.
    pub fn watch(&self) -> watch::Receiver<State> {
        self.lock().watch.subscribe()
    }

    pub fn request_mode(&self, request: ModeRequest) -> State {
        self.update(|inner| {
            inner.forced = match request {
                ModeRequest::Auto => None,
                ModeRequest::Laptop => Some(Mode::Laptop),
                ModeRequest::Tablet => Some(Mode::Tablet),
                ModeRequest::Toggle => Some(match inner.state().mode {
                    Mode::Laptop => Mode::Tablet,
                    Mode::Tablet => Mode::Laptop,
                }),
            };
            // Whoever asks for a mode gets it, also while a far pen is here.
            inner.drawn = false;
        })
    }

    pub fn request_bar(&self, request: Visibility) -> State {
        self.update(|inner| inner.bar_visible = apply(request, inner.bar_visible))
    }

    pub fn request_keyboard(&self, request: Visibility) -> State {
        self.update(|inner| {
            inner.keyboard_visible = apply(request, inner.keyboard_visible);
            if let Some(after) = &mut inner.keyboard_after_panel {
                *after = inner.keyboard_visible;
            }
        })
    }

    pub fn request_rotation(&self, request: RotationRequest) -> State {
        self.update(|inner| {
            inner.rotation_locked = request != RotationRequest::Auto;
            inner.transform = match request {
                RotationRequest::Auto => inner.sensed_transform(),
                RotationRequest::Lock => inner.transform,
                RotationRequest::Normal => 0,
                RotationRequest::Left => 1,
                RotationRequest::Inverted => 2,
                RotationRequest::Right => 3,
            };
        })
    }

    /// The shell reports which panels it has open, so that the touchpad gestures know what a
    /// swipe should close first. `None` leaves a panel untouched, as when only asking.
    pub fn set_panels(&self, launcher: Option<bool>, dashboard: Option<bool>) -> State {
        self.update(|inner| {
            if let Some(launcher) = launcher {
                inner.panel_launcher = launcher;
            }
            if let Some(dashboard) = dashboard {
                inner.panel_dashboard = dashboard;
            }
        })
    }

    /// A panel takes the focus and then gives it back to the same window, which is
    /// not a reason for the keyboard to appear.
    pub fn set_panel_shown(&self, shown: bool) -> State {
        self.update(|inner| {
            if shown {
                inner.keyboard_after_panel = Some(inner.keyboard_visible);
            } else if let Some(visible) = inner.keyboard_after_panel.take() {
                inner.keyboard_visible = visible;
                inner.panel_closed = Some(Instant::now());
            }
        })
    }

    /// Somebody goes to another program or to a panel: the keyboard is put away, and the focus that
    /// comes with it does not bring it back.
    pub fn leave_field(&self) {
        self.update(|inner| {
            inner.keyboard_visible = false;
            inner.keyboard_after_panel = None;
            inner.panel_closed = Some(Instant::now());
            inner.touched = None;
            inner.lost = None;
        });
    }

    /// Whether touches of the programs are told with `touch_program`.
    pub fn set_touch(&self, seen: bool) {
        self.update(|inner| inner.touch = seen);
    }

    /// Somebody has touched a program. The keyboard comes if that is a field, or becomes one.
    pub fn touch_program(&self) {
        self.update(|inner| {
            if inner.text_field.is_none() {
                inner.touched = Some(Instant::now());
            } else if inner.follows() {
                inner.keyboard_visible = true;
            }
        });
    }

    /// The keyboard goes away with the field. It comes only with a touch of one: a window that gets
    /// the focus is no reason. Where touches are not seen, it comes with the focus.
    pub fn set_text_field(&self, field: Option<TextField>) {
        self.update(|inner| {
            let returned = inner
                .panel_closed
                .is_some_and(|closed| closed.elapsed() < FOCUS_RETURN);
            if inner.follows() && field.is_some() != inner.text_field.is_some() {
                let within = |at: Option<Instant>, time: Duration| at.is_some_and(|at| at.elapsed() < time);
                if field.is_none() {
                    if !returned {
                        inner.lost = inner.keyboard_visible.then(Instant::now);
                        inner.keyboard_visible = false;
                    }
                } else if within(inner.touched.take(), TOUCHED) || !returned && (!inner.touch || within(inner.lost.take(), BETWEEN)) {
                    inner.keyboard_visible = true;
                }
            }
            inner.text_field = field;
        });
    }

    pub fn set_orientation(&self, transform: u8) {
        self.update(|inner| {
            inner.orientation = Some(transform);
            if !inner.rotation_locked {
                inner.transform = inner.sensed_transform();
            }
        });
    }

    pub fn set_switch(&self, position: Mode) {
        self.update(|inner| inner.switch = Some(position));
    }

    pub fn set_drawn(&self, drawn: bool) {
        self.update(|inner| inner.drawn = drawn);
    }

    pub fn set_brightness(&self, percent: Option<u8>) {
        self.update(|inner| inner.brightness = percent);
    }

    pub fn set_locked(&self, locked: bool) -> State {
        self.update(|inner| inner.locked = locked)
    }

    pub fn request_server(&self, request: Switch) -> State {
        self.update(|inner| {
            inner.server = match request {
                Switch::On => true,
                Switch::Off => false,
                Switch::Toggle => !inner.server,
            };
        })
    }

    pub fn set_pen(&self, used: bool) -> State {
        self.update(|inner| inner.pen = used)
    }

    pub fn set_locks(&self, locks: Locks) {
        self.update(|inner| inner.locks = locks);
    }

    /// There is a new palette, in the same file or in another one.
    pub fn set_scheme(&self, file: Option<PathBuf>) -> State {
        let file = file.map(|path| path.to_string_lossy().into_owned());
        self.update(|inner| {
            inner.scheme = file;
            inner.scheme_count = inner.scheme_count.wrapping_add(1);
        })
    }

    pub fn set_wallpaper(&self, image: Option<PathBuf>) -> State {
        let image = image.map(|path| path.to_string_lossy().into_owned());
        self.update(|inner| inner.wallpaper = image)
    }

    /// Passes an event on to the shell.
    pub fn send(&self, event: &Event<Config>) -> Result<()> {
        let mut inner = self.lock();
        if matches!(event, Event::Link(LinkEvent::Links { .. })) {
            inner.links = Some(event.clone());
        }
        inner.broadcast(event);
        ensure!(
            !inner.subscribers.is_empty() || !inner.listeners.is_empty(),
            "the shell is not running"
        );
        Ok(())
    }

    /// Answers a subscriber without getting in the way of a broadcast.
    pub fn reply(&self, stream: &mut UnixStream, event: &Event<Config>) -> Result<()> {
        let _guard = self.lock();
        stream.write_all(&line(event)?)?;
        Ok(())
    }

    pub fn set_config(&self, config: Config) -> State {
        self.update(|inner| {
            if inner.config.bar.autohide != config.bar.autohide {
                inner.bar_visible = !config.bar.autohide;
            }
            if inner.config.rotation.auto != config.rotation.auto {
                inner.rotation_locked = !config.rotation.auto;
            }
            let turned = inner.config.rotation.laptop != config.rotation.laptop;
            inner.config = config;
            // It is chosen for this mode, also when the screen does not rotate by itself.
            if turned && (inner.state().mode == Mode::Laptop || !inner.rotation_locked) {
                inner.transform = inner.sensed_transform();
            }
        })
    }

    pub fn subscribe(&self, mut stream: UnixStream) -> Result<()> {
        let mut inner = self.lock();
        stream.write_all(&line(&inner.config_event())?)?;
        stream.write_all(&line(&Event::State(inner.state()))?)?;
        if let Some(links) = &inner.links {
            stream.write_all(&line(links)?)?;
        }
        inner.subscribers.push(stream);
        Ok(())
    }

    /// Like `subscribe`, for a listener in the same process.
    pub fn listen(&self, listener: Listener) {
        let mut inner = self.lock();
        listener(&inner.config_event());
        listener(&Event::State(inner.state()));
        if let Some(links) = &inner.links {
            listener(links);
        }
        inner.listeners.push(listener);
    }

    fn update(&self, change: impl FnOnce(&mut Inner)) -> State {
        let mut inner = self.lock();
        let old_state = inner.state();
        let old_config = inner.config.clone();
        change(&mut inner);
        inner.settle(old_state.mode);

        if inner.config != old_config {
            let event = inner.config_event();
            inner.broadcast(&event);
        }
        let state = inner.state();
        if state != old_state {
            log::info!("state: {state:?}");
            inner.watch.send_replace(state.clone());
            inner.broadcast(&Event::State(state.clone()));
        }
        state
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Inner {
    fn state(&self) -> State {
        State {
            mode: if self.drawn { Mode::Tablet } else { self.forced.or(self.switch).unwrap_or(Mode::Laptop) },
            forced: self.forced,
            switch: self.switch,
            bar_visible: self.bar_visible,
            keyboard_visible: self.keyboard_visible,
            text_field: self.text_field,
            rotation_locked: self.rotation_locked,
            transform: self.transform,
            brightness: self.brightness,
            locked: self.locked,
            server: self.server,
            pen: self.pen,
            caps_lock: self.locks.caps,
            num_lock: self.locks.num,
            wallpaper: self.wallpaper.clone(),
            scheme: self.scheme.clone(),
            scheme_count: self.scheme_count,
            panels: Panels {
                panel_launcher: self.panel_launcher,
                panel_dashboard: self.panel_dashboard,
            },
        }
    }

    /// Brings the rest of the state in line after a change of the mode.
    fn settle(&mut self, old_mode: Mode) {
        let mode = self.state().mode;
        if mode == old_mode {
            return;
        }
        self.keyboard_visible = self.follows() && !self.touch && self.text_field.is_some();
        if mode == Mode::Laptop {
            self.orientation = None;
        }
        if !self.rotation_locked {
            self.transform = self.sensed_transform();
        }
    }

    /// The keyboard comes and goes with the fields. One opened by hand in the laptop mode stays.
    fn follows(&self) -> bool {
        self.config.keyboard.auto && self.state().mode == Mode::Tablet
    }

    /// A laptop stands on its base, whatever the accelerometer says. A computer without one stays
    /// as it is in tablet mode too.
    fn sensed_transform(&self) -> u8 {
        let laptop = self.config.rotation.laptop as u8;
        match self.state().mode {
            Mode::Laptop => laptop,
            Mode::Tablet => self.orientation.unwrap_or(laptop),
        }
    }

    fn config_event(&self) -> Event<Config> {
        Event::Config {
            config: self.config.clone(),
        }
    }

    /// Subscribers that are gone or stuck are dropped; the shell reconnects by itself.
    fn broadcast(&mut self, event: &Event<Config>) {
        for listener in &self.listeners {
            listener(event);
        }
        if self.subscribers.is_empty() {
            return;
        }
        match line(event) {
            Ok(line) => self
                .subscribers
                .retain_mut(|stream| stream.write_all(&line).is_ok()),
            Err(error) => log::error!("cannot encode event: {error}"),
        }
    }
}

fn apply(request: Visibility, visible: bool) -> bool {
    match request {
        Visibility::Show => true,
        Visibility::Hide => false,
        Visibility::Toggle => !visible,
    }
}

pub fn line(event: &Event<Config>) -> serde_json::Result<Vec<u8>> {
    let mut line = serde_json::to_vec(event)?;
    line.push(b'\n');
    Ok(line)
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};

    use super::*;

    /// With a keyboard that comes to the fields.
    fn by_itself() -> Hub {
        let mut config = Config::default();
        config.keyboard.auto = true;
        Hub::new(config)
    }

    #[test]
    fn the_server_mode_is_switched() {
        let hub = Hub::new(Config::default());
        assert!(!hub.state().server);
        assert!(hub.request_server(Switch::Toggle).server);
        assert!(hub.request_server(Switch::On).server);
        assert!(!hub.request_server(Switch::Off).server);
        assert!(!hub.request_server(Switch::Off).server);
    }

    #[test]
    fn the_keyboard_comes_by_hand() {
        let hub = Hub::new(Config::default());
        hub.set_touch(true);
        hub.set_switch(Mode::Tablet);
        hub.touch_program();
        hub.set_text_field(Some(TextField::Text));
        hub.touch_program();
        assert!(!hub.state().keyboard_visible);
        hub.request_keyboard(Visibility::Show);
        hub.set_text_field(None);
        assert!(hub.state().keyboard_visible, "and stays until it is put away");
        hub.leave_field();
        assert!(!hub.state().keyboard_visible);
    }

    #[test]
    fn forced_mode_wins_until_auto() {
        let hub = Hub::new(Config::default());
        assert_eq!(hub.state().mode, Mode::Laptop);

        hub.set_switch(Mode::Tablet);
        assert_eq!(hub.state().mode, Mode::Tablet);

        assert_eq!(hub.request_mode(ModeRequest::Toggle).mode, Mode::Laptop);
        hub.set_switch(Mode::Tablet);
        assert_eq!(hub.state().mode, Mode::Laptop);

        assert_eq!(hub.request_mode(ModeRequest::Auto).mode, Mode::Tablet);
    }

    #[test]
    fn a_far_pen_makes_a_tablet_for_the_time() {
        let hub = Hub::new(Config::default());
        hub.request_mode(ModeRequest::Laptop);
        hub.set_drawn(true);
        assert_eq!(hub.state().mode, Mode::Tablet);
        hub.set_drawn(false);
        assert_eq!(hub.state().mode, Mode::Laptop);

        hub.set_drawn(true);
        assert_eq!(hub.request_mode(ModeRequest::Toggle).mode, Mode::Laptop);
        assert_eq!(hub.request_mode(ModeRequest::Auto).mode, Mode::Laptop);
    }

    #[test]
    fn closing_a_panel_does_not_open_the_keyboard() {
        let hub = by_itself();
        hub.set_text_field(Some(TextField::Text));
        hub.set_switch(Mode::Tablet);
        hub.request_keyboard(Visibility::Hide);
        hub.set_panel_shown(true);
        hub.set_text_field(None);
        hub.set_text_field(Some(TextField::Text));
        assert!(hub.state().keyboard_visible);
        hub.set_panel_shown(false);
        hub.set_text_field(None);
        hub.set_text_field(Some(TextField::Text));
        assert!(!hub.state().keyboard_visible);

        hub.set_panel_shown(true);
        hub.request_keyboard(Visibility::Show);
        hub.set_panel_shown(false);
        assert!(hub.state().keyboard_visible);
    }

    #[test]
    fn going_to_another_program_puts_the_keyboard_away() {
        let hub = by_itself();
        hub.set_switch(Mode::Tablet);
        hub.set_text_field(Some(TextField::Text));
        assert!(hub.state().keyboard_visible);
        hub.leave_field();
        hub.set_text_field(None);
        hub.set_text_field(Some(TextField::Text));
        assert!(!hub.state().keyboard_visible);
        hub.request_keyboard(Visibility::Show);
        assert!(hub.state().keyboard_visible);
    }

    #[test]
    fn keyboard_follows_the_focus_in_tablet_mode_only() {
        let hub = by_itself();
        hub.set_text_field(Some(TextField::Text));
        assert!(!hub.state().keyboard_visible);

        hub.set_switch(Mode::Tablet);
        assert!(hub.state().keyboard_visible);

        // Hidden by hand: typing in the same field does not bring it back.
        hub.request_keyboard(Visibility::Hide);
        hub.set_text_field(Some(TextField::Password));
        assert!(!hub.state().keyboard_visible);

        hub.set_text_field(None);
        hub.set_text_field(Some(TextField::Text));
        assert!(hub.state().keyboard_visible);
        hub.set_switch(Mode::Laptop);
        assert!(!hub.state().keyboard_visible);
    }

    #[test]
    fn the_keyboard_waits_for_a_touch() {
        let hub = by_itself();
        hub.set_touch(true);
        hub.set_text_field(Some(TextField::Text));
        hub.set_switch(Mode::Tablet);
        assert!(!hub.state().keyboard_visible, "the mode is no touch");
        hub.set_text_field(None);
        hub.set_text_field(Some(TextField::Text));
        assert!(!hub.state().keyboard_visible, "nor is the focus");
        hub.touch_program();
        assert!(hub.state().keyboard_visible);

        // On to the next field of a form.
        hub.set_text_field(None);
        assert!(!hub.state().keyboard_visible);
        hub.set_text_field(Some(TextField::Text));
        assert!(hub.state().keyboard_visible);

        // To another program, and into its field.
        hub.leave_field();
        hub.set_text_field(None);
        hub.set_text_field(Some(TextField::Text));
        assert!(!hub.state().keyboard_visible);
        hub.set_text_field(None);
        hub.touch_program();
        assert!(!hub.state().keyboard_visible);
        hub.set_text_field(Some(TextField::Text));
        assert!(hub.state().keyboard_visible);
    }

    #[test]
    fn rotation_follows_the_sensor_until_locked() {
        let hub = Hub::new(Config::default());
        hub.set_orientation(1);
        assert_eq!(hub.state().transform, 0);

        hub.set_switch(Mode::Tablet);
        hub.set_orientation(3);
        assert_eq!(hub.state().transform, 3);

        hub.request_rotation(RotationRequest::Lock);
        hub.set_orientation(0);
        assert_eq!(hub.state().transform, 3);
        assert_eq!(hub.request_rotation(RotationRequest::Auto).transform, 0);

        hub.set_orientation(1);
        hub.set_switch(Mode::Laptop);
        assert_eq!(hub.state().transform, 0);
    }

    #[test]
    fn a_laptop_stands_as_it_is_set() {
        let mut config = Config::default();
        config.rotation.laptop = crate::config::Turn::Left;
        let hub = Hub::new(config.clone());
        assert_eq!(hub.state().transform, 1);

        hub.set_switch(Mode::Tablet);
        assert_eq!(hub.state().transform, 1);
        hub.set_orientation(2);
        assert_eq!(hub.state().transform, 2);
        config.rotation.laptop = crate::config::Turn::Right;
        hub.set_config(config.clone());
        assert_eq!(hub.state().transform, 2);
        hub.set_switch(Mode::Laptop);
        assert_eq!(hub.state().transform, 3);

        hub.request_rotation(RotationRequest::Lock);
        config.rotation.laptop = crate::config::Turn::Normal;
        hub.set_config(config);
        assert_eq!(hub.state().transform, 0);
    }

    #[test]
    fn unrelated_config_change_keeps_the_bar() {
        let hub = Hub::new(Config::default());
        hub.request_bar(Visibility::Show);

        let mut config = Config::default();
        config.frame.thickness = 4;
        assert!(hub.set_config(config.clone()).bar_visible);

        config.bar.autohide = false;
        hub.request_bar(Visibility::Hide);
        assert!(hub.set_config(config).bar_visible);
    }

    #[test]
    fn a_new_palette_in_the_same_file_is_told() {
        let hub = Hub::new(Config::default());
        let (ours, theirs) = UnixStream::pair().unwrap();
        hub.subscribe(theirs).unwrap();
        hub.set_scheme(Some("/scheme.json".into()));
        hub.set_scheme(Some("/scheme.json".into()));
        drop(hub);
        assert_eq!(BufReader::new(ours).lines().count(), 4);
    }

    #[test]
    fn subscribers_get_a_snapshot_then_changes() {
        let hub = Hub::new(Config::default());
        let (ours, theirs) = UnixStream::pair().unwrap();
        hub.subscribe(theirs).unwrap();
        hub.request_mode(ModeRequest::Laptop);
        hub.request_mode(ModeRequest::Laptop);
        hub.request_mode(ModeRequest::Tablet);
        drop(hub);

        let lines: Vec<String> = BufReader::new(ours).lines().map(Result::unwrap).collect();
        assert_eq!(lines.len(), 4);
        assert!(lines[0].contains(r#""type":"config""#));
        assert!(lines[1].contains(r#""forced":null"#));
        assert!(lines[3].contains(r#""mode":"tablet""#));
    }
}
