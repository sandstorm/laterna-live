//! `Transport`: where a timeline is on the show clock.

use laterna_show_types::time::ShowSeconds;

/// Seconds a timeline's songs take to fade out.
pub const FADE_OUT: f64 = 4.0;

/// Where a timeline is. It goes on with the show clock, whether it is on air or not.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Transport {
    /// stands at these seconds
    Stopped(f64),
    /// plays: its start was at `start` seconds of the show clock; it began `from` seconds after that, and stands there until
    /// the clock reaches it. `ends`: it fades out, and stands from that second of the show clock on
    Playing { start: ShowSeconds, from: f64, ends: Option<ShowSeconds> },
}

impl Transport {
    /// Its position when the show clock is at `now`.
    pub fn position(self, now: ShowSeconds) -> f64 {
        match self {
            Transport::Stopped(position) => position,
            Transport::Playing { start, from, ends } => (ends.map_or(now, |ends| now.min(ends)) - start).max(from),
        }
    }

    /// Plays on from `position`, `wait` seconds after `now`.
    pub fn play(position: f64, now: ShowSeconds, wait: f64) -> Transport {
        Transport::Playing { start: now + wait - position, from: position, ends: None }
    }

    /// Its songs fade out from `now` on, then it stands. (One that fades out already goes on doing so.)
    pub fn fade_out(self, now: ShowSeconds) -> Transport {
        match self {
            Transport::Playing { start, from, ends: None } => Transport::Playing { start, from, ends: Some(now + FADE_OUT) },
            other => other,
        }
    }

    pub fn fading_out(self) -> bool {
        matches!(self, Transport::Playing { ends: Some(_), .. })
    }

    /// It faded out before `now`: it stands.
    pub fn settled(self, now: ShowSeconds) -> Transport {
        match self {
            Transport::Playing { ends: Some(ends), .. } if now >= ends => Transport::Stopped(self.position(now)),
            other => other,
        }
    }

    /// How loud its songs are at `now`, 0..1 (squared: a fade the ear hears as even).
    pub fn level(self, now: ShowSeconds) -> f32 {
        match self {
            Transport::Stopped(_) => 0.0,
            Transport::Playing { ends: None, .. } => 1.0,
            Transport::Playing { ends: Some(ends), .. } => ((ends - now) / FADE_OUT).clamp(0.0, 1.0).powi(2) as f32,
        }
    }

    pub fn playing(self) -> bool {
        matches!(self, Transport::Playing { .. })
    }

    /// At `position`, playing or standing as before.
    pub fn moved(self, position: f64, now: ShowSeconds) -> Transport {
        match self {
            Transport::Stopped(_) => Transport::Stopped(position),
            Transport::Playing { ends, .. } => Transport::Playing { start: now - position, from: position, ends },
        }
    }
}
