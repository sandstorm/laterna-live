//! Ctrl+C, `kill` and a closed terminal, sent to the supervisor: the show gets them (it closes its outputs in order,
//! stop.rs), and is not started again after. (Ctrl+C in the terminal reaches the show by itself as well; one more in
//! the same moment counts as the same one there.)

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

/// The running show's process (0: none).
static SHOW: AtomicI32 = AtomicI32::new(0);
static ASKED: AtomicBool = AtomicBool::new(false);

extern "C" fn on_signal(signal: libc::c_int) {
    ASKED.store(true, Ordering::Relaxed);
    let pid = SHOW.load(Ordering::Relaxed);
    if pid > 0 {
        unsafe { libc::kill(pid, signal) };
    }
}

/// From now on these signals go to the show (`show_is`).
pub fn pass_on() {
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        unsafe { libc::signal(signal, on_signal as *const () as usize) };
    }
}

/// The show runs as `pid` (0: none).
pub fn show_is(pid: u32) {
    SHOW.store(pid as i32, Ordering::Relaxed);
}

/// The supervisor was asked to stop.
pub fn stop_asked() -> bool {
    ASKED.load(Ordering::Relaxed)
}
