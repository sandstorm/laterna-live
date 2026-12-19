//! A seek request from the reader to the decoder thread, in one atomic: a generation that counts the seeks (upper 32
//! bits) and the time in milliseconds (lower 32 bits). Frames carry the generation they were decoded for.

use std::sync::atomic::{AtomicU64, Ordering};

/// The newest request; the thread compares its generation with the one it served last.
#[derive(Default)]
pub(super) struct SeekRequest(AtomicU64);

impl SeekRequest {
    pub(super) fn request(&self, generation: u64, seconds: f64) {
        let millis = (seconds.max(0.0) * 1000.0) as u64 & 0xffff_ffff;
        self.0.store((generation << 32) | millis, Ordering::SeqCst);
    }

    pub(super) fn generation(&self) -> u64 {
        self.0.load(Ordering::SeqCst) >> 32
    }

    /// (generation, seconds) of the newest request.
    pub(super) fn get(&self) -> (u64, f64) {
        let request = self.0.load(Ordering::SeqCst);
        (request >> 32, (request & 0xffff_ffff) as f64 / 1000.0)
    }
}
