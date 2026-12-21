//! `AudioIn`: one device's input, kept open on a thread of its own (streams cannot change threads) and opened again
//! when it stops delivering; read by every reader of the process.

use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use super::registry::level;
use super::sink::{newest_into, Sink, Writer};

/// One device's input.
pub struct AudioIn {
    /// its device's
    pub(super) own: Arc<Sink>,
    /// the one it reads: its own, or the selected input's (`select`)
    pub(super) reads: Mutex<Arc<Sink>>,
}

/// An open device: what keeps it running, its sample rate and what to log.
pub(super) type Opened<S> = (S, f64, String);

/// How an input watches its device.
#[derive(Clone, Copy)]
pub(super) struct Watch {
    /// looked at this often
    every: Duration,
    /// nothing delivered for this long: it is gone
    stall: Duration,
    /// between two tries to open it again
    retry: Duration,
}

pub(super) const WATCH: Watch =
    Watch { every: Duration::from_millis(250), stall: Duration::from_secs(3), retry: Duration::from_secs(2) };

/// How long a reader waits for a device to open.
const OPEN_WAIT: Duration = Duration::from_secs(10);

impl AudioIn {
    /// Opens a device with `open` on a thread that keeps it and opens it again when it fails. An error: it did not
    /// open the first time, and the thread is gone.
    pub(super) fn start<S>(
        label: String, watch: Watch, open: impl Fn(Writer) -> Result<Opened<S>, String> + Send + 'static,
    ) -> Result<Arc<AudioIn>, String> {
        let sink = Sink::new();
        let input = Arc::new(AudioIn { own: sink.clone(), reads: Mutex::new(sink.clone()) });
        let (opened_tx, opened_rx) = channel();
        std::thread::Builder::new()
            .name("audio input".into())
            .spawn(move || {
                let stream = match open(sink.writer()) {
                    Ok((stream, rate, what)) => {
                        sink.sample_rate.store(rate.to_bits(), Ordering::Relaxed);
                        eprintln!("audio input: {}", what);
                        let _ = opened_tx.send(Ok(()));
                        stream
                    }
                    Err(e) => {
                        let _ = opened_tx.send(Err(e));
                        return;
                    }
                };
                keep_open(&sink, &label, watch, &open, stream);
            })
            .map_err(|e| e.to_string())?;
        opened_rx.recv_timeout(OPEN_WAIT).unwrap_or_else(|_| Err("does not open".into()))?;
        Ok(input)
    }

    fn sink(&self) -> Arc<Sink> {
        self.reads.lock().clone()
    }

    /// The samples that came so far (for `since`).
    pub fn delivered(&self) -> u64 {
        self.sink().read(|history| history.samples)
    }

    /// The mono samples after the `seen`-th as they came in, oldest first (of those still held), and the position after them (for
    /// the next call).
    pub fn since(&self, seen: u64) -> (Vec<f32>, u64) {
        self.sink().read(|history| {
            let unread = (history.samples.saturating_sub(seen) as usize).min(history.ring.len());
            (history.ring.range(history.ring.len() - unread..).copied().collect(), history.samples)
        })
    }

    pub fn sample_rate(&self) -> f64 {
        f64::from_bits(self.sink().sample_rate.load(Ordering::Relaxed))
    }

    /// the last `n` mono samples, oldest first (zeros before the stream delivered enough), at the level set for every
    /// reader (`set_level`).
    pub fn latest(&self, n: usize) -> Vec<f32> {
        let mut out = vec![0.0; n];
        self.sink().read(|history| {
            let (front, back) = history.ring.as_slices();
            newest_into(front, back, &mut out);
        });
        let level = level();
        if level != 1.0 {
            out.iter_mut().for_each(|sample| *sample *= level);
        }
        out
    }
}

/// Watches the stream: when nothing comes for `watch.stall` or the stream failed, it is dropped, the readers hear
/// silence, and the device is opened again every `watch.retry` until it is back.
fn keep_open<S>(
    sink: &Arc<Sink>, label: &str, watch: Watch, open: &impl Fn(Writer) -> Result<Opened<S>, String>, stream: S,
) -> ! {
    let mut stream = Some(stream);
    let (mut seen, mut since, mut gone) = (0, Instant::now(), false);
    loop {
        std::thread::sleep(watch.every);
        // also when nobody reads: the stream's ring must not fill up
        sink.history.lock().catch_up();
        let calls = sink.calls.load(Ordering::Relaxed);
        if calls != seen {
            (seen, since) = (calls, Instant::now());
            if std::mem::take(&mut gone) {
                eprintln!("audio input \"{}\": back", label);
            }
        }
        if !sink.failed.load(Ordering::Relaxed) && since.elapsed() < watch.stall {
            continue;
        }
        if !std::mem::replace(&mut gone, true) {
            eprintln!("audio input \"{}\": no sound any more; silent until it is back", label);
        }
        drop(stream.take());
        sink.history.lock().forget();
        seen = sink.calls.load(Ordering::Relaxed);
        sink.failed.store(false, Ordering::Relaxed);
        while stream.is_none() {
            std::thread::sleep(watch.retry);
            if let Ok((reopened, rate, _)) = open(sink.writer()) {
                sink.sample_rate.store(rate.to_bits(), Ordering::Relaxed);
                stream = Some(reopened);
            }
        }
        since = Instant::now();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicU64};

    use super::*;
    use crate::audio::sink::{INCOMING, RING};

    /// What a stream writes reaches the history on the next read: the newest RING kept, every sample counted; what
    /// does not fit the stream's ring before anyone reads is dropped; a new stream starts from silence.
    #[test]
    fn written_samples_reach_the_readers() {
        let sink = Sink::new();
        let input = AudioIn { own: sink.clone(), reads: Mutex::new(sink.clone()) };
        let mut w = sink.writer();
        assert_eq!((input.delivered(), input.latest(3)), (0, vec![0.0; 3]));
        w.push([1.0, 2.0].into_iter());
        assert_eq!(input.latest(3), [0.0, 1.0, 2.0]);
        for k in 0..20 {
            w.push((0..2048).map(|i| (k * 2048 + i) as f32));
            sink.history.lock().catch_up();
        }
        let total = 2 + 20 * 2048;
        assert_eq!(input.delivered(), total);
        assert_eq!(sink.history.lock().ring.len(), RING);
        assert_eq!(input.latest(2), [(20 * 2048 - 2) as f32, (20 * 2048 - 1) as f32]);
        // nobody reads: the stream's ring fills, the rest of a callback is dropped and the callback goes on
        w.push(std::iter::repeat_n(5.0, INCOMING + 10));
        w.push([6.0].into_iter());
        assert_eq!(input.delivered(), total + INCOMING as u64);
        assert_eq!(input.latest(1), [5.0]);
        assert_eq!(sink.calls.load(Ordering::Relaxed), 23);
        // a new stream: what the last one left is not read
        w.push([7.0].into_iter());
        sink.history.lock().forget();
        let mut w = sink.writer();
        assert_eq!(input.latest(1), [0.0]);
        w.push([8.0].into_iter());
        assert_eq!(input.latest(2), [0.0, 8.0]);
    }

    /// A device that goes away: silence, then its sound again once it is back; what reads it keeps its handle.
    #[test]
    fn an_unplugged_device_comes_back() {
        static PLUGGED: AtomicBool = AtomicBool::new(true);
        /// a device that delivers its value every 2 ms while it is open and plugged in
        struct Fake(Arc<AtomicBool>);
        impl Drop for Fake {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Relaxed);
            }
        }
        let opened = Arc::new(AtomicU64::new(0));
        let count = opened.clone();
        let watch = Watch { every: Duration::from_millis(5), stall: Duration::from_millis(100), retry: Duration::from_millis(10) };
        let a = AudioIn::start("fake".into(), watch, move |mut writer: Writer| {
            if !PLUGGED.load(Ordering::Relaxed) {
                return Err("not there".into());
            }
            let n = count.fetch_add(1, Ordering::Relaxed) + 1;
            let closed = Arc::new(AtomicBool::new(false));
            let c = closed.clone();
            std::thread::spawn(move || {
                while !c.load(Ordering::Relaxed) {
                    if PLUGGED.load(Ordering::Relaxed) {
                        writer.push([n as f32; 4].into_iter());
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
            });
            Ok((Fake(closed), 44100.0 * n as f64, "fake".into()))
        })
        .unwrap();
        let until = |v: f32| {
            let t = Instant::now();
            while a.latest(1)[0] != v && t.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(Duration::from_millis(2));
            }
            assert_eq!(a.latest(1), [v]);
        };
        until(1.0);
        assert_eq!(a.sample_rate(), 44100.0);
        PLUGGED.store(false, Ordering::Relaxed);
        until(0.0);
        PLUGGED.store(true, Ordering::Relaxed);
        until(2.0);
        let seen = a.delivered();
        std::thread::sleep(Duration::from_millis(30));
        let (new, now) = a.since(seen);
        assert!(!new.is_empty() && new.len() % 4 == 0 && new.iter().all(|s| *s == 2.0), "{:?}", new);
        assert_eq!(now, seen + new.len() as u64);
        assert_eq!((a.sample_rate(), opened.load(Ordering::Relaxed)), (88200.0, 2));
        // one that is not there at the start
        assert!(AudioIn::start::<()>("none".into(), watch, |_| Err("no".into())).is_err());
    }
}
