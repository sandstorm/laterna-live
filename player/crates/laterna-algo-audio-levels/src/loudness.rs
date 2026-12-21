//! How loud a sound is, whatever its bands: `AutoGain`, what evens it out, and `Meter`, what a level meter shows.

/// What the loudest of the last seconds is brought to (1: full scale).
const TARGET: f32 = 0.7;
/// Quieter than this is not turned up any more (so at most by 31 dB).
const FLOOR: f32 = 0.02;
/// The loudest sound is forgotten over this many seconds.
const MEMORY: f64 = 8.0;

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, sample| peak.max(sample.abs()))
}

/// Brings the loudest of the last seconds to the same level: a quiet microphone and a loud desk are then alike.
pub struct AutoGain {
    loudest: f32,
}

impl Default for AutoGain {
    fn default() -> AutoGain {
        AutoGain { loudest: FLOOR }
    }
}

impl AutoGain {
    /// Samples as they come, `rate` a second.
    pub fn push(&mut self, samples: &[f32], rate: f64) {
        let forgotten = (-(samples.len() as f64) / rate / MEMORY).exp() as f32;
        self.loudest = (self.loudest * forgotten).max(peak(samples)).max(FLOOR);
    }

    /// How much louder it makes the sound, in dB.
    pub fn decibels(&self) -> f64 {
        20.0 * ((TARGET / self.loudest) as f64).log10()
    }
}

/// A level meter: up at once, down by 20 dB a second.
#[derive(Default)]
pub struct Meter {
    peak: f32,
    /// seconds left to show that the sound was too loud
    clipped: f64,
}

/// How long the meter shows that the sound was too loud.
const CLIP_SHOWN: f64 = 1.0;

impl Meter {
    /// Samples as they come, `rate` a second, heard `decibels` louder than they are.
    pub fn push(&mut self, samples: &[f32], rate: f64, decibels: f64) {
        let seconds = samples.len() as f64 / rate;
        let loud = peak(samples) * 10f64.powf(decibels / 20.0) as f32;
        self.peak = loud.max(self.peak * 10f64.powf(-seconds) as f32);
        self.clipped = if loud >= 1.0 { CLIP_SHOWN } else { (self.clipped - seconds).max(0.0) };
    }

    /// The loudest just now in dB, 0: full scale; -60 at least.
    pub fn decibels(&self) -> f64 {
        20.0 * (self.peak as f64).max(0.001).log10()
    }

    /// It was too loud (over full scale) within the last second.
    pub fn clipping(&self) -> bool {
        self.clipped > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_and_loud_are_alike() {
        let heard = |loud: f32| {
            let mut gain = AutoGain::default();
            gain.push(&[loud, -loud / 2.0], 48000.0);
            loud * 10f64.powf(gain.decibels() / 20.0) as f32
        };
        assert!((heard(0.05) - TARGET).abs() < 1e-4 && (heard(1.0) - TARGET).abs() < 1e-4);
        assert!(heard(0.0001) < 0.01, "noise is not turned up without end");
        // softer after a loud bang: turned up again within seconds
        let mut gain = AutoGain::default();
        gain.push(&[1.0], 48000.0);
        gain.push(&vec![0.1; 48000 * 30], 48000.0);
        assert!((gain.decibels() - 16.9).abs() < 0.1, "{}", gain.decibels());
    }

    #[test]
    fn a_meter_falls_and_holds_the_clip() {
        let mut meter = Meter::default();
        assert_eq!((meter.decibels(), meter.clipping()), (-60.0, false));
        meter.push(&[0.5], 48000.0, 0.0);
        assert!((meter.decibels() + 6.0).abs() < 0.1 && !meter.clipping());
        meter.push(&[0.5], 48000.0, 12.0);
        assert!(meter.clipping());
        meter.push(&vec![0.0; 24000], 48000.0, 12.0);
        assert!(meter.clipping() && meter.decibels() < 0.0);
        meter.push(&vec![0.0; 30000], 48000.0, 12.0);
        assert!(!meter.clipping());
    }
}
