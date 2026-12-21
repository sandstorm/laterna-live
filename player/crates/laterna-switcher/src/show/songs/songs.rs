//! `Songs`: the sound files beside the show's timelines, and what is known of each. The loader alone reads files; the
//! rest of the show looks at them without waiting.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use arc_swap::ArcSwap;
use laterna_base_media::audio::SoundFile;
use laterna_core::api::command::SceneId;
use laterna_core::api::song_view::{SongFileState, SongFileView};
use laterna_core::show::timeline::Song;
use parking_lot::Mutex;

use crate::show::beat::Now;
use crate::show::timelines::LiveTimeline;
use super::levels::SongLevels;

/// A timeline and the name of a sound file beside it.
pub(crate) type SongKey = (SceneId, String);

/// A sound file a timeline can use: its name there, and where it is (None: not found).
pub struct SongPlace {
    pub name: String,
    pub path: Option<PathBuf>,
}

impl SongPlace {
    /// A file in the timeline's folder.
    pub fn beside(path: PathBuf) -> Option<SongPlace> {
        Some(SongPlace { name: path.file_name()?.to_string_lossy().into_owned(), path: Some(path) })
    }
}

/// A sound file and what is known of it.
#[derive(Clone)]
pub(crate) struct SongFile {
    /// (empty: it was not found)
    pub(crate) path: PathBuf,
    /// when it was written: another one is another song
    stamp: Option<SystemTime>,
    pub(crate) state: SongFileState,
    /// None: not heard yet
    pub(crate) levels: Option<Arc<SongLevels>>,
    /// while it may be played soon
    pub(crate) sound: Option<Arc<SoundFile>>,
}

type Files = BTreeMap<SongKey, SongFile>;

#[derive(Default)]
pub struct Songs {
    files: ArcSwap<Files>,
    /// held while they change (readers do not wait for it)
    changing: Mutex<()>,
}

impl Songs {
    /// The sound files each timeline can use; what is known of the ones that stayed as they were is kept.
    pub fn set_files(&self, timelines: impl IntoIterator<Item = (SceneId, Vec<SongPlace>)>) {
        let _changing = self.changing.lock();
        let before = self.files.load();
        let mut files = Files::new();
        for (scene, places) in timelines {
            for SongPlace { name, path } in places {
                let state = if path.is_some() { SongFileState::Waiting } else { SongFileState::Failed("not found".into()) };
                let path = path.unwrap_or_default();
                let stamp = path.metadata().and_then(|data| data.modified()).ok();
                let key = (scene.clone(), name);
                let known = before.get(&key).filter(|file| file.path == path && file.stamp == stamp).cloned();
                files.insert(key, known.unwrap_or(SongFile { path, stamp, state, levels: None, sound: None }));
            }
        }
        self.files.store(Arc::new(files));
    }

    /// Every file, by timeline and name.
    pub fn view(&self) -> Vec<SongFileView> {
        self.files.load().iter().map(|((scene, file), song)| SongFileView { scene: scene.clone(), file: file.clone(), state: song.state.clone() }).collect()
    }

    pub(crate) fn files(&self) -> Arc<BTreeMap<SongKey, SongFile>> {
        self.files.load_full()
    }

    /// The song's samples, if they are in memory now.
    pub fn sound(&self, timeline: &SceneId, song: &Song) -> Option<Arc<SoundFile>> {
        self.files.load().get(&(timeline.clone(), song.file.clone()))?.sound.clone()
    }

    /// Changes what is known of the file `key`, unless it is another one than `path` by now.
    pub(crate) fn change(&self, key: &SongKey, was: &SongFile, change: impl FnOnce(&mut SongFile)) {
        let _changing = self.changing.lock();
        let mut files = (**self.files.load()).clone();
        if let Some(file) = files.get_mut(key).filter(|file| file.path == was.path && file.stamp == was.stamp) {
            change(file);
            self.files.store(Arc::new(files));
        }
    }

    /// The beat and the sound in the timeline `scene` at `position`, from the song there (None: there is none). A song not
    /// heard yet has its beat, and is silent.
    pub fn now(&self, scene: &SceneId, live: &LiveTimeline, position: f64, attack: f64, release: f64) -> Option<Now> {
        let song = live.timeline.song_at(position)?;
        let at = song.file_time(position)?;
        let files = self.files.load();
        let levels = files.get(&(scene.clone(), song.file.clone())).and_then(|file| file.levels.as_ref());
        Some(Now {
            beat: Some(song.grid.beat(at)),
            bpm: song.grid.bpm_at(at),
            levels: levels.map_or([0.0; 4], |levels| levels.at(at)),
            hits: levels.map_or([(0, f64::MAX); 4], |levels| levels.hits(at)),
            attack,
            release,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::show::timeline::Timeline;
    use serde_json::json;

    use crate::show::timelines::Transport;

    #[test]
    fn the_beat_at_a_position() {
        let timeline = Timeline::from_json(&json!({"version": 1, "songs": [
            {"id": 1, "file": "a.wav", "start": 10.0, "from": 2.0, "length": 20.0, "grid": {"bpm": 120.0, "first": 3.0}}]}))
        .unwrap();
        let live = LiveTimeline { timeline: Arc::new(timeline), transport: Transport::Stopped(0.0) };
        let (songs, scene) = (Songs::default(), SceneId::from("g/show"));
        let now = |songs: &Songs, position| songs.now(&scene, &live, position, 0.01, 0.2);
        assert!(now(&songs, 9.0).is_none() && now(&songs, 30.0).is_none());
        let at = now(&songs, 13.0).unwrap();
        assert_eq!((at.beat, at.bpm, at.levels, at.attack), (Some(4.0), 120.0, [0.0; 4], 0.01), "13 s: 5 s into the file, 2 s after its first bar");
        // once it was heard
        songs.set_files([(scene.clone(), SongPlace::beside("/g/show/a.wav".into()).into_iter().collect())]);
        let key = (scene.clone(), "a.wav".to_string());
        let sound = SoundFile::new(8000.0, 1, (0..80000).map(|i| if i >= 32000 { (i as f32 * 0.06).sin() } else { 0.0 }).collect());
        let file = songs.files()[&key].clone();
        songs.change(&key, &file, |file| file.levels = Some(Arc::new(SongLevels::of(&sound, 0.01, 0.2))));
        assert_eq!(now(&songs, 11.0).unwrap().levels[3], 0.0, "3 s into the file: silent");
        assert!(now(&songs, 13.0).unwrap().levels[3] > 0.9);
        assert_eq!(now(&songs, 13.0).unwrap().hits, now(&songs, 13.0).unwrap().hits, "the same every time");
    }

    #[test]
    fn another_file_is_another_song() {
        let folder = std::env::temp_dir().join(format!("laterna-songs-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("a.wav");
        std::fs::write(&path, "1").unwrap();
        let (songs, scene) = (Songs::default(), SceneId::from("g/show"));
        let set = |songs: &Songs| songs.set_files([(scene.clone(), SongPlace::beside(path.clone()).into_iter().collect())]);
        set(&songs);
        let key = (scene.clone(), "a.wav".to_string());
        let first = songs.files()[&key].clone();
        songs.change(&key, &first, |file| file.state = SongFileState::Failed("no sound".into()));
        set(&songs);
        assert_eq!(songs.view()[0].state, SongFileState::Failed("no sound".into()), "kept");
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(SystemTime::UNIX_EPOCH).unwrap();
        set(&songs);
        assert_eq!(songs.view()[0].state, SongFileState::Waiting);
        songs.change(&key, &first, |file| file.state = SongFileState::Failed("late".into()));
        assert_eq!(songs.view()[0].state, SongFileState::Waiting, "what was found out about the one before");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
