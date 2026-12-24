//! `Timeline`: the songs and tracks as one value, and its JSON (`timeline.json` in the scene's folder).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use laterna_source::Param;
use serde_json::Value;

use laterna_show_types::ids::{PresetSlot, SceneId};
use laterna_show_types::controls::{PRESETS, Preset};
use super::clip::{Clip, ClipLook};
use super::song::Song;
use super::track::{Track, TrackTarget};

/// The format's version, written into every file; a file of another version is not read, but of one before
/// (`OLDEST`). 2: dissolves (a file of 1 has none, a program for 1 would leave them out).
const VERSION: u32 = 2;
const OLDEST: u32 = 1;

/// A timeline's presets: per scene, by slot.
type Presets = BTreeMap<SceneId, BTreeMap<PresetSlot, Preset>>;

/// Songs one after the other, the tracks, and the presets its clips follow.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Timeline {
    version: u32,
    #[serde(default)]
    pub songs: Vec<Song>,
    #[serde(default)]
    pub tracks: Vec<Track>,
    /// per scene the timeline's own presets, by slot; the scene's (`SceneControls`) are others
    #[serde(default)]
    pub presets: Presets,
}

impl Default for Timeline {
    fn default() -> Timeline {
        Timeline { version: VERSION, songs: vec![], tracks: vec![], presets: BTreeMap::new() }
    }
}

impl Timeline {
    /// From its JSON, only what makes sense (`cleaned`). An error: another version, or not a timeline.
    pub fn from_json(json: &Value) -> Result<Timeline, String> {
        let version = json.get("version").and_then(Value::as_u64);
        if !version.is_some_and(|version| (OLDEST as u64..=VERSION as u64).contains(&version)) {
            return Err(format!("version {}: this program reads versions {} to {}", version.map_or("none".to_string(), |v| v.to_string()), OLDEST, VERSION));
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

    /// The preset `clip` follows (None: it has none, or the slot is empty).
    pub fn preset_of(&self, clip: &Clip) -> Option<&Preset> {
        self.presets.get(&clip.scene)?.get(&clip.preset?)
    }

    /// How the scene of `clip`, with the controls `params`, is set at `time`.
    pub fn look(&self, clip: &Clip, params: &[Param], time: f64) -> ClipLook {
        clip.look(params, self.preset_of(clip), time)
    }

    /// How the scene of `clip` is set at first, before its controls are known (its source loads).
    pub fn first_look(&self, clip: &Clip) -> ClipLook {
        clip.first_look(self.preset_of(clip))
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

    /// Only what makes sense (what a file may hold; edits are checked instead: `edited`): songs and clips by time that do not overlap, one track per target, every number once (of
    /// two clips with the same one the later in the file is left out).
    pub fn cleaned(self) -> Timeline {
        let (mut targets, mut clip_ids) = (BTreeSet::new(), BTreeSet::new());
        let mut once = |clip: &Clip| clip_ids.insert(clip.id);
        let tracks = self
            .tracks
            .into_iter()
            .filter(|track| targets.insert(track.target.clone()))
            .map(|track| Track { clips: track.clips.into_iter().filter(&mut once).collect(), ..track }.cleaned())
            .collect();
        Timeline { version: VERSION, songs: cleaned_songs(self.songs), tracks, presets: cleaned_presets(self.presets) }
    }
}

/// The songs by time: one that reaches into the next ends there, every number once.
pub(crate) fn cleaned_songs(songs: Vec<Song>) -> Vec<Song> {
    let mut songs: Vec<Song> = songs.into_iter().filter_map(Song::cleaned).collect();
    songs.sort_by(|a, b| a.start.total_cmp(&b.start));
    let starts: Vec<f64> = songs.iter().skip(1).map(|song| song.start).collect();
    for (song, next) in songs.iter_mut().zip(starts) {
        song.length = song.length.min(next - song.start);
    }
    let mut ids = BTreeSet::new();
    songs.into_iter().filter_map(Song::cleaned).filter(|song| ids.insert(song.id)).collect()
}

/// The presets in slots there are; no scene without one.
pub(crate) fn cleaned_presets(presets: Presets) -> Presets {
    let slots = |slots: BTreeMap<PresetSlot, Preset>| slots.into_iter().filter(|(slot, _)| (1..=PRESETS).contains(&slot.number())).collect::<BTreeMap<_, _>>();
    presets.into_iter().map(|(scene, of_scene)| (scene, slots(of_scene))).filter(|(_, of_scene)| !of_scene.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn show() -> Value {
        json!({"version": 2,
            "songs": [
                {"id": 1, "file": "ready.wav", "start": 6.0, "from": 2.0, "length": 90.0, "grid": {"bpm": 120.0, "first": 3.0, "pins": []}, "parts": [{"at": 3.0, "name": "Intro", "locked": true}]},
                {"id": 2, "file": "slow.wav", "start": 100.0, "from": 0.0, "length": 60.0, "outputs": [[1], [2], [7]], "grid": {"bpm": 60.0, "first": 0.0, "pins": []}, "parts": []},
            ],
            "tracks": [
                {"target": {"me": "STAGE"}, "clips": [{"id": 1, "start": 0.0, "length": 8.0, "scene": "led/a", "preset": 2, "fade": 0.0, "fadeOut": 0.0},
                    {"id": 3, "start": 8.0, "length": 4.0, "scene": "led/b", "fade": 0.0, "fadeOut": 1.5, "dissolve": 2.0}]},
                {"target": {"me": "STAGE", "dsk": 0}, "clips": [{"id": 2, "start": 1.0, "length": 2.0, "scene": "lt/a", "fade": 0.5, "fadeOut": 0.0, "values": {"text": "Neos"}}]},
            ],
            "presets": {"led/a": {"2": {"values": {"speed": 2.0}}}}})
    }

    #[test]
    fn json_both_ways() {
        let timeline = Timeline::from_json(&show()).unwrap();
        assert_eq!(timeline.to_json(), show());
        assert!(Timeline::from_json(&json!({"version": 3})).unwrap_err().starts_with("version 3:"));
        let mut older = show();
        older["version"] = json!(1);
        assert_eq!(Timeline::from_json(&older).unwrap().to_json(), show(), "one of version 1 is read, and written as 2");
        assert!(Timeline::from_json(&json!({"version": 2, "tracks": [{"clips": []}]})).is_err(), "a track without a target");
    }

    #[test]
    fn at_a_moment() {
        let timeline = Timeline::from_json(&show()).unwrap();
        let target = |dsk: Option<u8>| TrackTarget { me: "STAGE".into(), dsk: dsk.map(laterna_show_types::ids::DskId) };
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
        v["presets"]["led/a"] = json!({"99": {"values": {}}});
        assert!(Timeline::from_json(&v).unwrap().presets.is_empty(), "slots 1 to 14");
    }
}
