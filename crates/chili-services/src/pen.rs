//! Tells when a pen is in use, so that the shell can offer tools for it.

use std::{
    sync::{
        Arc,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    time::Duration,
};

use crate::hub::Hub;

/// The pen counts as put away after this long.
const AWAY: Duration = Duration::from_secs(120);

/// Takes whether the pen is near the screen.
pub fn spawn(hub: &Arc<Hub>) -> Sender<bool> {
    let (sender, receiver) = mpsc::channel();
    let hub = hub.clone();
    crate::keep::thread("pen", move || {
        watch(&receiver, AWAY, |used| {
            hub.set_pen(used);
        });
    });
    sender
}

/// Reports a pen as soon as it comes near, and its absence only after a while.
fn watch(receiver: &Receiver<bool>, away: Duration, mut report: impl FnMut(bool)) {
    let mut near = false;
    let mut used = false;
    loop {
        let event = if used && !near {
            receiver.recv_timeout(away)
        } else {
            receiver.recv().map_err(RecvTimeoutError::from)
        };
        match event {
            Ok(now) => near = now,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let now = near || event.is_ok() && used;
        if now != used {
            used = now;
            report(used);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    #[test]
    fn pen_is_in_use_for_a_while_after_it_leaves() {
        let (sender, receiver) = mpsc::channel();
        let (reports, reported) = mpsc::channel();
        let watcher = thread::spawn(move || {
            watch(&receiver, Duration::from_millis(80), |used| {
                reports.send(used).unwrap();
            });
        });
        let wait = Duration::from_secs(5);
        for near in [true, false, true, false] {
            sender.send(near).unwrap();
        }
        assert_eq!(reported.recv_timeout(wait), Ok(true));
        assert_eq!(reported.recv_timeout(wait), Ok(false));
        sender.send(true).unwrap();
        assert_eq!(reported.recv_timeout(wait), Ok(true));
        drop(sender);
        watcher.join().unwrap();
        assert!(reported.try_recv().is_err());
    }
}
