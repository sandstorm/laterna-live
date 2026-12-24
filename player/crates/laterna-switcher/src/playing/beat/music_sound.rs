//! `MusicSound`: what the music player plays, as samples for those who listen to an input: the scenes' analysers.

use laterna_show_types::time::ShowSeconds;
use std::sync::Arc;
use std::time::Instant;

use laterna_base_media::audio::SoundFile;

use super::MusicBeat;
use crate::playing::music::MusicRun;
use crate::playing::ShowTime;

/// More than this (seconds) is not caught up with: the thread stood still, or the show clock jumped.
const LONGEST: f64 = 0.2;

/// Goes through the music as time passes.
pub struct MusicSound {
    music: MusicBeat,
    rate: f64,
    time: ShowTime,
    /// the show clock's second up to which it was read
    read: Option<ShowSeconds>,
}

impl MusicSound {
    /// `rate`: the samples a second it gives.
    pub fn new(music: MusicBeat, rate: f64) -> MusicSound {
        MusicSound { music, rate, time: ShowTime::new(Instant::now()), read: None }
    }

    /// The samples since the last call: the song as it is in the file, whatever the volume, faded as it fades; silence while
    /// nothing plays.
    pub fn next(&mut self) -> Vec<f32> {
        let Some((tick, at)) = self.music.clock.last_tick() else { return vec![] };
        let now = self.time.at(Instant::now(), tick, at);
        self.up_to(now)
    }

    fn up_to(&mut self, now: ShowSeconds) -> Vec<f32> {
        let from = self.read.filter(|read| (now - LONGEST..=now + LONGEST).contains(read)).unwrap_or(now);
        let count = ((now - from) * self.rate).max(0.0) as usize;
        self.read = Some(from + count as f64 / self.rate);
        let mut samples = vec![0.0; count];
        for run in &self.music.music.get().runs {
            if let Some(sound) = self.music.songs.music(&run.file).and_then(|file| file.sound) {
                self.add(&mut samples, from, run, &sound);
            }
        }
        samples
    }

    /// `run` as it sounds from the show clock's second `from` on.
    fn add(&self, samples: &mut [f32], from: ShowSeconds, run: &MusicRun, sound: &Arc<SoundFile>) {
        let level = run.level(from);
        for (k, sample) in samples.iter_mut().enumerate() {
            let at = from + k as f64 / self.rate;
            if run.begins() <= at && at < run.end() {
                *sample += level * mono_at(sound, at - run.origin);
            }
        }
    }
}

/// The song `at` seconds: its left and right together (a third channel, a click, is not music), between two samples what lies
/// between them.
fn mono_at(sound: &SoundFile, at: f64) -> f32 {
    let place = at * sound.rate();
    let (frame, part) = (place.floor(), place.fract() as f32);
    let sides = sound.channels().min(2);
    let of = |frame: usize| {
        let start = frame * sound.channels();
        sound.samples().get(start..start + sides).map_or(0.0, |sides_now| sides_now.iter().sum::<f32>() / sides as f32)
    };
    let frame = frame.max(0.0) as usize;
    of(frame) * (1.0 - part) + of(frame + 1) * part
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playing::beat::{Beat, Settings};
    use crate::playing::music::PlayingMusic;
    use crate::playing::songs::{SongLevels, SongPlace, Songs};
    use laterna_core::api::command::{BeatCommand, TempoScale};
    use laterna_core::api::song_view::{SongFacts, SongFileState, SongOwner, SongTempo};
    use laterna_core::show::published::Published;
    use laterna_core::show::state::{MusicSongId, SoundSettings};

    /// A song of ten seconds at 120 bpm plays from the show clock's second 0 on.
    fn playing() -> (MusicBeat, Published<PlayingMusic>) {
        let songs = Arc::new(Songs::default());
        songs.set_files([(SongOwner::Music, SongPlace::beside("/music/a.wav".into()).into_iter().collect())]);
        let key = (SongOwner::Music, "a.wav".to_string());
        // (left 0.5, right 0, and a click)
        let sound = Arc::new(SoundFile::new(8000.0, 3, [0.5, 0.0, 1.0].repeat(80000)));
        let was = songs.files()[&key].clone();
        songs.change(&key, &was, |file| {
            file.levels = Some(Arc::new(SongLevels::of(&sound, 0.01, 0.2)));
            file.state = SongFileState::Ready(SongFacts { seconds: 10.0, channels: 3, tempo: SongTempo::Found { bpm: 120.0, first: 0.0 }, loudness: None, peaks: Arc::default() });
            file.sound = Some(sound.clone());
        });
        let live = Published::new(PlayingMusic { runs: vec![run(1, ShowSeconds(0.0))], soon: vec![] });
        (MusicBeat { clock: Default::default(), music: live.reader(), songs }, live)
    }

    fn run(song: u32, origin: ShowSeconds) -> MusicRun {
        MusicRun { song: MusicSongId(song), file: "a.wav".into(), origin, from: 0.0, seconds: 10.0, fades_in: false, leaves: None }
    }

    #[test]
    fn the_song_as_samples() {
        let mut sound = MusicSound::new(playing().0, 48000.0);
        assert!(sound.up_to(ShowSeconds(1.0)).is_empty(), "from here on");
        let block = sound.up_to(ShowSeconds(1.005));
        assert!(block.len().abs_diff(240) <= 1 && block.iter().all(|sample| (sample - 0.25).abs() < 1e-6), "both sides, no click");
        let total: usize = (2..=20).map(|k| sound.up_to(ShowSeconds(1.0 + 0.005 * k as f64)).len()).sum();
        assert!((total + block.len()).abs_diff(4800) <= 1, "none left out");
        assert!(sound.up_to(ShowSeconds(5.0)).is_empty(), "not caught up with");
        sound.up_to(ShowSeconds(9.9));
        let end = sound.up_to(ShowSeconds(10.05));
        assert!(end[0] > 0.2 && end[end.len() - 1] == 0.0, "silent when it is over");
    }

    /// The song's tempo until it is set by hand; its levels go on. The next song has its own again.
    #[test]
    fn the_tempo_by_hand_over_a_song() {
        let (music, live) = playing();
        let beat = Beat::with_music(Settings::default(), music.clone());
        let page = || (beat.page().bpm.unwrap().round(), beat.page().from_song, beat.page().auto);
        assert_eq!(page(), (120.0, true, true));
        beat.command(BeatCommand::Tap);
        assert_eq!(page(), (120.0, true, true), "one tap is no tempo");
        beat.command(BeatCommand::Scale { scale: TempoScale::Half });
        assert_eq!(page(), (60.0, false, false));
        beat.command(BeatCommand::Bpm { bpm: 97.0 });
        assert_eq!(page(), (97.0, false, false));
        assert_eq!(beat.now().levels, music.songs.music_now(&run(1, ShowSeconds(0.0)), 0.0, 0.01, 0.25).unwrap().levels);
        beat.command(BeatCommand::AutoTempo { on: true });
        assert_eq!(page(), (120.0, true, true));
        beat.command(BeatCommand::Bpm { bpm: 97.0 });
        live.set(Arc::new(PlayingMusic { runs: vec![run(2, ShowSeconds(0.0))], soon: vec![] }));
        assert_eq!(page(), (120.0, true, true), "another song");
    }

    /// A device that is chosen is what counts, also while music plays.
    #[test]
    fn a_device_instead_of_the_song() {
        let input = |name: &str| Settings::default().with(&SoundSettings { input: Some(name.into()), ..Default::default() });
        assert_eq!(Beat::with_music(input("Mic"), playing().0).now().beat, None);
        assert_eq!(Beat::with_music(input(Settings::MUSIC_PLAYER), playing().0).now().bpm, 120.0);
    }
}
