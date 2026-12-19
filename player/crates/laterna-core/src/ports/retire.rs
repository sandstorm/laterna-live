//! Failed outputs closed on threads of their own: a card can take seconds to stop, and nobody should wait for it
//! but whoever opens a card next.

/// Threads closing failed outputs.
static RETIRING: parking_lot::Mutex<Vec<std::thread::JoinHandle<()>>> = parking_lot::Mutex::new(Vec::new());

/// Drops `output` on a thread of its own.
pub fn retire_on_thread<T: Send + 'static>(output: T) {
    if let Ok(thread) = std::thread::Builder::new().name("close output".into()).spawn(move || drop(output)) {
        let mut all = RETIRING.lock();
        all.retain(|t| !t.is_finished());
        all.push(thread);
    }
}

/// Waits for the failed outputs still closing (before a card is opened, and at the end). Several threads may wait at once.
pub fn join_retired() {
    loop {
        {
            let mut all = RETIRING.lock();
            all.retain(|t| !t.is_finished());
            if all.is_empty() {
                return;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn opening_waits_for_what_still_closes() {
        static CLOSED: AtomicBool = AtomicBool::new(false);
        struct Slow;
        impl Drop for Slow {
            fn drop(&mut self) {
                std::thread::sleep(std::time::Duration::from_millis(150));
                CLOSED.store(true, Ordering::Relaxed);
            }
        }
        retire_on_thread(Slow);
        let waits: Vec<_> = (0..2).map(|_| std::thread::spawn(|| { join_retired(); CLOSED.load(Ordering::Relaxed) })).collect();
        assert!(waits.into_iter().all(|t| t.join().unwrap()), "both that wait");
    }
}
