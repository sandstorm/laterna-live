//! `Drift`: keeps a song's sound with the show clock. A sound card's clock and the computer's differ by some hundredths of a
//! percent: milliseconds a minute. The song is played that much faster or slower, too little to be heard (0.2 % at most,
//! three hundredths of a semitone).

/// The most a song's speed is changed by.
pub(super) const MOST: f64 = 0.002;
/// Speed changed per second beside, so that a difference goes within some seconds.
const PULL: f64 = 0.2;
/// The measured difference jitters with the device's blocks: smoothed over this many seconds.
const SMOOTH: f64 = 1.0;
/// Further beside than this (seconds): not a drift. The sound is put where it belongs.
const JUMP: f64 = 0.1;

#[derive(Default)]
pub(super) struct Drift {
    /// seconds the sound is ahead, smoothed (None: not measured yet)
    beside: Option<f64>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Correction {
    /// played this much faster (1: as it is)
    Speed(f64),
    Jump,
}

impl Drift {
    /// The sound is `ahead` seconds before where it should be, `dt` seconds after the last time.
    pub(super) fn correct(&mut self, ahead: f64, dt: f64) -> Correction {
        let before = self.beside.unwrap_or(ahead);
        let beside = before + (ahead - before) * (dt / SMOOTH).min(1.0);
        self.beside = Some(beside);
        if beside.abs() > JUMP {
            return Correction::Jump;
        }
        Correction::Speed(1.0 - (beside * PULL).clamp(-MOST, MOST))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays for `seconds` on a card that is `off` too fast, measured in blocks of 10 ms; how far beside it is at the end, and the
    /// furthest after the first minute.
    fn play(off: f64, start: f64, seconds: f64) -> (f64, f64) {
        let (dt, mut drift, mut ahead, mut worst) = (0.005, Drift::default(), start, 0.0f64);
        for k in 0..(seconds / dt) as usize {
            let jitter = if k % 2 == 0 { 0.005 } else { -0.005 };
            let Correction::Speed(speed) = drift.correct(ahead + jitter, dt) else { panic!("{k}: it jumped") };
            assert!((speed - 1.0).abs() <= MOST + 1e-12);
            ahead += dt * (speed * (1.0 + off) - 1.0);
            if k as f64 * dt > 60.0 {
                worst = worst.max(ahead.abs());
            }
        }
        (ahead, worst)
    }

    #[test]
    fn stays_with_the_clock_for_hours() {
        for off in [0.0001, -0.0003] {
            let (end, worst) = play(off, 0.0, 3.0 * 3600.0);
            assert!(end.abs() < 0.002 && worst < 0.002, "{off}: {end} {worst}");
        }
        let (end, _) = play(0.0, 0.05, 120.0);
        assert!(end.abs() < 0.001, "50 ms beside at first: {end}");
    }

    #[test]
    fn far_beside_it_jumps() {
        assert_eq!(Drift::default().correct(3.0, 0.005), Correction::Jump);
        let mut drift = Drift::default();
        assert_eq!(drift.correct(0.0, 0.005), Correction::Speed(1.0));
        assert_ne!(drift.correct(0.5, 0.005), Correction::Jump, "once: a hiccup of the measuring");
    }
}
