//! What a timeline does.

use serde::{Deserialize, Serialize};

use crate::edit::TimelineEdit;

/// What a timeline does: it plays with the show clock from `Play` to `Stop`, on air or not; a cut neither starts nor
/// stops it. On program it is locked: edits are refused, from every controller, until it is unlocked.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum TimelineCommand {
    /// from where it stands; another one that plays songs fades out, so that two are never heard for long
    Play,
    /// stands where it is
    Stop,
    /// its songs fade out while it plays on for some seconds, then it stands
    FadeOut,
    /// to `at` seconds from its start, playing or standing as before
    Seek { at: f64 },
    /// an editor's playhead is at `at` seconds while it is moved by hand (standing, not playing): the monitor outputs follow it
    /// like tape (`SoundRole::Monitor`). `moment`: when it was there, seconds of the page's own clock (the pitch comes from these, not
    /// from when the command arrived). Said about every 20 ms while it moves; the timeline itself does not move by this
    Scrub { at: f64, moment: f64 },
    /// unlocked (false): edits go on air at once, until it leaves program or is locked again
    Lock { locked: bool },
    /// a file of a linked folder (`<the folder's name>/<its path in there>`) among the timeline's sound files: it is read
    AddSongFile { file: String },
    /// changes made together: all of them, or none if one is refused
    Edit { edits: Vec<TimelineEdit> },
}
