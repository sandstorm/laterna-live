//! `Clicks`: the delay test's clicks (`OutputCommand::DelayTest`), on all of the show's outputs, each planned for a frame of the show
//! clock as a song's sample is: heard `SoundOutputs::delay` after it. Its flash is on the wall in the same frame, so what a microphone
//! hears early or late beside what a camera sees is what the delay lacks.

use laterna_core::show::show_seconds::ShowSeconds;
use std::sync::Arc;

use laterna_base_media::audio::SoundFile;

use super::playback::{SongRun, Wanted};
use super::voice::Gains;

const RATE: f64 = 48000.0;
/// How long one is (s): short, its first sample sharp, so that its beginning is found to the millisecond.
const LENGTH: f64 = 0.005;
/// Its voice starts this long before it (s): the voice's own fade in (5 ms) is over in silence.
const LEAD_IN: f64 = 0.02;
/// After its last sample, what waits in the device's queue is still heard (s).
const DRAIN: f64 = 0.5;

pub(super) struct Clicks {
    /// the show clock's seconds of the frames each is for
    at: Vec<ShowSeconds>,
    sound: Arc<SoundFile>,
}

impl Default for Clicks {
    fn default() -> Clicks {
        Clicks { at: vec![], sound: Arc::new(click()) }
    }
}

impl Clicks {
    pub(super) fn add(&mut self, times: impl IntoIterator<Item = ShowSeconds>) {
        self.at.extend(times);
    }

    pub(super) fn any(&self) -> bool {
        !self.at.is_empty()
    }

    /// Those heard by `now` (`delay`: how much later the show's sound is heard, seconds) are forgotten.
    pub(super) fn forget_heard(&mut self, now: ShowSeconds, delay: f64) {
        self.at.retain(|at| now < *at + delay + LENGTH + DRAIN);
    }

    /// What is heard of them in the block that begins when the show clock is at `heard_at` and lasts `block` seconds; `gains`: on
    /// every output of the show.
    pub(super) fn wanted(&self, heard_at: ShowSeconds, block: f64, gains: &Gains) -> Vec<Wanted> {
        let sounds = |at: &&ShowSeconds| **at - LEAD_IN < heard_at + block && heard_at < **at + LENGTH;
        let wanted = |at: &ShowSeconds| {
            let run = SongRun { owner: None, song: 0, file: "delay test".into(), origin: *at };
            Wanted { run, sound: self.sound.clone(), at: heard_at - *at, gains: gains.clone() }
        };
        self.at.iter().filter(sounds).map(wanted).collect()
    }
}

/// A burst that is loud from its first sample on and gone after 5 ms: two tones (2 and 5 kHz) a microphone hears well.
fn click() -> SoundFile {
    let sample = |i: usize| {
        let time = i as f64 / RATE;
        let tone = |hz: f64| (std::f64::consts::TAU * hz * time).cos();
        (0.8 * (0.6 * tone(2000.0) + 0.4 * tone(5000.0)) * (-time / 0.0015).exp()) as f32
    };
    SoundFile::new(RATE, 1, (0..(LENGTH * RATE) as usize).map(sample).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sharp_and_short() {
        let click = click();
        assert!(click.samples()[0] > 0.7, "loud from its first sample");
        assert!(click.samples().last().unwrap().abs() < 0.05, "gone by its end");
    }

    /// A click is wanted from a little before its moment to its end, at its place in the block.
    #[test]
    fn wanted_around_its_moment() {
        let mut clicks = Clicks::default();
        clicks.add([ShowSeconds(2.0)]);
        let gains = vec![1.0];
        assert!(clicks.wanted(ShowSeconds(1.9), 0.005, &gains).is_empty());
        let wanted = clicks.wanted(ShowSeconds(1.985), 0.005, &gains);
        assert!((wanted[0].at + 0.015).abs() < 1e-9, "15 ms of silence first: {}", wanted[0].at);
        assert!(clicks.wanted(ShowSeconds(2.006), 0.005, &gains).is_empty(), "over");
        clicks.forget_heard(ShowSeconds(2.1), 0.1);
        assert!(clicks.any(), "a delay of 100 ms: still to be heard");
        clicks.forget_heard(ShowSeconds(2.7), 0.1);
        assert!(!clicks.any());
    }
}
