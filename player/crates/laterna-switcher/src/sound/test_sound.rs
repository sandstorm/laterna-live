//! `TestSound`: a short chime on one of the show's sound outputs, to hear which loudspeaker that is. It is worked out here:
//! no file, nobody's rights.

use std::sync::Arc;

use laterna_base_media::audio::SoundFile;
use laterna_core::show::show_seconds::ShowSeconds;
use laterna_core::show::state::SoundOutputId;

const RATE: f64 = 48000.0;
/// Its notes: Hz, and when each begins (s).
const NOTES: [(f64, f64); 3] = [(523.25, 0.0), (659.25, 0.16), (783.99, 0.32)];
/// How long it is (s).
const LENGTH: f64 = 1.4;
/// A device that is not there by then plays none (s).
const GIVE_UP: f64 = 5.0;
/// After its last sample, what waits in the device's queue is still heard (s).
const DRAIN: f64 = 0.5;

pub(super) struct TestSound {
    pub(super) output: SoundOutputId,
    pub(super) sound: Arc<SoundFile>,
    /// when it was asked for, and when it began, in seconds of the show clock
    asked: ShowSeconds,
    began: Option<ShowSeconds>,
}

impl TestSound {
    pub(super) fn new(output: SoundOutputId, now: ShowSeconds) -> TestSound {
        TestSound { output, sound: Arc::new(chime()), asked: now, began: None }
    }

    /// When it began: in the block heard at `heard_at`, if that is the first one.
    pub(super) fn began(&mut self, heard_at: ShowSeconds) -> ShowSeconds {
        *self.began.get_or_insert(heard_at)
    }

    /// `delay`: how much later the show's sound is heard, seconds.
    pub(super) fn is_over(&self, now: ShowSeconds, delay: f64) -> bool {
        match self.began {
            Some(began) => now > began + delay + LENGTH + DRAIN,
            None => now > self.asked + GIVE_UP,
        }
    }
}

/// Three notes upwards, each fading away like a bell's.
fn chime() -> SoundFile {
    let note = |time: f64, (hz, start): (f64, f64)| {
        let since = time - start;
        if since < 0.0 {
            return 0.0;
        }
        let tone = |times: f64, level: f64| level * (std::f64::consts::TAU * hz * times * since).sin();
        (tone(1.0, 0.7) + tone(2.0, 0.2) + tone(3.0, 0.1)) * (since / 0.004).min(1.0) * (-5.0 * since).exp()
    };
    let sample = |i: usize| {
        let time = i as f64 / RATE;
        let end = ((LENGTH - time) / 0.05).min(1.0);
        (0.35 * end * NOTES.iter().map(|each| note(time, *each)).sum::<f64>()) as f32
    };
    SoundFile::new(RATE, 1, (0..(LENGTH * RATE) as usize).map(sample).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chime_is_loud_enough_and_never_too_loud() {
        let loudest = chime().samples().iter().fold(0.0f32, |loudest, sample| loudest.max(sample.abs()));
        assert!((0.2..0.8).contains(&loudest), "{loudest}");
        assert!(chime().samples().last().unwrap().abs() < 1e-3, "it ends in silence");
    }
}
