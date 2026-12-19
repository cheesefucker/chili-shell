use std::{
    io::Write,
    os::unix::net::UnixStream,
    sync::{Mutex, MutexGuard, PoisonError},
};

use anyhow::Result;
use chili_ipc::{BarRequest, Event, Mode, ModeRequest, State};

use crate::config::Config;

/// Owns the state and tells subscribers about every change.
pub struct Hub {
    inner: Mutex<Inner>,
}

struct Inner {
    forced: Option<Mode>,
    switch: Option<Mode>,
    bar_visible: bool,
    config: Config,
    subscribers: Vec<UnixStream>,
}

impl Hub {
    pub fn new(config: Config) -> Self {
        Self {
            inner: Mutex::new(Inner {
                forced: None,
                switch: None,
                bar_visible: !config.bar.autohide,
                config,
                subscribers: Vec::new(),
            }),
        }
    }

    pub fn state(&self) -> State {
        self.lock().state()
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
            }
        })
    }

    pub fn request_bar(&self, request: BarRequest) -> State {
        self.update(|inner| {
            inner.bar_visible = match request {
                BarRequest::Show => true,
                BarRequest::Hide => false,
                BarRequest::Toggle => !inner.bar_visible,
            }
        })
    }

    pub fn set_switch(&self, position: Mode) {
        self.update(|inner| inner.switch = Some(position));
    }

    pub fn set_config(&self, config: Config) -> State {
        self.update(|inner| {
            if inner.config.bar.autohide != config.bar.autohide {
                inner.bar_visible = !config.bar.autohide;
            }
            inner.config = config;
        })
    }

    pub fn subscribe(&self, mut stream: UnixStream) -> Result<()> {
        let mut inner = self.lock();
        stream.write_all(&line(&inner.config_event())?)?;
        stream.write_all(&line(&Event::State(inner.state()))?)?;
        inner.subscribers.push(stream);
        Ok(())
    }

    fn update(&self, change: impl FnOnce(&mut Inner)) -> State {
        let mut inner = self.lock();
        let old_state = inner.state();
        let old_config = inner.config.clone();
        change(&mut inner);

        if inner.config != old_config {
            let event = inner.config_event();
            inner.broadcast(&event);
        }
        let state = inner.state();
        if state != old_state {
            log::info!("state: {state:?}");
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
            mode: self.forced.or(self.switch).unwrap_or(Mode::Laptop),
            forced: self.forced,
            switch: self.switch,
            bar_visible: self.bar_visible,
        }
    }

    fn config_event(&self) -> Event<Config> {
        Event::Config {
            config: self.config.clone(),
        }
    }

    /// Subscribers that are gone or stuck are dropped; the shell reconnects by itself.
    fn broadcast(&mut self, event: &Event<Config>) {
        match line(event) {
            Ok(line) => self
                .subscribers
                .retain_mut(|stream| stream.write_all(&line).is_ok()),
            Err(error) => log::error!("cannot encode event: {error}"),
        }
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
    fn unrelated_config_change_keeps_the_bar() {
        let hub = Hub::new(Config::default());
        hub.request_bar(BarRequest::Hide);

        let mut config = Config::default();
        config.frame.thickness = 4;
        assert!(!hub.set_config(config.clone()).bar_visible);

        config.bar.autohide = true;
        hub.request_bar(BarRequest::Show);
        assert!(!hub.set_config(config).bar_visible);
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
