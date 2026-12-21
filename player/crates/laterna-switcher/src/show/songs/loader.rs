//! Reads the songs, one after the other, on a thread of its own: the ones that may be played soon first. Only those stay in
//! memory (a song takes about 100 MB): of every timeline the song at its position and the one after it, of the music player
//! what it plays and the next one.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_algo_audio_beat::Net;
use laterna_base_media::audio::{Loudness, SoundFile};
use laterna_core::api::song_view::{SongFacts, SongFileState, SongLoudness, SongOwner, SongTempo, PEAKS_PER_SECOND};

use crate::show::Show;
use super::levels::SongLevels;
use super::songs::{SongFile, SongKey};

/// Between two looks at what is to be done.
const IDLE: Duration = Duration::from_millis(100);
/// After a song that is not needed soon, it rests this many times as long as that one took: a folder of hundreds is read beside a
/// show that needs the computer.
const REST: u32 = 3;

pub(crate) struct Loader {
    show: Show,
    /// finds a song's beat; made for the first one
    net: Option<Net>,
}

impl Loader {
    pub(crate) fn new(show: Show) -> Loader {
        Loader { show, net: None }
    }

    pub(crate) fn run(&mut self, stop: &AtomicBool) {
        let mut rests_until = Instant::now();
        while !stop.load(Ordering::Relaxed) {
            let started = Instant::now();
            let ahead = started >= rests_until;
            let did = self.read_next(ahead);
            if did && ahead {
                rests_until = Instant::now() + started.elapsed() * REST;
            }
            if !did {
                std::thread::sleep(IDLE);
            }
        }
    }

    /// Does the most urgent thing; false: there was nothing to do.
    #[cfg(test)]
    pub(crate) fn step(&mut self) -> bool {
        self.read_next(true)
    }

    /// ... `ahead`: also songs that are not needed soon.
    fn read_next(&mut self, ahead: bool) -> bool {
        self.smooth();
        let wanted = self.wanted();
        self.let_go(&wanted);
        let files = self.show.songs.files();
        let missing = wanted.iter().filter_map(|key| files.get_key_value(key)).find(|(_, file)| file.sound.is_none() && !file.failed());
        let Some((key, file)) = missing.or_else(|| files.iter().find(|(_, file)| ahead && file.state == SongFileState::Waiting)) else { return false };
        self.read(key, file, wanted.contains(key));
        true
    }

    /// Reads one; `keep`: its samples stay in memory. Heard and measured only the first time.
    fn read(&mut self, key: &SongKey, file: &SongFile, keep: bool) {
        let songs = self.show.songs.clone();
        let sound = match SoundFile::read(&file.path) {
            Ok(sound) => Arc::new(sound),
            Err(e) => {
                log::warn!("song {}: {}", file.path.display(), e);
                return songs.change(key, file, |file| file.state = SongFileState::Failed(e));
            }
        };
        // (it can play before the rest is known)
        songs.change(key, file, |file| file.sound = keep.then(|| sound.clone()));
        if file.state != SongFileState::Waiting {
            return;
        }
        let loudness = Loudness::of(&sound).map(|Loudness { integrated, peak }| SongLoudness { integrated, peak });
        let facts = SongFacts { seconds: sound.seconds(), channels: sound.channels(), tempo: SongTempo::Looking, loudness, peaks: Arc::new(sound.peaks(PEAKS_PER_SECOND)) };
        let (attack, release) = self.smoothing();
        let levels = Arc::new(SongLevels::of(&sound, attack, release));
        songs.change(key, file, |file| (file.levels, file.state) = (Some(levels), SongFileState::Ready(facts.clone())));
        let tempo = self.tempo(&sound);
        songs.change(key, file, |file| file.state = SongFileState::Ready(SongFacts { tempo, ..facts }));
    }

    fn tempo(&mut self, sound: &SoundFile) -> SongTempo {
        if self.net.is_none() {
            self.net = Net::new().map_err(|e| log::warn!("{}", e)).ok();
        }
        let found = self.net.as_ref().and_then(|net| net.whole_song(&sound.mono(), sound.rate()));
        found.map_or(SongTempo::None, |beat| SongTempo::Found { bpm: beat.bpm, first: beat.first })
    }

    /// The songs that may be played soon, the most urgent first.
    fn wanted(&self) -> Vec<SongKey> {
        let now = self.show.timelines.tick().seconds();
        let timelines = self.show.timelines.all();
        let soon = timelines.iter().flat_map(|(scene, live)| {
            let position = live.transport.position(now);
            live.timeline.songs.iter().filter(move |song| song.end() > position).take(2).map(|song| (SongOwner::Timeline(scene.clone()), song.file.clone()))
        });
        self.show.music.now().soon.iter().map(|file| (SongOwner::Music, file.clone())).chain(soon).collect()
    }

    fn let_go(&self, wanted: &[SongKey]) {
        for (key, file) in self.show.songs.files().iter().filter(|(key, file)| file.sound.is_some() && !wanted.contains(*key)) {
            self.show.songs.change(key, file, |file| file.sound = None);
        }
    }

    /// The show's attack and release, seconds.
    fn smoothing(&self) -> (f64, f64) {
        let settings = self.show.beat.settings();
        (settings.attack, settings.release)
    }

    /// The levels with the show's attack and release, when those changed.
    fn smooth(&self) {
        let (attack, release) = self.smoothing();
        for (key, file) in self.show.songs.files().iter() {
            if let Some(levels) = file.levels.as_ref().filter(|levels| !levels.is_smoothed(attack, release)) {
                let levels = Arc::new(SongLevels::clone(levels).smoothed(attack, release));
                self.show.songs.change(key, file, |file| file.levels = Some(levels));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use laterna_core::api::command::SceneId;
    use laterna_core::show::timeline::Timeline;
    use serde_json::json;

    use crate::show::songs::SongPlace;
    use crate::show::timelines::{LiveTimeline, Transport};
    use crate::testing::timeline_show;
    use super::*;

    #[test]
    fn reads_them_and_keeps_the_ones_played_soon() {
        let testdata = Path::new(env!("CARGO_MANIFEST_DIR")).join("../laterna-base-media/src/audio/testdata");
        let files: Vec<PathBuf> = ["tone.flac", "tone.m4a", "tone.mp3", "none.wav"].iter().map(|name| testdata.join(name)).collect();
        let show = timeline_show();
        let scene = SceneId::from("video/02-timeline");
        show.songs.set_files([(SongOwner::Timeline(scene.clone()), files.into_iter().filter_map(SongPlace::beside).collect())]);
        let song = |id: u32, file: &str| json!({"id": id, "file": file, "start": 10 * id, "length": 0.5, "grid": {"bpm": 120.0, "first": 0.0}});
        let timeline = Arc::new(Timeline::from_json(&json!({"version": 1, "songs": [song(1, "tone.mp3"), song(2, "tone.m4a"), song(3, "tone.flac")]})).unwrap());
        let at = |position: f64| show.timelines.set([(scene.clone(), LiveTimeline { timeline: timeline.clone(), transport: Transport::Stopped(position) })].into());
        let mut loader = Loader::new(show.clone());
        let mut in_memory = |position: f64| {
            at(position);
            while loader.step() {}
            let kept = show.songs.files().iter().filter(|(_, file)| file.sound.is_some()).map(|((_, name), _)| name.clone()).collect::<Vec<_>>();
            kept
        };
        assert_eq!(in_memory(0.0), ["tone.m4a", "tone.mp3"], "the first two");
        assert_eq!(in_memory(10.6), ["tone.flac", "tone.m4a"], "the first is over");
        for view in show.songs.view() {
            match (view.file.as_str(), view.state) {
                ("none.wav", state) => assert!(matches!(state, SongFileState::Failed(_))),
                (file, SongFileState::Ready(facts)) => {
                    assert!((facts.seconds - 0.5).abs() < 0.1 && facts.channels == 2 && facts.tempo == SongTempo::None, "{file}: {facts:?}");
                    assert!(facts.loudness.is_some_and(|loudness| loudness.peak > -4.0), "{file}: {:?}", facts.loudness);
                    assert!(facts.peaks[2] < 20 && facts.peaks[18] > 180, "{file}: silent, then the tone");
                }
                (file, state) => panic!("{file}: {state:?}"),
            }
        }
    }
}
