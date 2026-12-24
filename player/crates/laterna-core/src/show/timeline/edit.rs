//! `TimelineEdit`: one change to a timeline. Several controllers work on the same one at once: each sends only what
//! it changed, and gets what the others did. What one drag or key press does is a list of them: every clip as it is
//! afterwards, the ones that made room too. The list is checked, never completed: all of it is applied, or nothing.

use serde::{Deserialize, Serialize};

use laterna_show_types::ids::{PresetSlot, SceneId};
use laterna_show_types::controls::Preset;
use super::clip::{Clip, ClipId};
use super::song::{Song, SongId};
use super::timeline::{cleaned_presets, cleaned_songs, Timeline};
use super::track::{Track, TrackTarget};

/// A change to one thing, named by its number: two surfaces that change different things do not disturb each other; of
/// two changes to the same thing the later one counts. A controller makes up the numbers of new clips and songs at random,
/// so that two never choose the same one. As JSON: `{"do": "putClip", "target": {"me": "STAGE"}, "clip": {…}}`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum TimelineEdit {
    /// the clip as it is now, on this track: a new one, or in place of the one with its number (on whatever track)
    PutClip { target: TrackTarget, clip: Clip },
    RemoveClip { id: ClipId },
    /// the song as it is now: a new one, or in place of the one with its number
    PutSong { song: Song },
    RemoveSong { id: SongId },
    /// the timeline's preset of a scene: every clip that has it follows (None: the slot is empty)
    SetPreset { scene: SceneId, slot: PresetSlot, preset: Option<Preset> },
}

impl Timeline {
    /// With all of `edits`. An error: why the tracks would not be right then (`Track::check`). Only how they are after the
    /// last edit counts, not on the way there. Songs and presets are cleaned as those of a file.
    pub fn edited(mut self, edits: Vec<TimelineEdit>) -> Result<Timeline, String> {
        for edit in edits {
            self.apply(edit);
        }
        self.tracks = self.tracks.into_iter().map(Track::sorted).collect();
        self.tracks.iter().try_for_each(Track::check)?;
        self.songs = cleaned_songs(self.songs);
        self.presets = cleaned_presets(self.presets);
        Ok(self)
    }

    fn apply(&mut self, edit: TimelineEdit) {
        match edit {
            TimelineEdit::PutClip { target, clip } => {
                self.remove_clip(clip.id);
                let clip = clip.without_empty_keyframes();
                match self.tracks.iter_mut().find(|track| track.target == target) {
                    Some(track) => track.clips.push(clip),
                    None => self.tracks.push(Track { target, clips: vec![clip] }),
                }
            }
            TimelineEdit::RemoveClip { id } => self.remove_clip(id),
            TimelineEdit::PutSong { song } => {
                self.songs.retain(|other| other.id != song.id);
                self.songs.push(song);
            }
            TimelineEdit::RemoveSong { id } => self.songs.retain(|song| song.id != id),
            TimelineEdit::SetPreset { scene, slot, preset: Some(preset) } => {
                self.presets.entry(scene).or_default().insert(slot, preset);
            }
            TimelineEdit::SetPreset { scene, slot, preset: None } => {
                if let Some(slots) = self.presets.get_mut(&scene) {
                    slots.remove(&slot);
                }
            }
        }
    }

    fn remove_clip(&mut self, id: ClipId) {
        for track in &mut self.tracks {
            track.clips.retain(|clip| clip.id != id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn edits(json: serde_json::Value) -> Vec<TimelineEdit> {
        serde_json::from_value(json).unwrap()
    }

    fn put(id: u32, me: &str, start: f64, length: f64) -> serde_json::Value {
        json!({"do": "putClip", "target": {"me": me}, "clip": {"id": id, "start": start, "length": length, "scene": "led/a", "preset": 1}})
    }

    fn clips(timeline: &Timeline) -> Vec<(&str, u32, f64, f64)> {
        timeline.tracks.iter().flat_map(|track| track.clips.iter().map(|clip| (track.target.me.as_str(), clip.id.0, clip.start, clip.length))).collect()
    }

    #[test]
    fn clips_put_moved_and_removed() {
        let timeline = Timeline::default().edited(edits(json!([put(1, "STAGE", 0.0, 8.0), put(2, "STAGE", 8.0, 4.0)]))).unwrap();
        assert_eq!(clips(&timeline), [("STAGE", 1, 0.0, 8.0), ("STAGE", 2, 8.0, 4.0)]);
        // two surfaces at once: one moves clip 1 to the other track, one makes clip 2 longer
        let timeline = timeline.edited(edits(json!([put(1, "LED", 2.0, 8.0)]))).unwrap().edited(edits(json!([put(2, "STAGE", 6.0, 6.0)]))).unwrap();
        assert_eq!(clips(&timeline), [("STAGE", 2, 6.0, 6.0), ("LED", 1, 2.0, 8.0)], "both changes are there");
        let timeline = timeline.edited(edits(json!([{"do": "removeClip", "id": 2}, {"do": "removeClip", "id": 99}]))).unwrap();
        assert_eq!(clips(&timeline), [("LED", 1, 2.0, 8.0)]);
    }

    /// A clip put into the middle of another: the list has both parts of that one.
    #[test]
    fn a_clip_split_by_another() {
        let timeline = Timeline::default().edited(edits(json!([put(1, "LED", 0.0, 10.0)]))).unwrap();
        let overlap = timeline.clone().edited(edits(json!([put(2, "LED", 4.0, 2.0)])));
        assert_eq!(overlap, Err("clips 1 and 2 overlap on LED".into()), "nothing is trimmed here");
        let parts = [put(2, "LED", 4.0, 2.0), put(3, "LED", 6.0, 4.0), put(1, "LED", 0.0, 4.0)];
        let split = timeline.clone().edited(edits(json!(parts))).unwrap();
        assert_eq!(clips(&split), [("LED", 1, 0.0, 4.0), ("LED", 2, 4.0, 2.0), ("LED", 3, 6.0, 4.0)]);
        let backwards: Vec<_> = parts.iter().rev().collect();
        assert_eq!(timeline.edited(edits(json!(backwards))), Ok(split), "in any order");
    }

    /// Two clips change places: on the way there they overlap.
    #[test]
    fn only_the_end_counts() {
        let timeline = Timeline::default().edited(edits(json!([put(1, "LED", 0.0, 4.0), put(2, "LED", 4.0, 4.0)]))).unwrap();
        let swapped = timeline.edited(edits(json!([put(1, "LED", 4.0, 4.0), put(2, "LED", 0.0, 4.0)]))).unwrap();
        assert_eq!(clips(&swapped), [("LED", 2, 0.0, 4.0), ("LED", 1, 4.0, 4.0)]);
    }

    #[test]
    fn what_is_refused() {
        let with = |field: &str, value: serde_json::Value| {
            let mut edit = put(1, "LED", 0.0, 8.0);
            edit["clip"][field] = value;
            Timeline::default().edited(edits(json!([edit, put(2, "LED", 20.0, 1.0)])))
        };
        for (field, value) in [("start", json!(-1.0)), ("length", json!(0.0)), ("length", json!(-2.0)), ("fade", json!(9.0)), ("fade", json!(-1.0))] {
            assert!(with(field, value.clone()).unwrap_err().starts_with("clip 1: "), "{field} {value}");
        }
        let keyframes = |moments: &[f64]| json!({"speed": moments.iter().map(|at| json!({"at": at, "value": 1.0})).collect::<Vec<_>>()});
        assert!(with("keyframes", keyframes(&[2.0, 1.0])).unwrap_err().contains("speed"));
        assert!(with("keyframes", keyframes(&[1.0, 1.0])).is_err(), "one per moment");
        assert!(with("keyframes", keyframes(&[-1.0, 1.0, 12.0])).is_ok(), "outside of a trimmed clip");
        assert!(with("keyframes", keyframes(&[])).unwrap().tracks[0].clips[0].keyframes.is_empty(), "none: left out");
        assert!(with("fade", json!(8.0)).is_ok());
    }

    #[test]
    fn rounding_is_no_overlap() {
        let ending_at = |end: f64| Timeline::default().edited(edits(json!([put(1, "LED", 0.0, end), put(2, "LED", 4.0, 4.0)])));
        assert!(ending_at(4.0 + 1e-7).is_ok());
        assert!(ending_at(4.0 + 1e-5).is_err());
    }

    #[test]
    fn songs_and_presets() {
        let song = |start: f64| json!({"do": "putSong", "song": {"id": 7, "file": "a.wav", "start": start, "length": 60.0, "grid": {"bpm": 120.0, "first": 0.0}}});
        let preset = |preset| json!({"do": "setPreset", "scene": "led/a", "slot": 1, "preset": preset});
        let timeline = Timeline::default().edited(edits(json!([song(0.0), song(6.0), put(1, "STAGE", 0.0, 8.0), preset(json!({"values": {"speed": 2.0}}))]))).unwrap();
        assert_eq!(timeline.songs.iter().map(|song| song.start).collect::<Vec<_>>(), [6.0]);
        let stored = |timeline: &Timeline| timeline.preset_of(&timeline.tracks[0].clips[0]).cloned();
        assert_eq!(stored(&timeline).unwrap().values["speed"].as_f64(), Some(2.0));
        let timeline = timeline.edited(edits(json!([preset(json!(null)), {"do": "removeSong", "id": 7}]))).unwrap();
        assert_eq!((stored(&timeline), timeline.songs.len(), timeline.presets.len()), (None, 0, 0));
    }

    /// A dissolve is part of the clip after the edit: put with it, changed, taken away; one that does not fit is refused.
    #[test]
    fn dissolves_set_changed_and_removed() {
        let dissolving = |length: f64| {
            let mut edit = put(2, "LED", 4.0, 4.0);
            edit["clip"]["dissolve"] = json!(length);
            edit
        };
        let timeline = Timeline::default().edited(edits(json!([put(1, "LED", 0.0, 4.0), dissolving(1.0)]))).unwrap();
        assert_eq!(timeline.tracks[0].clips[1].dissolve, 1.0);
        let longer = timeline.clone().edited(edits(json!([dissolving(2.0)]))).unwrap();
        assert_eq!(longer.tracks[0].clips[1].dissolve, 2.0);
        let cut = longer.edited(edits(json!([put(2, "LED", 4.0, 4.0)]))).unwrap();
        assert_eq!(cut.tracks[0].clips[1].dissolve, 0.0);
        assert!(!cut.to_json().to_string().contains("dissolve"), "a cut is left out of the file");
        assert_eq!(timeline.clone().edited(edits(json!([dissolving(9.0)]))).unwrap_err(), "clip 2: its dissolve is longer than it, or none");
        let moved_away = timeline.edited(edits(json!([put(1, "LED", 0.0, 3.0)])));
        assert_eq!(moved_away, Err("clip 2: its dissolve has no clip right before it".into()), "who moves a clip takes the dissolve away too");
    }
}
