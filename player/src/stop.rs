//! Ctrl+C, `kill` and a closed terminal end a running show in order: the outputs are closed first. A DeckLink card whose
//! program just ends without that can stay taken until it is unplugged.
//!
//! One Ctrl+C can arrive twice in the same moment (the terminal sends it to `mise` and to us, and mise passes it on), so
//! a second one means "now, at once" only well after the first. A program that hangs never gets to look whether it was
//! asked: a thread ends it then, or it would go on in the background and keep the card and the web page's port.

use std::sync::atomic::{AtomicU64, Ordering};

/// When it was first asked to stop (ms of the monotonic clock; 0: not yet).
static ASKED: AtomicU64 = AtomicU64::new(0);

/// A Ctrl+C this long after the first ends the process although it is still closing its outputs.
const FORCE_MS: u64 = 5000;

/// Asked this long ago and still here: something hangs.
const HANGS_MS: u64 = 15_000;

/// (allowed in a signal handler)
fn now_ms() -> u64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    t.tv_sec as u64 * 1000 + t.tv_nsec as u64 / 1_000_000 + 1
}

/// Whether a signal at `now` ends the process at once, when the first came at `first` (0: this is the first).
fn forces(sig: libc::c_int, first: u64, now: u64) -> bool {
    sig == libc::SIGINT && first != 0 && now.saturating_sub(first) >= FORCE_MS
}

extern "C" fn on_signal(sig: libc::c_int) {
    let now = now_ms();
    let first = ASKED.compare_exchange(0, now, Ordering::Relaxed, Ordering::Relaxed).err().unwrap_or(0);
    if forces(sig, first, now) {
        unsafe { libc::_exit(130) };
    }
}

/// From now on these signals only ask (`asked`).
pub fn install() {
    for s in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        unsafe { libc::signal(s, on_signal as *const () as usize) };
    }
    let _ = std::thread::Builder::new().name("stop".into()).spawn(|| {
        let mut said = false;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(250));
            let first = ASKED.load(Ordering::Relaxed);
            let since = if first == 0 { 0 } else { now_ms().saturating_sub(first) };
            if since >= HANGS_MS {
                eprintln!("quit: something hangs, ending anyway");
                unsafe { libc::_exit(1) };
            }
            if since >= FORCE_MS && !said {
                said = true;
                eprintln!("still closing the outputs (Ctrl+C again: end at once)");
            }
        }
    });
}

/// The run loop ends when this is true.
pub fn asked() -> bool {
    ASKED.load(Ordering::Relaxed) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_doubled_ctrl_c_is_one() {
        assert!(!forces(libc::SIGINT, 0, 100));
        assert!(!forces(libc::SIGINT, 100, 100), "mise passed it on");
        assert!(!forces(libc::SIGINT, 100, 1500), "impatient: the card is still closing");
        assert!(forces(libc::SIGINT, 100, 100 + FORCE_MS));
        assert!(!forces(libc::SIGTERM, 100, 100_000));
    }
}
