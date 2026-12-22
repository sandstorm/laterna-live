//! `Tape`: the monitored timeline's songs, read along the scrub's `Stretch`es at any speed, backwards too: the samples between two of
//! the file's are interpolated (cubic), so that a slow movement sounds pitched down and not stepped. A held sample would be a step to
//! the loudspeaker: `DcBlock` takes it out.

use std::sync::Arc;

use laterna_base_media::audio::SoundFile;

use super::scrub::Stretch;
use super::voice::Gains;

/// A song on the tape: from `start` to `end` (seconds of the timeline), its file `from` seconds on at `start`, its channels on the
/// device's as `gains` says.
pub(super) struct TapeSong {
    pub(super) start: f64,
    pub(super) end: f64,
    pub(super) from: f64,
    pub(super) sound: Arc<SoundFile>,
    pub(super) gains: Gains,
}

pub(super) struct Tape {
    pub(super) songs: Vec<TapeSong>,
}

impl Tape {
    /// `frames` frames of `outputs` channels each: the stretches, read from the songs.
    pub(super) fn read(&self, stretches: &[Stretch], frames: usize, outputs: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames * outputs];
        for stretch in stretches.iter().filter(|stretch| stretch.level != (0.0, 0.0)) {
            for (k, heard) in out.chunks_exact_mut(outputs).enumerate() {
                let along = k as f64 / frames as f64;
                let at = stretch.from + (stretch.to - stretch.from) * along;
                let level = stretch.level.0 + (stretch.level.1 - stretch.level.0) * along as f32;
                if let Some(song) = self.songs.iter().rfind(|song| song.start <= at && at < song.end) {
                    song.add(at, level, heard);
                }
            }
        }
        out
    }
}

impl TapeSong {
    /// Its sound at `at` (seconds of the timeline), `level` loud, added to one frame of the device.
    fn add(&self, at: f64, level: f32, heard: &mut [f32]) {
        let frame = (at - self.start + self.from) * self.sound.rate();
        let outputs = heard.len();
        for channel in 0..self.sound.channels() {
            let sample = cubic(&self.sound, frame, channel) * level;
            for (output, heard) in heard.iter_mut().enumerate() {
                *heard += sample * self.gains[channel * outputs + output];
            }
        }
    }
}

/// The file's `channel` at `frame` (between two: a curve through the four around it); silence outside.
fn cubic(sound: &SoundFile, frame: f64, channel: usize) -> f32 {
    let (channels, frames) = (sound.channels(), sound.frames() as i64);
    let i = frame.floor() as i64;
    let at = |k: i64| if (0..frames).contains(&k) { sound.samples()[k as usize * channels + channel] } else { 0.0 };
    let (y0, y1, y2, y3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
    let f = (frame - i as f64) as f32;
    y1 + 0.5 * f * (y2 - y0 + f * (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3 + f * (3.0 * (y1 - y2) + y3 - y0)))
}

/// Takes out what does not swing (below some 40 Hz): a head that stands on a sample.
pub(super) struct DcBlock {
    /// per channel: the last sample in, the last out
    last: Vec<(f32, f32)>,
}

/// How much of the last output stays: 0.995 is some 40 Hz at 48 kHz.
const KEEPS: f32 = 0.995;

impl DcBlock {
    pub(super) fn new(channels: usize) -> DcBlock {
        DcBlock { last: vec![(0.0, 0.0); channels] }
    }

    /// `sound` (frames of as many channels as it was made for) without its DC.
    pub(super) fn filter(&mut self, sound: &mut [f32]) {
        let channels = self.last.len();
        for frame in sound.chunks_exact_mut(channels) {
            for (sample, (x1, y1)) in frame.iter_mut().zip(self.last.iter_mut()) {
                let y = *sample - *x1 + KEEPS * *y1;
                (*x1, *y1) = (*sample, y);
                *sample = y;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48000.0;

    /// A sine of `hz` for ten seconds, on the timeline from 0 on.
    fn tone(hz: f64) -> Tape {
        let sound = SoundFile::new(RATE, 1, (0..480000).map(|i| (std::f64::consts::TAU * hz * i as f64 / RATE).sin() as f32 * 0.5).collect());
        Tape { songs: vec![TapeSong { start: 0.0, end: 10.0, from: 0.0, sound: Arc::new(sound), gains: vec![1.0] }] }
    }

    /// Zero crossings a second.
    fn hz(sound: &[f32]) -> f64 {
        let crossings = sound.windows(2).filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0)).count();
        crossings as f64 / 2.0 / (sound.len() as f64 / RATE)
    }

    /// Played at half speed the tone is an octave lower; twice as fast an octave higher; backwards it is the same tone.
    #[test]
    fn pitch_is_speed() {
        let tape = tone(440.0);
        let frames = 9600;
        for (speed, expected) in [(1.0, 440.0), (0.5, 220.0), (2.0, 880.0), (-1.0, 440.0)] {
            let seconds = frames as f64 / RATE;
            let stretch = Stretch { from: 5.0, to: 5.0 + speed * seconds, level: (1.0, 1.0) };
            let heard = hz(&tape.read(&[stretch], frames, 1));
            assert!((heard - expected).abs() < 6.0, "at {speed}: {heard} Hz");
        }
    }

    /// Before and after the song: silence; the level is a ramp.
    #[test]
    fn only_where_a_song_is() {
        let tape = tone(440.0);
        assert!(tape.read(&[Stretch { from: -1.0, to: -0.5, level: (1.0, 1.0) }], 256, 1).iter().all(|sample| *sample == 0.0));
        assert!(tape.read(&[Stretch { from: 5.0, to: 5.1, level: (0.0, 0.0) }], 256, 1).iter().all(|sample| *sample == 0.0));
        let ramp = tape.read(&[Stretch { from: 5.0, to: 5.0, level: (0.0, 1.0) }], 256, 1);
        assert!(ramp[0] == 0.0 && ramp[255].abs() > ramp[1].abs());
    }

    #[test]
    fn a_held_sample_goes_to_silence() {
        let mut held = vec![0.5f32; 48000];
        DcBlock::new(1).filter(&mut held);
        assert!(held[0] > 0.4 && held[47999].abs() < 1e-3, "{} {}", held[0], held[47999]);
    }
}
