//! `Feed`: sound of this program as an input, beside those of the devices: what is written to it is what its readers hear.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use parking_lot::Mutex;

use super::input::AudioIn;
use super::registry;
use super::sink::{Sink, Writer};

/// Writes an input of this program.
pub struct Feed {
    writer: Writer,
}

impl Feed {
    /// The samples a second it takes.
    pub const RATE: f64 = 48000.0;

    /// An input that is chosen as `name` (`select`), as a device is by its own. A second one with that name takes its place for
    /// readers that come later.
    pub fn new(name: &str) -> Feed {
        let sink = Sink::new();
        sink.sample_rate.store(Feed::RATE.to_bits(), Ordering::Relaxed);
        let writer = sink.writer();
        registry::keep(name, Arc::new(AudioIn { own: sink.clone(), reads: Mutex::new(sink) }));
        Feed { writer }
    }

    /// The next samples (mono).
    pub fn write(&mut self, samples: &[f32]) {
        self.writer.push(samples.iter().copied());
        // (no watch looks after it: the way in must not fill up while nobody reads)
        self.writer.sink.history.lock().catch_up();
    }
}

#[cfg(test)]
mod tests {
    use super::super::{input, select};
    use super::*;

    /// What is written is heard by those who read the chosen input, also when they asked for a device.
    #[test]
    fn heard_when_it_is_chosen() {
        let mut feed = Feed::new("@test feed");
        let chosen = select(Some("@test feed")).unwrap().unwrap();
        let scene = input("Default").unwrap();
        feed.write(&[0.25; 100]);
        feed.write(&[0.5; 2]);
        assert_eq!((chosen.latest(3), scene.latest(3)), (vec![0.25, 0.5, 0.5], vec![0.25, 0.5, 0.5]));
        assert_eq!((scene.sample_rate(), chosen.delivered()), (48000.0, 102));
        select(None).unwrap();
    }
}
