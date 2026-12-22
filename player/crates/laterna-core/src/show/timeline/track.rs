//! `Track`: the clips of one ME's background, or of one of its downstream keys.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::api::command::DskId;
use crate::show::config::MeName;
use super::clip::{Clip, ClipId};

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

impl fmt::Display for TrackTarget {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self.dsk {
            Some(DskId(dsk)) => write!(f, "{} DSK {}", self.me.as_str(), dsk + 1),
            None => f.write_str(self.me.as_str()),
        }
    }
}

/// The clips of a target, by time; two never overlap. A dissolve (`Clip::dissolve`) mixes two that follow each other.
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
    /// how much of it is seen, 0..1 (1: it alone): less while it comes in, and while it goes out
    pub level: f64,
    /// what it comes in over, still going on past its end: the clip before, in a fade or a dissolve (None: over nothing, or it
    /// is all there)
    pub over: Option<&'a Clip>,
}

/// Two clips this close (seconds) follow each other: the second one fades in over the first.
const TOUCHING: f64 = 0.001;

/// Two clips that overlap by no more than this (seconds) do not: moments are sums, and those are rounded.
const ROUNDING: f64 = 1e-6;

impl Track {
    /// What it shows at `time` (None: nothing, between clips and after the last).
    pub fn at(&self, time: f64) -> Option<Shown<'_>> {
        let i = self.clips.iter().position(|clip| clip.covers(time))?;
        // (in the first half of a dissolve the clip after is seen already)
        let i = if self.clips.get(i + 1).is_some_and(|next| next.dissolve > 0.0 && next.seen_from() <= time) { i + 1 } else { i };
        let clip = &self.clips[i];
        let come_in = clip.come_in(time);
        let before = i.checked_sub(1).map(|k| &self.clips[k]).filter(|before| clip.start - before.end() < TOUCHING);
        // (one that went out itself is not there any more)
        let over = before.filter(|before| come_in < 1.0 && before.fade_out == 0.0);
        Some(Shown { clip, level: come_in.min(clip.left(time)), over })
    }

    /// The first clip seen after `time` (to have it loaded by then).
    pub fn next(&self, time: f64) -> Option<&Clip> {
        self.clips.iter().find(|clip| clip.seen_from() > time)
    }

    /// The clips by time.
    pub(super) fn sorted(mut self) -> Track {
        self.clips.sort_by(|a, b| a.start.total_cmp(&b.start));
        self
    }

    /// Whether the clips, by time, are right: each one in itself, none reaching into the next, every dissolve on an edit,
    /// within both clips. An error: what is wrong. (It names clips and no moments: while a clip is dragged, the same mistake
    /// stays the same text.)
    pub(super) fn check(&self) -> Result<(), String> {
        self.clips.iter().try_for_each(Clip::check)?;
        let overlap = self.clips.windows(2).find(|pair| pair[0].end() - pair[1].start > ROUNDING);
        if let Some(pair) = overlap {
            let (ClipId(a), ClipId(b)) = (pair[0].id.min(pair[1].id), pair[0].id.max(pair[1].id));
            return Err(format!("clips {} and {} overlap on {}", a, b, self.target));
        }
        if let Some(first) = self.clips.first().filter(|first| first.dissolve > 0.0) {
            return Err(format!("clip {}: its dissolve has no clip before it", first.id.0));
        }
        self.clips.windows(2).try_for_each(|pair| dissolve_fits(&pair[0], &pair[1]))
    }

    /// Only what makes sense: the clips by time, one that reaches into the next ends there, a dissolve only on an edit and
    /// within both clips.
    pub(super) fn cleaned(self) -> Track {
        let mut clips: Vec<Clip> = self.clips.into_iter().filter_map(Clip::cleaned).collect();
        clips.sort_by(|a, b| a.start.total_cmp(&b.start));
        let starts: Vec<f64> = clips.iter().skip(1).map(|clip| clip.start).collect();
        for (clip, next) in clips.iter_mut().zip(starts) {
            clip.length = clip.length.min(next - clip.start);
        }
        // (one with the same start as the next has nothing left)
        let mut clips: Vec<Clip> = clips.into_iter().filter_map(Clip::cleaned).collect();
        for k in 0..clips.len() {
            let (done, rest) = clips.split_at_mut(k);
            fit_dissolve(done.last_mut(), &mut rest[0]);
        }
        Track { target: self.target, clips }
    }
}

/// Whether the dissolve into `clip` (if it has one) is on an edit with `before`, and fits into both.
fn dissolve_fits(before: &Clip, clip: &Clip) -> Result<(), String> {
    let wrong = |what: &str| Err(format!("clip {}: its dissolve {}", clip.id.0, what));
    if clip.dissolve == 0.0 {
        Ok(())
    } else if clip.start - before.end() >= TOUCHING {
        wrong("has no clip right before it")
    } else if before.fade_out > 0.0 {
        wrong(&format!("meets the fade out of clip {}", before.id.0))
    } else if before.coming_in() + clip.dissolve / 2.0 > before.length + ROUNDING {
        wrong(&format!("is longer than clip {} allows", before.id.0))
    } else {
        Ok(())
    }
}

/// `clip` with a dissolve only on an edit with `before`, as long as both allow; `before` without a fade out then.
fn fit_dissolve(before: Option<&mut Clip>, clip: &mut Clip) {
    match before {
        Some(before) if clip.dissolve > 0.0 && clip.start - before.end() < TOUCHING => {
            clip.dissolve = clip.dissolve.min(2.0 * (before.length - before.coming_in()).max(0.0));
            if clip.dissolve > 0.0 {
                before.fade_out = 0.0;
            }
        }
        _ => clip.dissolve = 0.0,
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
    fn a_clip_goes_out() {
        let t = track(json!([
            {"id": 1, "start": 0, "length": 10, "scene": "g/a", "fade": 2, "fadeOut": 4},
            {"id": 2, "start": 10, "length": 5, "scene": "g/b", "fade": 2},
        ]));
        assert_eq!(t.check(), Ok(()));
        let at = |time: f64| t.at(time).map(|shown| (shown.clip.id.0, shown.level, shown.over.map(|clip| clip.id.0)));
        assert_eq!([at(1.0), at(4.0), at(8.0), at(9.0)], [Some((1, 0.5, None)), Some((1, 1.0, None)), Some((1, 0.5, None)), Some((1, 0.25, None))]);
        assert_eq!(at(11.0), Some((2, 0.5, None)), "the first has gone out: the next comes in over nothing");
    }

    #[test]
    fn both_fades_fit_into_the_clip() {
        let with = |fade_out: f64| track(json!([{"id": 1, "start": 0, "length": 5, "scene": "g/a", "fade": 2, "fadeOut": fade_out}]));
        assert!(with(3.0).check().is_ok());
        assert!(with(3.5).check().is_err() && with(-1.0).check().is_err());
        assert_eq!(with(9.0).cleaned().clips[0].fade_out, 3.0);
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

    /// A dissolve of 2 s on the edit at 10 s: both clips from 9 s to 11 s, the second one coming in.
    #[test]
    fn a_dissolve_mixes_both_clips() {
        let t = track(json!([
            {"id": 1, "start": 0, "length": 10, "scene": "g/a"},
            {"id": 2, "start": 10, "length": 5, "scene": "g/b", "dissolve": 2},
        ]));
        assert_eq!(t.check(), Ok(()));
        let at = |time: f64| t.at(time).map(|shown| (shown.clip.id.0, shown.level, shown.over.map(|clip| clip.id.0)));
        assert_eq!([at(8.9), at(9.0), at(9.5), at(10.0), at(10.5), at(11.0)], [Some((1, 1.0, None)), Some((2, 0.0, Some(1))), Some((2, 0.25, Some(1))), Some((2, 0.5, Some(1))), Some((2, 0.75, Some(1))), Some((2, 1.0, None))]);
        assert_eq!([t.next(0.0), t.next(9.0)].map(|clip| clip.map(|clip| clip.id.0)), [Some(2), None], "loaded before it is seen");
        assert_eq!(t.clips[1].seen_from(), 9.0);
    }

    #[test]
    fn a_dissolve_fits_on_an_edit() {
        let pair = |gap: f64, dissolve: f64, first: serde_json::Value| {
            let mut first = first;
            first["id"] = json!(1);
            first["scene"] = json!("g/a");
            track(json!([first, {"id": 2, "start": 4.0 + gap, "length": 4, "scene": "g/b", "dissolve": dissolve}]))
        };
        let plain = || json!({"start": 0, "length": 4});
        assert!(pair(0.0, 8.0, plain()).check().is_ok(), "as long as both clips");
        assert_eq!(pair(1.0, 1.0, plain()).check(), Err("clip 2: its dissolve has no clip right before it".into()));
        assert_eq!(pair(0.0, 1.0, json!({"start": 0, "length": 4, "fadeOut": 1})).check(), Err("clip 2: its dissolve meets the fade out of clip 1".into()));
        assert_eq!(pair(0.0, 4.0, json!({"start": 0, "length": 4, "fade": 3})).check(), Err("clip 2: its dissolve is longer than clip 1 allows".into()));
        assert!(pair(0.0, 9.0, plain()).check().unwrap_err().starts_with("clip 2: its dissolve is longer than it"));
        assert!(pair(0.0, -1.0, plain()).check().is_err());
        let with_fade = track(json!([{"id": 1, "start": 0, "length": 4, "scene": "g/a"}, {"id": 2, "start": 4, "length": 4, "scene": "g/b", "dissolve": 1, "fade": 1}]));
        assert!(with_fade.check().unwrap_err().ends_with("it has a dissolve and a fade"));
        let first = track(json!([{"id": 1, "start": 4, "length": 4, "scene": "g/a", "dissolve": 1}]));
        assert_eq!(first.check(), Err("clip 1: its dissolve has no clip before it".into()));
    }

    /// Two dissolves into and out of a clip share it: their halves in it fit into its length.
    #[test]
    fn dissolves_share_a_clip() {
        let three = |second: f64, third: f64| track(json!([
            {"id": 1, "start": 0, "length": 4, "scene": "g/a"},
            {"id": 2, "start": 4, "length": 2, "scene": "g/b", "dissolve": second},
            {"id": 3, "start": 6, "length": 4, "scene": "g/c", "dissolve": third},
        ]));
        assert!(three(2.0, 2.0).check().is_ok());
        assert_eq!(three(2.0, 2.5).check(), Err("clip 3: its dissolve is longer than clip 2 allows".into()));
        let cleaned = three(2.0, 2.5).cleaned();
        assert_eq!(cleaned.clips.iter().map(|clip| clip.dissolve).collect::<Vec<_>>(), [0.0, 2.0, 2.0]);
    }

    #[test]
    fn cleaned_dissolves() {
        let t = track(json!([
            {"id": 1, "start": 0, "length": 4, "scene": "g/a", "dissolve": 2, "fadeOut": 1},
            {"id": 2, "start": 4, "length": 4, "scene": "g/b", "dissolve": 3, "fade": 1},
            {"id": 3, "start": 9, "length": 4, "scene": "g/c", "dissolve": 2},
        ]));
        let cleaned = t.cleaned();
        assert_eq!(cleaned.check(), Ok(()));
        let fields = cleaned.clips.iter().map(|clip| (clip.dissolve, clip.fade, clip.fade_out)).collect::<Vec<_>>();
        assert_eq!(fields, [(0.0, 0.0, 0.0), (3.0, 0.0, 0.0), (0.0, 0.0, 0.0)], "none on the first, none over a gap; no fades on an edit with one");
    }
}
