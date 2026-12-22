//! Keeps the services going: a panic in one of them is written down and that service starts
//! again a little later, instead of staying dead until the shell restarts.

use std::{
    future::Future,
    panic::{self, AssertUnwindSafe},
    thread,
    time::{Duration, Instant},
};

/// More crashes than this in a minute and the service is left alone.
const MOST: usize = 5;

/// Writes panics into the log, with the thread they happened in.
pub fn hook() {
    let default = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        // Where the log does not take it, it is printed as always.
        if !log::log_enabled!(target: "panic", log::Level::Error) {
            default(info);
            return;
        }
        let thread = thread::current();
        let name = thread.name().unwrap_or("unnamed");
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        log::error!(target: "panic", "{name} panicked at {place}: {message}");
        let trace = std::backtrace::Backtrace::capture();
        if trace.status() == std::backtrace::BacktraceStatus::Captured {
            log::error!(target: "panic", "{trace}");
        }
    }));
}

/// The recent crashes of one service.
#[derive(Default)]
struct Crashes(Vec<Instant>);

impl Crashes {
    /// Counts one more; the pause before the next try, or None to give up.
    fn again(&mut self, name: &str) -> Option<Duration> {
        let now = Instant::now();
        self.0.retain(|at| now.duration_since(*at) < Duration::from_secs(60));
        self.0.push(now);
        if self.0.len() > MOST {
            log::error!("{name} keeps crashing, it is left stopped");
            return None;
        }
        let pause = Duration::from_secs(1 << (self.0.len() - 1)).min(Duration::from_secs(30));
        log::warn!("{name} crashed, starting again in {}s", pause.as_secs());
        Some(pause)
    }
}

/// Runs work on its own named thread and runs it again after a panic. Work that returns is done.
pub fn thread(name: &str, mut work: impl FnMut() + Send + 'static) {
    let label = name.to_owned();
    let spawned = thread::Builder::new().name(format!("chili-{name}")).spawn(move || {
        let mut crashes = Crashes::default();
        while panic::catch_unwind(AssertUnwindSafe(&mut work)).is_err() {
            match crashes.again(&label) {
                Some(pause) => thread::sleep(pause),
                None => return,
            }
        }
    });
    if let Err(error) = spawned {
        log::error!("cannot start {name}: {error}");
    }
}

/// The same for a task on a runtime: make gives a new future for every try.
pub fn task<F, Fut>(runtime: &tokio::runtime::Handle, name: &'static str, mut make: F)
where
    F: FnMut() -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    let inner = runtime.clone();
    runtime.spawn(async move {
        let mut crashes = Crashes::default();
        loop {
            match inner.spawn(make()).await {
                Err(error) if error.is_panic() => match crashes.again(name) {
                    Some(pause) => tokio::time::sleep(pause).await,
                    None => return,
                },
                _ => return,
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    #[test]
    fn starts_again_after_a_panic() {
        let tries = Arc::new(AtomicUsize::new(0));
        let (done, finished) = std::sync::mpsc::channel();
        let counted = tries.clone();
        super::thread("test", move || {
            if counted.fetch_add(1, Ordering::SeqCst) == 0 {
                panic!("first try");
            }
            let _ = done.send(());
        });
        finished.recv_timeout(std::time::Duration::from_secs(5)).expect("ran again");
        assert_eq!(tries.load(Ordering::SeqCst), 2);
    }
}
