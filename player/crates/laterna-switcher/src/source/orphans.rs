//! The threads of dropped sources, still freeing their GL objects, waited for at the end.

use std::time::{Duration, Instant};

use parking_lot::Mutex;

/// How long the end waits for the threads of dropped sources.
pub(super) const ORPHANS_WAIT: Duration = Duration::from_secs(10);

/// Threads of dropped sources, still freeing their GL objects.
pub(super) static ORPHANS: Mutex<Vec<std::thread::JoinHandle<()>>> = Mutex::new(Vec::new());

/// Waits for the threads of dropped sources (at the end, outside a GL turn).
pub fn join_orphans() {
    join_within(ORPHANS_WAIT);
}

pub(super) fn join_within(wait: Duration) {
    let all: Vec<_> = ORPHANS.lock().drain(..).collect();
    let until = Instant::now() + wait;
    for thread in all {
        while !thread.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(2));
        }
        if thread.is_finished() {
            let _ = thread.join();
        } else {
            log::warn!("{}: does not end, left behind", thread.thread().name().unwrap_or("source"));
        }
    }
}
