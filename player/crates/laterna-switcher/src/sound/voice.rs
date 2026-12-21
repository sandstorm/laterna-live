//! `Voice`: a song as it is heard: read from anywhere in its samples, at the device's rate and at a speed that can change
//! a little (rubato), its channels mixed onto the device's.

use std::sync::Arc;

use laterna_base_media::audio::SoundFile;
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Async, FixedAsync, Resampler, SincInterpolationParameters, SincInterpolationType, WindowFunction};

use super::drift::MOST;

/// Frames of the device that are worked out at once (some 5 ms).
pub(super) const BLOCK: usize = 256;
/// Seconds it takes to come and to go.
const FADE: f64 = 0.005;
/// Half the filter's length, in frames of the song.
const HALF: usize = 64;
/// How many of the song's frames the filter's output is behind what it was given.
const LAG: i64 = HALF as i64 - 1;

/// How loud each of a song's channels is on each of the device's: `gains[song's channel * device's channels + device's]`.
pub(super) type Gains = Vec<f32>;

pub(super) struct Voice {
    song: Arc<SoundFile>,
    resampler: Async<f32>,
    /// the song's frame that is read next
    next: i64,
    read: Vec<f32>,
    block: Vec<f32>,
    gains: Gains,
    /// 0..1
    fade: f32,
    fade_step: f32,
    leaving: bool,
}

impl Voice {
    /// `song` from `at` seconds on, at the device's `rate`, fading in.
    pub(super) fn start(song: Arc<SoundFile>, at: f64, rate: f64, gains: Gains) -> Result<Voice, String> {
        let filter = SincInterpolationParameters {
            sinc_len: 2 * HALF,
            f_cutoff: 0.95,
            interpolation: SincInterpolationType::Linear,
            oversampling_factor: 256,
            window: WindowFunction::BlackmanHarris2,
        };
        let channels = song.channels();
        let resampler = Async::new_sinc(rate / song.rate(), 1.0 + 2.0 * MOST, &filter, BLOCK, channels, FixedAsync::Output).map_err(|e| e.to_string())?;
        // a block goes in before: the filter needs the samples on both sides of the first one
        let next = (at * song.rate()).round() as i64 + LAG - resampler.input_frames_next() as i64;
        let read = vec![0.0; resampler.input_frames_max() * channels];
        let mut voice = Voice { song, resampler, next, read, block: vec![0.0; BLOCK * channels], gains, fade: 0.0, fade_step: (1.0 / (FADE * rate)) as f32, leaving: false };
        voice.read_block();
        Ok(voice)
    }

    /// Where in the song the next block begins, in seconds.
    pub(super) fn position(&self) -> f64 {
        (self.next - LAG) as f64 / self.song.rate()
    }

    /// Fades out from now on.
    pub(super) fn leave(&mut self) {
        self.leaving = true;
    }

    pub(super) fn leaving(&self) -> bool {
        self.leaving
    }

    /// It faded out.
    pub(super) fn gone(&self) -> bool {
        self.leaving && self.fade <= 0.0
    }

    /// Its next block while it fades out.
    pub(super) fn fade_out(&mut self, out: &mut [f32]) {
        let gains = self.gains.clone();
        self.add_to(out, 1.0, &gains);
    }

    /// Adds its next `BLOCK` frames to `out` (as many samples a frame as the device has channels), at `speed` (1: as it is) and going
    /// to `gains`.
    pub(super) fn add_to(&mut self, out: &mut [f32], speed: f64, gains: &Gains) {
        let _ = self.resampler.set_resample_ratio_relative(1.0 / speed, true);
        self.read_block();
        let (channels, outputs) = (self.song.channels(), out.len() / BLOCK);
        for (k, (frame, heard)) in self.block.chunks_exact(channels).zip(out.chunks_exact_mut(outputs)).enumerate() {
            let step = if self.leaving { -self.fade_step } else { self.fade_step };
            self.fade = (self.fade + step).clamp(0.0, 1.0);
            let along = (k + 1) as f32 / BLOCK as f32;
            for (channel, sample) in frame.iter().enumerate() {
                for (output, heard) in heard.iter_mut().enumerate() {
                    let at = channel * outputs + output;
                    let gain = self.gains[at] + (gains[at] - self.gains[at]) * along;
                    *heard += sample * gain * self.fade;
                }
            }
        }
        self.gains.copy_from_slice(gains);
    }

    /// The next frames of the song into `block`; silence before its start and after its end.
    fn read_block(&mut self) {
        let (channels, frames) = (self.song.channels(), self.resampler.input_frames_next());
        let read = &mut self.read[..frames * channels];
        read.fill(0.0);
        let there = self.next.clamp(0, self.song.frames() as i64)..(self.next + frames as i64).clamp(0, self.song.frames() as i64);
        if !there.is_empty() {
            let to = (there.start - self.next) as usize * channels;
            let from = &self.song.samples()[there.start as usize * channels..there.end as usize * channels];
            read[to..to + from.len()].copy_from_slice(from);
        }
        let (Ok(input), Ok(mut output)) = (InterleavedSlice::new(read, channels, frames), InterleavedSlice::new_mut(&mut self.block, channels, BLOCK)) else { return };
        match self.resampler.process_into_buffer(&input, &mut output, None) {
            Ok((frames, _)) => self.next += frames as i64,
            Err(e) => log::warn!("sound: {}", e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One sample of 1 at frame 10000, `rate` frames a second.
    fn click(rate: f64) -> Arc<SoundFile> {
        Arc::new(SoundFile::new(rate, 1, (0..20000).map(|i| if i == 10000 { 1.0 } else { 0.0 }).collect()))
    }

    #[test]
    fn begins_where_it_was_asked_to() {
        for rate in [44100.0, 48000.0, 96000.0] {
            let mut voice = Voice::start(click(rate), 9000.0 / rate, 48000.0, vec![1.0]).unwrap();
            let mut heard = vec![];
            for _ in 0..8 {
                assert!((voice.position() - (9000.0 / rate + heard.len() as f64 / 48000.0)).abs() < 3.0 / rate, "{rate}: {}", voice.position());
                let mut block = [0.0; BLOCK];
                voice.add_to(&mut block, 1.0, &vec![1.0]);
                heard.extend(block);
            }
            let loudest = (0..heard.len()).max_by(|a, b| heard[*a].abs().total_cmp(&heard[*b].abs())).unwrap() as f64;
            let expected = 1000.0 * 48000.0 / rate;
            assert!((loudest - expected).abs() <= 2.0, "{rate}: heard at frame {loudest}, not {expected}");
        }
    }

    /// A minute at changing speeds: the position still says what is heard.
    #[test]
    fn knows_its_position() {
        let clicks = SoundFile::new(44100.0, 1, (0..44100 * 70).map(|i| if i % 44100 == 0 { 1.0 } else { 0.0 }).collect());
        let mut voice = Voice::start(Arc::new(clicks), 0.5, 48000.0, vec![1.0]).unwrap();
        for k in 0..60 * 48000 / BLOCK {
            let from = voice.position();
            let mut block = [0.0; BLOCK];
            voice.add_to(&mut block, 1.0 + MOST * (k as f64 / 300.0).sin(), &vec![1.0]);
            let loudest = (0..BLOCK).max_by(|a, b| block[*a].abs().total_cmp(&block[*b].abs())).unwrap();
            if block[loudest].abs() > 0.6 {
                let at = from + loudest as f64 / 48000.0;
                assert!((at - at.round()).abs() < 0.0001, "heard a click at {at}");
            }
        }
    }
}
