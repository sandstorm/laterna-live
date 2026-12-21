//! `Timeline`: the songs and tracks as one value, and its JSON (`timeline.json` in the scene's folder).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::clip::Clip;
use super::song::Song;
use super::track::{Track, TrackTarget};

/// The format's version, written into every file; a file of another version is not read.
const VERSION: u32 = 1;

/// Songs one after the other, and the tracks. Control surfaces edit it as a whole.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Timeline {
    version: u32,
    #[serde(default)]
    pub songs: Vec<Song>,
    #[serde(default)]
    pub tracks: Vec<Track>,
}

impl Default for Timeline {
    fn default() -> Timeline {
        Timeline { version: VERSION, songs: vec![], tracks: vec![] }
    }
}

impl Timeline {
    /// From its JSON, only what makes sense (`cleaned`). An error: another version, or not a timeline.
    pub fn from_json(json: &Value) -> Result<Timeline, String> {
        let version = json.get("version").and_then(Value::as_u64);
        if version != Some(VERSION as u64) {
            return Err(format!("version {}: this program reads version {}", version.map_or("none".to_string(), |v| v.to_string()), VERSION));
        }
        Timeline::deserialize(json).map(Timeline::cleaned).map_err(|e| e.to_string())
    }

    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }

    /// The track of `target` (None: nothing on it).
    pub fn track(&self, target: &TrackTarget) -> Option<&Track> {
        self.tracks.iter().find(|track| track.target == *target)
    }

    /// The song that plays at `time`.
    pub fn song_at(&self, time: f64) -> Option<&Song> {
        self.songs.iter().find(|song| song.file_time(time).is_some())
    }

    /// The beat in the song at `time`, and the tempo there (None: no song plays).
    pub fn beat_at(&self, time: f64) -> Option<(f64, f64)> {
        let song = self.song_at(time)?;
        let at = song.file_time(time)?;
        Some((song.grid.beat(at), song.grid.bpm_at(at)))
    }

    /// Only what makes sense: songs and clips by time that do not overlap, one track per target, every number once (of
    /// two clips with the same one the later in the file is left out).
    pub fn cleaned(self) -> Timeline {
        let mut songs: Vec<Song> = self.songs.into_iter().filter_map(Song::cleaned).collect();
        songs.sort_by(|a, b| a.start.total_cmp(&b.start));
        let starts: Vec<f64> = songs.iter().skip(1).map(|song| song.start).collect();
        for (song, next) in songs.iter_mut().zip(starts) {
            song.length = song.length.min(next - song.start);
        }
        let mut song_ids = BTreeSet::new();
        let songs = songs.into_iter().filter_map(Song::cleaned).filter(|song| song_ids.insert(song.id)).collect();
        let (mut targets, mut clip_ids) = (BTreeSet::new(), BTreeSet::new());
        let mut once = |clip: &Clip| clip_ids.insert(clip.id);
        let tracks = self
            .tracks
            .into_iter()
            .filter(|track| targets.insert(track.target.clone()))
            .map(|track| Track { clips: track.clips.into_iter().filter(&mut once).collect(), ..track }.cleaned())
            .collect();
        Timeline { version: VERSION, songs, tracks }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn show() -> Value {
        json!({"version": 1,
            "songs": [
                {"id": 1, "file": "ready.wav", "start": 6.0, "from": 2.0, "length": 90.0, "grid": {"bpm": 120.0, "first": 3.0, "pins": []}, "parts": [{"at": 3.0, "name": "Intro", "locked": true}]},
                {"id": 2, "file": "slow.wav", "start": 100.0, "from": 0.0, "length": 60.0, "grid": {"bpm": 60.0, "first": 0.0, "pins": []}, "parts": []},
            ],
            "tracks": [
                {"target": {"me": "STAGE"}, "clips": [{"id": 1, "start": 0.0, "length": 8.0, "scene": "led/a", "preset": 2, "fade": 0.0}]},
                {"target": {"me": "STAGE", "dsk": 0}, "clips": [{"id": 2, "start": 1.0, "length": 2.0, "scene": "lt/a", "fade": 0.5, "values": {"text": "Neos"}}]},
            ]})
    }

    #[test]
    fn json_both_ways() {
        let timeline = Timeline::from_json(&show()).unwrap();
        assert_eq!(timeline.to_json(), show());
        assert!(Timeline::from_json(&json!({"version": 2})).unwrap_err().starts_with("version 2:"));
        assert!(Timeline::from_json(&json!({"version": 1, "tracks": [{"clips": []}]})).is_err(), "a track without a target");
    }

    #[test]
    fn at_a_moment() {
        let timeline = Timeline::from_json(&show()).unwrap();
        let target = |dsk: Option<u8>| TrackTarget { me: "STAGE".into(), dsk: dsk.map(crate::api::command::DskId) };
        let scene = |dsk, time| timeline.track(&target(dsk)).and_then(|track| track.at(time)).map(|shown| shown.clip.scene.as_str());
        assert_eq!([scene(None, 2.0), scene(Some(0), 2.0), scene(Some(1), 2.0), scene(None, 1e6)], [Some("led/a"), Some("lt/a"), None, None]);
        // the first song begins 2 s into its file, its first bar is at 3 s there
        assert_eq!([0.0, 7.0, 8.0, 98.0, 103.0].map(|time| timeline.beat_at(time)), [None, Some((0.0, 120.0)), Some((2.0, 120.0)), None, Some((3.0, 60.0))]);
    }

    #[test]
    fn cleaned() {
        let mut v = show();
        v["songs"][0]["length"] = json!(500.0);
        v["tracks"].as_array_mut().unwrap().push(json!({"target": {"me": "STAGE"}, "clips": []}));
        v["tracks"][1]["clips"].as_array_mut().unwrap().push(json!({"id": 1, "start": 9.0, "length": 1.0, "scene": "lt/a"}));
        let timeline = Timeline::from_json(&v).unwrap();
        assert_eq!(timeline.songs[0].length, 94.0, "until the next song");
        assert_eq!((timeline.tracks.len(), timeline.tracks[1].clips.len()), (2, 1), "one track per target, every number once");
    }
}
