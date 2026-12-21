//! `SongLevels`: how loud a song's bands are and when they hit, worked out for the whole song once.

use laterna_algo_audio_levels::Levels;
use laterna_base_media::audio::SoundFile;

/// A song's levels (bass, mid, high, all; 0..1), a hundred a second, and its hits.
#[derive(Clone, PartialEq, Debug)]
pub struct SongLevels {
    /// seconds from one to the next
    step: f64,
    /// as loud as they are, before attack and release
    sharp: Vec<[f32; 4]>,
    /// with them
    levels: Vec<[f32; 4]>,
    attack: f64,
    release: f64,
    /// per band, when it hits
    hits: [Vec<f64>; 4],
}

impl SongLevels {
    /// Hears the whole song.
    pub fn of(song: &SoundFile, attack: f64, release: f64) -> SongLevels {
        let hop = (song.rate() / 100.0).round().max(1.0) as usize;
        let step = hop as f64 / song.rate();
        let mut analysis = Levels::new(song.rate());
        let (mut sharp, mut hits) = (vec![], [const { vec![] }; 4]);
        for (k, sound) in song.mono().chunks_exact(hop).enumerate() {
            let before = analysis.hits();
            // (no attack, no release)
            analysis.push(sound, 0.0, 0.0);
            sharp.push(analysis.bands());
            for (band, hits) in hits.iter_mut().enumerate() {
                if analysis.hits()[band] > before[band] {
                    hits.push((k + 1) as f64 * step);
                }
            }
        }
        SongLevels { step, levels: vec![], sharp, attack, release, hits }.smoothed(attack, release)
    }

    /// With another attack and release (seconds), as the live sound input's levels have them.
    pub fn smoothed(self, attack: f64, release: f64) -> SongLevels {
        let share = |seconds: f64| (1.0 - (-self.step / seconds.max(1e-4)).exp()) as f32;
        let (up, down) = (share(attack), share(release));
        let mut now = [0.0f32; 4];
        let mut follow = |sharp: &[f32; 4]| {
            for (level, sharp) in now.iter_mut().zip(sharp) {
                *level += (sharp - *level) * if *sharp > *level { up } else { down };
            }
            now
        };
        let levels = self.sharp.iter().map(&mut follow).collect();
        SongLevels { levels, attack, release, ..self }
    }

    pub fn is_smoothed(&self, attack: f64, release: f64) -> bool {
        (self.attack, self.release) == (attack, release)
    }

    /// The levels at `at` seconds of the song.
    pub fn at(&self, at: f64) -> [f32; 4] {
        let k = (at / self.step).floor();
        if k < 0.0 { [0.0; 4] } else { self.levels.get(k as usize).copied().unwrap_or_default() }
    }

    /// Per band how often it hit up to `at` seconds of the song, and how many seconds ago last.
    pub fn hits(&self, at: f64) -> [(i64, f64); 4] {
        std::array::from_fn(|band| {
            let hits = &self.hits[band];
            let count = hits.partition_point(|hit| *hit <= at);
            (count as i64, count.checked_sub(1).map_or(f64::MAX, |last| at - hits[last]))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of silence, then half a second of bass every second.
    fn song() -> SoundFile {
        let rate = 48000.0;
        let sample = |i: usize| {
            let t = i as f64 / rate;
            if t >= 1.0 && t.fract() < 0.5 { 0.5 * (std::f64::consts::TAU * 80.0 * t).sin() as f32 } else { 0.0 }
        };
        SoundFile::new(rate, 1, (0..4 * 48000).map(sample).collect())
    }

    #[test]
    fn heard_anywhere_the_same() {
        let levels = SongLevels::of(&song(), 0.01, 0.1);
        assert!(levels.at(0.5)[0] < 0.01 && levels.at(1.4)[0] > 0.9 && levels.at(1.95)[0] < 0.1, "{:?}", [0.5, 1.4, 1.95].map(|at| levels.at(at)[0]));
        assert_eq!([0.5, 1.4, 2.4, 3.9].map(|at| levels.hits(at)[0].0), [0, 1, 2, 3], "one hit a second");
        assert!((levels.hits(2.4)[0].1 - 0.4).abs() < 0.05, "{:?}", levels.hits(2.4));
        assert_eq!((levels.at(-1.0), levels.at(99.0)), ([0.0; 4], [0.0; 4]));
    }

    #[test]
    fn attack_and_release_as_live() {
        let song = song();
        let mut live = Levels::new(48000.0);
        live.push(&song.mono()[..48000 + 9600], 0.05, 0.5);
        let ahead = SongLevels::of(&song, 0.01, 0.1).smoothed(0.05, 0.5);
        assert!(ahead.is_smoothed(0.05, 0.5));
        let (live, ahead) = (live.bands()[0], ahead.at(1.195)[0]);
        assert!((live - ahead).abs() < 0.001 && live > 0.5, "{live} {ahead}");
    }
}
