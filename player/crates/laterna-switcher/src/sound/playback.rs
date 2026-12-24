//! `Playback`: the songs that sound now, mixed onto a device's channels. Where one does not go on as before (another place,
//! another song, Stop) the old sound fades out while the new one fades in: no click.

use std::sync::Arc;

use laterna_base_media::audio::SoundFile;
use laterna_core::show::show_seconds::ShowSeconds;
use laterna_core::api::song_view::SongOwner;

use super::drift::{Correction, Drift};
use super::voice::{Gains, Voice, BLOCK};

/// A song as it goes on: moved, sought or played anew it is another one.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct SongRun {
    /// None: the test sound
    pub(super) owner: Option<SongOwner>,
    /// its number in the timeline or the playlist
    pub(super) song: u32,
    pub(super) file: String,
    /// when its file's start would be
    pub(super) origin: ShowSeconds,
}

impl SongRun {
    fn is(&self, other: &SongRun) -> bool {
        (self.origin - other.origin).abs() < 1e-6 && (&self.owner, self.song, &self.file) == (&other.owner, other.song, &other.file)
    }
}

/// What is to be heard in the next block.
pub(super) struct Wanted {
    pub(super) run: SongRun,
    pub(super) sound: Arc<SoundFile>,
    /// seconds in the song at the block's start
    pub(super) at: f64,
    pub(super) gains: Gains,
}

struct Playing {
    run: SongRun,
    voice: Voice,
    drift: Drift,
}

pub(super) struct Playback {
    /// the device's
    rate: f64,
    channels: usize,
    playing: Vec<Playing>,
}

impl Playback {
    pub(super) fn new(rate: f64, channels: usize) -> Playback {
        Playback { rate, channels, playing: vec![] }
    }

    /// Seconds of a block.
    pub(super) fn block(&self) -> f64 {
        BLOCK as f64 / self.rate
    }

    /// The next block, frame after frame.
    pub(super) fn render(&mut self, wanted: Vec<Wanted>) -> Vec<f32> {
        let (mut out, dt) = (vec![0.0; BLOCK * self.channels], self.block());
        for old in self.playing.iter_mut().filter(|playing| !wanted.iter().any(|wanted| wanted.run.is(&playing.run))) {
            old.voice.leave();
        }
        for leaving in self.playing.iter_mut().filter(|playing| playing.voice.leaving()) {
            leaving.voice.fade_out(&mut out);
        }
        for wanted in wanted {
            self.play(wanted, dt, &mut out);
        }
        self.playing.retain(|playing| !playing.voice.gone());
        out
    }

    /// Goes on with the song, or starts it where it belongs.
    fn play(&mut self, wanted: Wanted, dt: f64, out: &mut [f32]) {
        if let Some(playing) = self.playing.iter_mut().find(|playing| !playing.voice.leaving() && playing.run.is(&wanted.run)) {
            match playing.drift.correct(playing.voice.position() - wanted.at, dt) {
                Correction::Speed(speed) => return playing.voice.add_to(out, speed, &wanted.gains),
                Correction::Jump => {
                    playing.voice.leave();
                    playing.voice.fade_out(out);
                }
            }
        }
        match Voice::start(wanted.sound, wanted.at, self.rate, wanted.gains.clone()) {
            Ok(mut voice) => {
                voice.add_to(out, 1.0, &wanted.gains);
                self.playing.push(Playing { run: wanted.run, voice, drift: Drift::default() });
            }
            Err(e) => log::warn!("sound: {}", e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(song: u32, origin: ShowSeconds) -> SongRun {
        SongRun { owner: Some(SongOwner::Timeline("g/show".into())), song, file: "a.wav".into(), origin }
    }

    /// Ten seconds of a tone of 100 Hz on three channels, each half as loud as the one before.
    fn tone() -> Arc<SoundFile> {
        let tone = |i: usize| (std::f64::consts::TAU * 100.0 * i as f64 / 48000.0).sin() as f32;
        Arc::new(SoundFile::new(48000.0, 3, (0..480000).flat_map(|i| [tone(i), tone(i) / 2.0, tone(i) / 4.0]).collect()))
    }

    /// The song's channels on the device's outputs 3, 1 and 2.
    const GAINS: [f32; 9] = [0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];

    fn wanted(song: u32, origin: ShowSeconds, at: f64, sound: &Arc<SoundFile>) -> Vec<Wanted> {
        vec![Wanted { run: run(song, origin), sound: sound.clone(), at, gains: GAINS.to_vec() }]
    }

    /// The biggest step from one sample to the next on output 3.
    fn roughest(sound: &[f32]) -> f32 {
        let output: Vec<f32> = sound.chunks_exact(3).map(|frame| frame[2]).collect();
        output.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn channels_on_their_outputs() {
        let (sound, mut playback) = (tone(), Playback::new(48000.0, 3));
        let block = playback.block();
        let heard: Vec<f32> = (0..20).flat_map(|k| playback.render(wanted(1, ShowSeconds(0.0), 1.0 + k as f64 * block, &sound))).collect();
        let loudest = |output: usize| heard.chunks_exact(3).map(|frame| frame[output].abs()).fold(0.0, f32::max);
        for (output, expected) in [(0, 0.5), (1, 0.25), (2, 1.0)] {
            assert!((loudest(output) - expected).abs() < 0.02, "output {output}: {}", loudest(output));
        }
    }

    /// Songs of every rate played over their end into themselves again, always a little off the clock: nothing is read that is not there.
    #[test]
    fn over_the_end_and_again() {
        for (song_rate, channels) in [(44100.0, 2), (48000.0, 1), (96000.0, 2), (22050.0, 3)] {
            for device_rate in [44100.0, 48000.0, 192000.0] {
                let seconds = 0.777;
                let sound = Arc::new(SoundFile::new(song_rate, channels, vec![0.5; (song_rate * seconds) as usize * channels]));
                let mut playback = Playback::new(device_rate, 2);
                let block = playback.block();
                let mut now: f64 = 0.0;
                for k in 0..(6.0 / block) as usize {
                    now += block * (1.0 + 0.004 * (k as f64 / 50.0).sin());
                    let turn = (now / seconds).floor();
                    let of = |turn: f64| Wanted { run: run(1, ShowSeconds(turn * seconds)), sound: sound.clone(), at: now - turn * seconds, gains: vec![0.5; channels * 2] };
                    let ends_in_block = now + block > (turn + 1.0) * seconds;
                    let heard = playback.render(std::iter::once(of(turn)).chain(ends_in_block.then(|| of(turn + 1.0))).collect());
                    assert!(heard.iter().all(|sample| sample.is_finite() && sample.abs() < 4.0), "{song_rate} {device_rate} {now}");
                }
            }
        }
    }

    /// Played, sought, stopped, another song, a jump of the clock: a tone never steps more than a tone does.
    #[test]
    fn no_clicks() {
        let (sound, mut playback) = (tone(), Playback::new(48000.0, 3));
        let block = playback.block();
        let mut heard = vec![];
        let mut play = |blocks: usize, song: u32, origin: ShowSeconds, from: f64| {
            for k in 0..blocks {
                heard.extend(playback.render(wanted(song, origin, from + k as f64 * block, &sound)));
            }
        };
        play(30, 1, ShowSeconds(0.0), 0.0013);
        play(30, 1, ShowSeconds(-4.0), 4.0123);
        play(30, 2, ShowSeconds(9.0), 0.5);
        play(400, 2, ShowSeconds(9.0), 1.2);
        for _ in 0..5 {
            heard.extend(playback.render(vec![]));
        }
        assert!(heard[heard.len() - 3..].iter().all(|sample| *sample == 0.0), "it went");
        assert!(playback.playing.is_empty());
        let a_tones = std::f32::consts::TAU * 100.0 / 48000.0;
        assert!(roughest(&heard) < 3.0 * a_tones, "{} {}", roughest(&heard), a_tones);
    }
}
