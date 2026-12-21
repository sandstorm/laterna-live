//! `TimelineView`: a timeline as control surfaces see it: what is in it, where it is, whether it can be changed.

use std::sync::Arc;

use crate::api::command::SceneId;
use crate::show::timeline::Timeline;

#[derive(Clone, PartialEq, Debug)]
pub struct TimelineView {
    /// the timeline is this scene
    pub scene: SceneId,
    pub timeline: Arc<Timeline>,
    /// counts its edits since the show started: another number, another timeline
    pub revision: u64,
    /// counts the lists of edits that were refused since the show started: who sent one sees that it is not in there
    pub refused: u64,
    pub playing: bool,
    /// its songs fade out, then it stands
    pub fading_out: bool,
    /// seconds from its start, at the moment of the snapshot
    pub position: f64,
    /// an ME has it on program, or is taking it there
    pub on_air: bool,
    /// edits are refused: it is on air and nobody unlocked it
    pub locked: bool,
    /// its file cannot be read: it is empty here, and edits are refused so that the file stays as it is
    pub error: Option<String>,
}
