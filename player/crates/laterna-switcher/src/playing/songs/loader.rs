//! Reads the songs, one after the other, on a thread of its own: the ones that may be played soon first, those of a timeline that
//! plays before all. Only those stay in memory (a song takes about 100 MB): of every timeline that plays, is on an ME's program or
//! preview or open in an editor the song at its position and the one after it, of the music player what it plays and the next one. A song is read in one step and heard and measured in two
//! more: between them, a song wanted now goes first.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_algo_audio_beat::Net;
use laterna_base_media::audio::{Loudness, SoundFile};
use laterna_core::api::song_view::{SongFacts, SongFileState, SongLoudness, SongOwner, SongTempo, PEAKS_PER_SECOND};

use crate::playing::Playing;
use super::levels::SongLevels;
use super::songs::{SongFile, SongKey};

/// Between two looks at what is to be done.
const IDLE: Duration = Duration::from_millis(100);
/// A wanted song that could not be read is tried again after this long (a disk mounted later, a network folder back).
const TRY_AGAIN: Duration = Duration::from_secs(5);
/// After a song that is not needed soon, it rests this many times as long as that one took: a folder of hundreds is read beside a
/// show that needs the computer.
const REST: u32 = 3;

pub(crate) struct Loader {
    show: Playing,
    /// finds a song's beat; made for the first one
    net: Option<Net>,
    /// the song read last, while it is heard and measured
    measuring: Option<Measuring>,
    /// when each song that could not be read was tried last
    failed_at: BTreeMap<SongKey, Instant>,
    try_again: Duration,
}

/// A song read, and what is still to be known of it.
struct Measuring {
    key: SongKey,
    file: SongFile,
    sound: Arc<SoundFile>,
    /// its levels are known, its tempo is next
    heard: bool,
}

impl Loader {
    pub(crate) fn new(show: Playing) -> Loader {
        Loader { show, net: None, measuring: None, failed_at: BTreeMap::new(), try_again: TRY_AGAIN }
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

    /// ... `ahead`: also songs that are not needed soon. The most urgent first: a wanted song not in memory, then the song being
    /// measured, then a wanted song not measured yet, then (`ahead`) any.
    fn read_next(&mut self, ahead: bool) -> bool {
        self.smooth();
        let wanted = self.wanted();
        self.let_go(&wanted);
        let files = self.show.songs.files();
        let in_wanted = || wanted.iter().filter_map(|key| files.get_key_value(key));
        if let Some((key, file)) = in_wanted().find(|(key, file)| file.sound.is_none() && (!file.failed() || self.may_try_again(key, file))) {
            self.read(key, file, true);
            return true;
        }
        if let Some(measuring) = self.measuring.take() {
            self.measure(measuring);
            return true;
        }
        let unmeasured = |file: &SongFile| file.state == SongFileState::Waiting;
        if let Some((key, file)) = in_wanted().find(|(_, file)| unmeasured(file) && file.sound.is_some()) {
            self.measuring = file.sound.clone().map(|sound| Measuring { key: key.clone(), file: file.clone(), sound, heard: false });
            return true;
        }
        let Some((key, file)) = files.iter().find(|(_, file)| ahead && unmeasured(file)) else { return false };
        self.read(key, file, false);
        true
    }

    /// Reads one; `keep`: its samples stay in memory. One not measured yet is measured next.
    fn read(&mut self, key: &SongKey, file: &SongFile, keep: bool) {
        let songs = self.show.songs.clone();
        let sound = match SoundFile::read(&file.path) {
            Ok(sound) => Arc::new(sound),
            Err(e) => {
                if self.failed_at.insert(key.clone(), Instant::now()).is_none() {
                    log::warn!("song {}: {}", file.path.display(), e);
                }
                return songs.change(key, file, |file| file.state = SongFileState::Failed(e));
            }
        };
        if self.failed_at.remove(key).is_some() {
            log::info!("song {}: read", file.path.display());
        }
        let measured = file.facts().is_some();
        // (it can play before the rest is known)
        songs.change(key, file, |file| {
            file.sound = keep.then(|| sound.clone());
            if !measured {
                file.state = SongFileState::Waiting;
            }
        });
        if !measured {
            self.measuring = Some(Measuring { key: key.clone(), file: file.clone(), sound, heard: false });
        }
    }

    /// A song that could not be read, tried again: one that was found, and not just now.
    fn may_try_again(&self, key: &SongKey, file: &SongFile) -> bool {
        let found = !file.path.as_os_str().is_empty();
        found && self.failed_at.get(key).is_none_or(|at| at.elapsed() >= self.try_again)
    }

    /// The next part of what is to be known of a song read: its levels, loudness and peaks, then its tempo.
    fn measure(&mut self, measuring: Measuring) {
        let Measuring { key, file, sound, heard } = measuring;
        let songs = self.show.songs.clone();
        let facts = || {
            let loudness = Loudness::of(&sound).map(|Loudness { integrated, peak }| SongLoudness { integrated, peak });
            SongFacts { seconds: sound.seconds(), channels: sound.channels(), tempo: SongTempo::Looking, loudness, peaks: Arc::new(sound.peaks(PEAKS_PER_SECOND)) }
        };
        if !heard {
            let (attack, release) = self.smoothing();
            let levels = Arc::new(SongLevels::of(&sound, attack, release));
            let facts = facts();
            songs.change(&key, &file, |file| (file.levels, file.state) = (Some(levels), SongFileState::Ready(facts)));
            self.measuring = Some(Measuring { key, file, sound, heard: true });
            return;
        }
        let tempo = self.tempo(&sound);
        let Some(SongFileState::Ready(facts)) = songs.files().get(&key).map(|now| now.state.clone()) else { return };
        songs.change(&key, &file, |file| file.state = SongFileState::Ready(SongFacts { tempo, ..facts }));
    }

    fn tempo(&mut self, sound: &SoundFile) -> SongTempo {
        if self.net.is_none() {
            self.net = Net::new().map_err(|e| log::warn!("{}", e)).ok();
        }
        let found = self.net.as_ref().and_then(|net| net.whole_song(&sound.mono(), sound.rate()));
        found.map_or(SongTempo::None, |beat| SongTempo::Found { bpm: beat.bpm, first: beat.first })
    }

    /// The songs that may be played soon, the most urgent first: those of the timelines that play, the music player's, the
    /// others.
    fn wanted(&self) -> Vec<SongKey> {
        let now = self.show.timelines.tick().seconds();
        let (timelines, near) = (self.show.timelines.all(), self.show.timelines.near());
        let soon = |playing: bool| {
            let near = near.clone();
            let those = timelines.iter().filter(move |(scene, live)| live.transport.playing() == playing && (playing || near.contains(*scene)));
            those.flat_map(move |(scene, live)| {
                let position = live.transport.position(now);
                live.timeline.songs.iter().filter(move |song| song.end() > position).take(2).map(|song| (SongOwner::Timeline(scene.clone()), song.file.clone()))
            })
        };
        let music = self.show.music.get().soon.iter().map(|file| (SongOwner::Music, file.clone())).collect::<Vec<_>>();
        soon(true).chain(music).chain(soon(false)).collect()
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

    use laterna_show_types::ids::SceneId;
    use laterna_show_timeline::Timeline;
    use serde_json::json;

    use crate::playing::songs::SongPlace;
    use laterna_show_timeline::{PlayingTimeline, Transport};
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
        let at = |position: f64| show.timelines.set(Arc::new([(scene.clone(), PlayingTimeline { timeline: timeline.clone(), transport: Transport::Stopped(position) })].into()));
        show.timelines.set_near([scene.clone()].into());
        let mut loader = Loader::new(show.playing());
        let mut in_memory = |position: f64| {
            at(position);
            while loader.step() {}
            let kept = show.songs.files().iter().filter(|(_, file)| file.sound.is_some()).map(|((_, name), _)| name.clone()).collect::<Vec<_>>();
            kept
        };
        assert_eq!(in_memory(0.0), ["tone.m4a", "tone.mp3"], "the first two");
        assert_eq!(in_memory(10.6), ["tone.flac", "tone.m4a"], "the first is over");
        show.timelines.set_near([].into());
        assert!(in_memory(10.6).is_empty(), "off program, preview and the editor: none");
        let playing = Transport::play(10.6, show.timelines.tick().seconds(), 0.0);
        show.timelines.set(Arc::new([(scene.clone(), PlayingTimeline { timeline: timeline.clone(), transport: playing })].into()));
        while loader.step() {}
        assert_eq!(show.songs.files().values().filter(|file| file.sound.is_some()).count(), 2, "it plays");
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

    /// Reading a song nobody wants yet, it is heard and measured in parts: a song wanted meanwhile is read in between.
    #[test]
    fn a_song_wanted_now_goes_first() {
        let testdata = Path::new(env!("CARGO_MANIFEST_DIR")).join("../laterna-base-media/src/audio/testdata");
        let show = timeline_show();
        let scene = SceneId::from("video/02-timeline");
        let files = ["tone.flac", "tone.mp3"].iter().filter_map(|name| SongPlace::beside(testdata.join(name))).collect();
        show.songs.set_files([(SongOwner::Timeline(scene.clone()), files)]);
        let timeline = Arc::new(Timeline::from_json(&json!({"version": 1, "songs": [{"id": 1, "file": "tone.mp3", "start": 0, "length": 0.5, "grid": {"bpm": 120.0, "first": 0.0}}]})).unwrap());
        let at = |position: f64| show.timelines.set(Arc::new([(scene.clone(), PlayingTimeline { timeline: timeline.clone(), transport: Transport::Stopped(position) })].into()));
        let state = |name: &str| show.songs.files()[&(SongOwner::Timeline(scene.clone()), name.to_string())].clone();
        show.timelines.set_near([scene.clone()].into());
        let mut loader = Loader::new(show.playing());
        at(1.0);
        assert!(loader.step(), "the first song read, ahead");
        assert_eq!(state("tone.flac").state, SongFileState::Waiting, "not measured yet");
        at(0.0);
        assert!(loader.step());
        assert!(state("tone.mp3").sound.is_some(), "the wanted one is read before the other is measured");
        assert_eq!(state("tone.flac").state, SongFileState::Waiting);
        while loader.step() {}
        assert!(matches!(state("tone.flac").state, SongFileState::Ready(SongFacts { tempo: SongTempo::None, .. })));
        assert!(matches!(state("tone.mp3").state, SongFileState::Ready(_)));
    }

    /// A wanted song that could not be read is tried again (its disk may be back), not at once.
    #[test]
    fn a_song_that_could_not_be_read_is_tried_again() {
        let folder = std::env::temp_dir().join(format!("laterna-loader-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let show = timeline_show();
        let scene = SceneId::from("video/02-timeline");
        show.songs.set_files([(SongOwner::Timeline(scene.clone()), SongPlace::beside(folder.join("tone.flac")).into_iter().collect())]);
        let timeline = Arc::new(Timeline::from_json(&json!({"version": 1, "songs": [{"id": 1, "file": "tone.flac", "start": 0, "length": 0.5, "grid": {"bpm": 120.0, "first": 0.0}}]})).unwrap());
        show.timelines.set(Arc::new([(scene.clone(), PlayingTimeline { timeline, transport: Transport::Stopped(0.0) })].into()));
        show.timelines.set_near([scene.clone()].into());
        let state = || show.songs.files()[&(SongOwner::Timeline(scene.clone()), "tone.flac".to_string())].state.clone();
        let mut loader = Loader::new(show.playing());
        assert!(loader.step());
        assert!(matches!(state(), SongFileState::Failed(_)));
        assert!(!loader.step(), "not at once");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("../laterna-base-media/src/audio/testdata/tone.flac"), folder.join("tone.flac")).unwrap();
        loader.try_again = Duration::ZERO;
        while loader.step() {}
        assert!(matches!(state(), SongFileState::Ready(_)), "{:?}", state());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
