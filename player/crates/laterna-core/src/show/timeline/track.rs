//! `Track`: the clips of one ME's background, or of one of its downstream keys.

use serde::{Deserialize, Serialize};

use crate::api::command::DskId;
use crate::show::config::MeName;
use super::clip::Clip;

/// What a track plays on: an ME's background (`dsk` None), or one of its downstream keys. As JSON: `{"me": "STAGE",
/// "dsk": 0}`, without "dsk" for the background.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TrackTarget {
    pub me: MeName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub dsk: Option<DskId>,
}

/// The clips of a target, by time; two never overlap.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Track {
    pub target: TrackTarget,
    #[serde(default)]
    pub clips: Vec<Clip>,
}

/// What a track shows at a moment.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shown<'a> {
    /// the clip that is on
    pub clip: &'a Clip,
    /// how far it has come in, 0..1 (1: it alone)
    pub level: f64,
    /// what it comes in over, still going on past its end (None: over nothing)
    pub over: Option<&'a Clip>,
}

/// Two clips this close (seconds) follow each other: the second one fades in over the first.
const TOUCHING: f64 = 0.001;

impl Track {
    /// What it shows at `time` (None: nothing, between clips and after the last).
    pub fn at(&self, time: f64) -> Option<Shown<'_>> {
        let i = self.clips.iter().position(|clip| clip.covers(time))?;
        let clip = &self.clips[i];
        let level = if clip.fade > 0.0 { ((time - clip.start) / clip.fade).min(1.0) } else { 1.0 };
        let before = i.checked_sub(1).map(|k| &self.clips[k]).filter(|before| clip.start - before.end() < TOUCHING);
        Some(Shown { clip, level, over: before.filter(|_| level < 1.0) })
    }

    /// The first clip that starts after `time` (to have it loaded by then).
    pub fn next(&self, time: f64) -> Option<&Clip> {
        self.clips.iter().find(|clip| clip.start > time)
    }

    /// Only what makes sense: the clips by time, one that reaches into the next ends there.
    pub(super) fn cleaned(self) -> Track {
        let mut clips: Vec<Clip> = self.clips.into_iter().filter_map(Clip::cleaned).collect();
        clips.sort_by(|a, b| a.start.total_cmp(&b.start));
        let starts: Vec<f64> = clips.iter().skip(1).map(|clip| clip.start).collect();
        for (clip, next) in clips.iter_mut().zip(starts) {
            clip.length = clip.length.min(next - clip.start);
        }
        // (one with the same start as the next has nothing left)
        Track { target: self.target, clips: clips.into_iter().filter_map(Clip::cleaned).collect() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn track(clips: serde_json::Value) -> Track {
        serde_json::from_value(json!({"target": {"me": "STAGE"}, "clips": clips})).unwrap()
    }

    #[test]
    fn at_a_moment() {
        let t = track(json!([
            {"id": 1, "start": 2, "length": 4, "scene": "g/a"},
            {"id": 2, "start": 6, "length": 4, "scene": "g/b", "fade": 2},
            {"id": 3, "start": 12, "length": 1, "scene": "g/a", "fade": 1},
        ]));
        let at = |time: f64| t.at(time).map(|shown| (shown.clip.id.0, shown.level, shown.over.map(|clip| clip.id.0)));
        assert_eq!([at(0.0), at(2.0), at(5.9)], [None, Some((1, 1.0, None)), Some((1, 1.0, None))]);
        assert_eq!([at(6.0), at(7.0), at(8.0)], [Some((2, 0.0, Some(1))), Some((2, 0.5, Some(1))), Some((2, 1.0, None))]);
        assert_eq!([at(10.0), at(12.5), at(13.0)], [None, Some((3, 0.5, None)), None], "after a gap: over nothing");
        assert_eq!([t.next(0.0), t.next(2.0), t.next(12.0)].map(|clip| clip.map(|clip| clip.id.0)), [Some(1), Some(2), None]);
    }

    #[test]
    fn cleaned_without_overlaps() {
        let t = track(json!([
            {"id": 1, "start": 5, "length": 4, "scene": "g/a", "fade": 9},
            {"id": 2, "start": 0, "length": 8, "scene": "g/b"},
            {"id": 3, "start": 5, "length": 2, "scene": "g/c"},
            {"id": 4, "start": -1, "length": 2, "scene": "g/c"},
            {"id": 5, "start": 20, "length": 0, "scene": "g/c"},
        ]));
        assert_eq!(t.cleaned().clips.iter().map(|c| (c.id.0, c.start, c.length)).collect::<Vec<_>>(), [(2, 0.0, 5.0), (3, 5.0, 2.0)]);
    }
}
