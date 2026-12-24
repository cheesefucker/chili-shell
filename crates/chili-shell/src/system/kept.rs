//! What was read from the net and is good for a while.

use std::{
    collections::HashMap,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// What could not be read is asked for again after this.
const AGAIN: Duration = Duration::from_secs(60);
/// Older than this it has to tell its age.
const OLD: Duration = Duration::from_secs(60 * 60);

struct Slot<T> {
    good: Option<(T, SystemTime)>,
    error: Option<String>,
    /// When it was asked for last, and whether the answer is still to come.
    asked: Option<SystemTime>,
    waits: bool,
}

/// What there is to be seen of one thing.
pub enum Seen<T> {
    Waits,
    Failed(String),
    /// It, and when it was read if that was long ago.
    Shown(T, Option<i64>),
}

/// Things of one kind by their names.
pub struct Kept<T> {
    fresh: Duration,
    slots: HashMap<String, Slot<T>>,
}

/// By the clock on the wall: the other one stands while the computer sleeps.
fn age(at: SystemTime) -> Duration {
    // A clock that was set back makes it old.
    at.elapsed().unwrap_or(Duration::MAX)
}

impl<T: Clone> Kept<T> {
    /// They are good for so long.
    pub fn new(fresh: Duration) -> Self {
        Self { fresh, slots: HashMap::new() }
    }

    fn slot(&mut self, key: &str) -> &mut Slot<T> {
        self.slots.entry(key.to_owned()).or_insert(Slot { good: None, error: None, asked: None, waits: false })
    }

    fn left(&self, slot: &Slot<T>) -> Duration {
        let Some(asked) = slot.asked else { return Duration::ZERO };
        let good = if slot.error.is_some() { AGAIN } else { self.fresh };
        good.saturating_sub(age(asked))
    }

    /// It is time to read this; whoever hears `true` has to do it.
    pub fn due(&mut self, key: &str) -> bool {
        if self.slots.get(key).is_some_and(|slot| slot.waits || !self.left(slot).is_zero()) {
            return false;
        }
        let slot = self.slot(key);
        slot.waits = true;
        slot.asked = Some(SystemTime::now());
        true
    }

    /// How long it is good for.
    pub fn rest(&self, key: &str) -> Duration {
        self.slots.get(key).map_or(AGAIN, |slot| self.left(slot).max(Duration::from_secs(1)))
    }

    pub fn told(&mut self, key: &str, answer: Result<T, String>) {
        let slot = self.slot(key);
        slot.waits = false;
        match answer {
            Ok(good) => {
                slot.good = Some((good, SystemTime::now()));
                slot.error = None;
            }
            // The last answer is better than none.
            Err(error) => slot.error = Some(error),
        }
    }

    pub fn seen(&self, key: &str) -> Seen<T> {
        let Some(slot) = self.slots.get(key) else { return Seen::Waits };
        match (&slot.good, &slot.error) {
            (Some((good, at)), _) => {
                let old = (age(*at) > OLD).then(|| at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64));
                Seen::Shown(good.clone(), old)
            }
            (None, Some(error)) => Seen::Failed(error.clone()),
            (None, None) => Seen::Waits,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_asked_once_and_the_last_answer_stays() {
        let mut kept = Kept::new(Duration::from_secs(900));
        assert!(kept.due("a") && !kept.due("a"));
        assert!(matches!(kept.seen("a"), Seen::Waits));
        kept.told("a", Err("no net".into()));
        assert!(matches!(kept.seen("a"), Seen::Failed(_)));
        assert!(!kept.due("a") && kept.rest("a") <= AGAIN);
        kept.told("a", Ok(1));
        assert!(kept.rest("a") > AGAIN && kept.due("b"));
        kept.told("a", Err("no net".into()));
        assert!(matches!(kept.seen("a"), Seen::Shown(1, None)));
    }
}
