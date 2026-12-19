//! A device's samples: the stream's callback writes them wait-free (`Writer`); readers take them into a history of
//! the last `RING` samples under a lock (`Sink::read`).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;

/// samples kept (the largest AnalyserNode fftSize)
pub(super) const RING: usize = 32768;

/// samples the audio thread can write before they are taken into the history (the watch takes them every 250 ms;
/// 680 ms at 192 kHz)
pub(super) const INCOMING: usize = 4 * RING;

/// A device's samples: written by its stream (`Writer`), read by every reader.
pub(super) struct Sink {
    pub(super) history: Mutex<History>,
    /// bits of an f64 (the device may come back at another rate)
    pub(super) sample_rate: AtomicU64,
    /// callbacks so far
    pub(super) calls: AtomicU64,
    pub(super) failed: AtomicBool,
}

/// The last RING samples, and the open stream's that are not in it yet.
pub(super) struct History {
    pub(super) ring: VecDeque<f32>,
    pub(super) incoming: Option<rtrb::Consumer<f32>>,
    /// samples so far
    pub(super) samples: u64,
}

impl History {
    /// Takes in what the stream wrote since.
    pub(super) fn catch_up(&mut self) {
        let Some(incoming) = &mut self.incoming else { return };
        let Ok(chunk) = incoming.read_chunk(incoming.slots()) else { return };
        self.samples += chunk.len() as u64;
        for s in chunk {
            if self.ring.len() == RING {
                self.ring.pop_front();
            }
            self.ring.push_back(s);
        }
    }

    /// The stream is gone: silence until the next one writes (the count of samples goes on).
    pub(super) fn forget(&mut self) {
        self.ring.clear();
        self.incoming = None;
    }
}

impl Sink {
    pub(super) fn new() -> Arc<Sink> {
        let history = History { ring: VecDeque::with_capacity(RING), incoming: None, samples: 0 };
        Arc::new(Sink {
            history: Mutex::new(history),
            sample_rate: AtomicU64::new(48000f64.to_bits()),
            calls: AtomicU64::new(0),
            failed: AtomicBool::new(false),
        })
    }

    /// The end for a new stream; what the last one wrote and nobody took is dropped.
    pub(super) fn writer(self: &Arc<Sink>) -> Writer {
        let (to, from) = rtrb::RingBuffer::new(INCOMING);
        self.history.lock().incoming = Some(from);
        Writer { to, sink: self.clone() }
    }

    /// The history, up to date.
    pub(super) fn read<R>(&self, f: impl FnOnce(&History) -> R) -> R {
        let mut history = self.history.lock();
        history.catch_up();
        f(&history)
    }
}

/// What a stream's callback writes with, on the audio thread: no lock and no allocation, a wait-free ring and a
/// counter. What does not fit any more (nobody took it in for a while) is dropped.
pub(super) struct Writer {
    to: rtrb::Producer<f32>,
    pub(super) sink: Arc<Sink>,
}

impl Writer {
    pub(super) fn push(&mut self, mono: impl ExactSizeIterator<Item = f32>) {
        let n = mono.len().min(self.to.slots());
        if let Ok(chunk) = self.to.write_chunk_uninit(n) {
            chunk.fill_from_iter(mono);
        }
        self.sink.calls.fetch_add(1, Ordering::Relaxed);
    }
}

/// The newest samples of a ring held as two slices (front, then back) into the end of `out`; what the ring lacks
/// stays as it is in `out`.
pub(super) fn newest_into(front: &[f32], back: &[f32], out: &mut [f32]) {
    let n = out.len();
    let from_back = back.len().min(n);
    out[n - from_back..].copy_from_slice(&back[back.len() - from_back..]);
    let from_front = front.len().min(n - from_back);
    out[n - from_back - from_front..n - from_back].copy_from_slice(&front[front.len() - from_front..]);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The newest samples from a wrapped ring, against a plain copy of the last n.
    #[test]
    fn newest_samples_of_a_wrapped_ring() {
        let mut ring = VecDeque::with_capacity(8);
        for k in 0..13 {
            if ring.len() == 8 {
                ring.pop_front();
            }
            ring.push_back(k as f32);
        }
        for n in [0, 1, 3, 5, 8, 11] {
            let mut out = vec![0.0; n];
            let (f, b) = ring.as_slices();
            newest_into(f, b, &mut out);
            let mut want = vec![0.0; n];
            let have = ring.len().min(n);
            for (k, s) in ring.iter().skip(ring.len() - have).enumerate() {
                want[n - have + k] = *s;
            }
            assert_eq!(out, want, "n = {}", n);
        }
    }
}
