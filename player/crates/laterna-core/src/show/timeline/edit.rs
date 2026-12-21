//! `TimelineEdit`: one change to a timeline. Several control surfaces work on the same one at once: each sends only what
//! it changed, and gets what the others did. What one drag or key press does is a list of them, applied together.

use serde::{Deserialize, Serialize};

use crate::api::command::{PresetSlot, SceneId};
use crate::show::state::Preset;
use super::clip::{Clip, ClipId};
use super::song::{Song, SongId};
use super::timeline::Timeline;
use super::track::{Track, TrackTarget};

/// A change to one thing, named by its number: two surfaces that change different things do not disturb each other; of
/// two changes to the same thing the later one counts. A surface makes up the numbers of new clips and songs at random,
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
    /// With `edits`, one after the other, and then only what makes sense (`cleaned`: a clip that another one now reaches
    /// into ends there).
    pub fn edited(mut self, edits: Vec<TimelineEdit>) -> Timeline {
        for edit in edits {
            self.apply(edit);
        }
        self.cleaned()
    }

    fn apply(&mut self, edit: TimelineEdit) {
        match edit {
            TimelineEdit::PutClip { target, clip } => {
                self.remove_clip(clip.id);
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
        let timeline = Timeline::default().edited(edits(json!([put(1, "STAGE", 0.0, 8.0), put(2, "STAGE", 8.0, 4.0)])));
        assert_eq!(clips(&timeline), [("STAGE", 1, 0.0, 8.0), ("STAGE", 2, 8.0, 4.0)]);
        // two surfaces at once: one moves clip 1 to the other track, one makes clip 2 longer
        let timeline = timeline.edited(edits(json!([put(1, "LED", 2.0, 8.0)]))).edited(edits(json!([put(2, "STAGE", 6.0, 6.0)])));
        assert_eq!(clips(&timeline), [("STAGE", 2, 6.0, 6.0), ("LED", 1, 2.0, 8.0)], "both changes are there");
        let timeline = timeline.edited(edits(json!([put(3, "LED", 5.0, 1.0), {"do": "removeClip", "id": 2}, {"do": "removeClip", "id": 99}])));
        assert_eq!(clips(&timeline), [("LED", 1, 2.0, 3.0), ("LED", 3, 5.0, 1.0)], "one that another reaches into ends there");
    }

    #[test]
    fn songs_and_presets() {
        let song = |start: f64| json!({"do": "putSong", "song": {"id": 7, "file": "a.wav", "start": start, "length": 60.0, "grid": {"bpm": 120.0, "first": 0.0}}});
        let preset = |preset| json!({"do": "setPreset", "scene": "led/a", "slot": 1, "preset": preset});
        let timeline = Timeline::default().edited(edits(json!([song(0.0), song(6.0), put(1, "STAGE", 0.0, 8.0), preset(json!({"values": {"speed": 2.0}}))])));
        assert_eq!(timeline.songs.iter().map(|song| song.start).collect::<Vec<_>>(), [6.0]);
        let stored = |timeline: &Timeline| timeline.preset_of(&timeline.tracks[0].clips[0]).cloned();
        assert_eq!(stored(&timeline).unwrap().values["speed"].as_f64(), Some(2.0));
        let timeline = timeline.edited(edits(json!([preset(json!(null)), {"do": "removeSong", "id": 7}])));
        assert_eq!((stored(&timeline), timeline.songs.len(), timeline.presets.len()), (None, 0, 0));
    }
}
