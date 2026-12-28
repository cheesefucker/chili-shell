//! The timers of the dashboard. They go on while it is closed, and over a restart of the shell.

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::ui::theme::{read_state, write_state};

const FILE: &str = "timers.json";
const MINUTE: i64 = 60_000;
const SECOND: i64 = 1000;
/// The longest one, in minutes.
const MOST: i64 = 24 * 60;

/// One of them. The times are milliseconds by the clock on the wall, which goes on in sleep.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Timer {
    /// How long it is, in whole minutes, and the seconds over them.
    long: i64,
    seconds: i64,
    end: Option<i64>,
    /// What is left while it rests.
    left: Option<i64>,
    /// It rang, and nobody has touched it since.
    pub over: bool,
}

impl Default for Timer {
    fn default() -> Self {
        Self { long: 25, seconds: 0, end: None, left: None, over: false }
    }
}

impl Timer {
    /// How long it is, in seconds.
    pub fn length(&self) -> i64 {
        self.long * 60 + self.seconds
    }

    pub fn runs(&self) -> bool {
        self.end.is_some()
    }

    pub fn rests(&self) -> bool {
        self.left.is_some()
    }

    /// When it ends, in seconds since 1970.
    pub fn end(&self) -> Option<i64> {
        self.end.map(|end| end / 1000)
    }

    /// In milliseconds.
    pub fn left(&self, now: i64) -> i64 {
        match (self.end, self.left) {
            (Some(end), _) => (end - now).max(0),
            (None, Some(left)) => left,
            (None, None) if self.over => 0,
            (None, None) => self.length() * SECOND,
        }
    }

    /// Makes it so many seconds long, and it stands.
    pub fn set(&mut self, seconds: i64) {
        let seconds = seconds.clamp(1, MOST * 60);
        *self = Self { long: seconds / 60, seconds: seconds % 60, ..Self::default() };
    }

    pub fn start(&mut self, now: i64) {
        let left = self.left.take().unwrap_or(self.length() * SECOND);
        self.end = Some(now + left);
        self.over = false;
    }

    pub fn pause(&mut self, now: i64) {
        self.left = self.end.take().map(|end| (end - now).max(0));
    }

    /// Longer by so many minutes, while it runs or rests.
    pub fn add(&mut self, minutes: i64) {
        let more = minutes.min(MOST - self.long - self.seconds.min(1)).max(0);
        self.long += more;
        for time in [&mut self.end, &mut self.left].into_iter().flatten() {
            *time += more * MINUTE;
        }
    }
}

#[derive(Default)]
pub struct Timers {
    /// By the names of their widgets.
    all: BTreeMap<String, Timer>,
}

pub fn now() -> i64 {
    Timestamp::now().as_millisecond()
}

impl Timers {
    pub fn load() -> Self {
        Self { all: read_state(FILE).unwrap_or_default() }
    }

    pub fn get(&self, id: &str) -> Timer {
        self.all.get(id).cloned().unwrap_or_default()
    }

    pub fn change(&mut self, id: &str, change: impl FnOnce(&mut Timer)) {
        change(self.all.entry(id.to_owned()).or_default());
        write_state(FILE, &self.all);
    }

    /// Looks again within a minute: the clock of the timer stands while the computer sleeps.
    pub fn deadline(&self) -> Option<Instant> {
        let next = self.all.values().filter_map(|t| t.end).min()?;
        Some(Instant::now() + Duration::from_millis((next - now()).clamp(0, MINUTE) as u64))
    }

    /// Those that have ended, with their length in seconds. Each is told once.
    pub fn due(&mut self, now: i64) -> Vec<(String, i64)> {
        let mut due = Vec::new();
        for (id, timer) in &mut self.all {
            if timer.end.is_some_and(|end| end <= now) {
                timer.end = None;
                timer.over = true;
                due.push((id.clone(), timer.length()));
            }
        }
        if !due.is_empty() {
            write_state(FILE, &self.all);
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timer_runs_rests_and_ends() {
        let mut timer = Timer::default();
        timer.set(5 * 60);
        assert_eq!(timer.left(0), 5 * MINUTE);
        timer.start(1000);
        assert_eq!(timer.left(1000 + MINUTE), 4 * MINUTE);
        timer.pause(1000 + MINUTE);
        assert!(timer.rests() && timer.left(99 * MINUTE) == 4 * MINUTE);
        timer.add(1);
        timer.start(0);
        assert_eq!((timer.left(0), timer.length(), timer.end()), (5 * MINUTE, 360, Some(300)));
        timer.set(0);
        assert_eq!((timer.length(), timer.runs()), (1, false));
    }

    #[test]
    fn a_timer_can_have_seconds() {
        let mut timer = Timer::default();
        timer.set(90);
        timer.start(0);
        assert_eq!((timer.length(), timer.left(0)), (90, 90_000));
        timer.add(MOST);
        assert_eq!(timer.length(), (MOST - 1) * 60 + 30);
        timer.set(MOST * 60 + 5);
        assert_eq!(timer.length(), MOST * 60);
    }

    #[test]
    fn a_timer_of_an_older_version_is_read() {
        let timer: Timer = serde_json::from_str(r#"{"long":5,"end":null,"left":null,"over":false}"#).unwrap();
        assert_eq!(timer.length(), 300);
    }
}
