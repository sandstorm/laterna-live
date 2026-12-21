//! The timelines as Operate sees them: where each one is comes with every state, what is in it only when asked for
//! (GET /api/timeline), because that is long and seldom changes.

use laterna_core::api::command::SceneId;
use laterna_core::api::snapshot::Snapshot;
use laterna_core::api::timeline_view::TimelineView;
use laterna_core::show::timeline::Timeline;
use serde::Serialize;
use ts_rs::TS;

/// A timeline without what is in it.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TimelineState {
    /// the timeline is this scene
    pub scene: SceneId,
    /// another number: what is in it has changed (`TimelineContent`)
    pub revision: u64,
    /// another number: a list of edits was refused, the timeline is as it was
    pub refused: u64,
    pub playing: bool,
    /// its songs fade out, then it stands
    pub fading_out: bool,
    /// seconds from its start
    pub position: f64,
    /// an ME has it on program, or is taking it there
    pub on_air: bool,
    /// it cannot be changed: it is on air and nobody unlocked it
    pub locked: bool,
    /// its file cannot be read
    pub error: Option<String>,
    /// it has songs: when it plays, a timeline that plays its songs fades out
    pub has_songs: bool,
}

impl TimelineState {
    pub(super) fn of(view: &TimelineView) -> TimelineState {
        TimelineState {
            scene: view.scene.clone(),
            revision: view.revision,
            refused: view.refused,
            playing: view.playing,
            fading_out: view.fading_out,
            position: view.position,
            on_air: view.on_air,
            locked: view.locked,
            error: view.error.clone(),
            has_songs: !view.timeline.songs.is_empty(),
        }
    }
}

/// What is in a timeline, as of `revision`.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TimelineContent {
    pub scene: SceneId,
    pub revision: u64,
    pub timeline: Timeline,
}

/// What is in the timeline `scene` (None: there is no such timeline).
pub fn timeline_content(snapshot: &Snapshot, scene: &str) -> Option<TimelineContent> {
    let view = snapshot.timelines.iter().find(|view| view.scene.as_str() == scene)?;
    Some(TimelineContent { scene: view.scene.clone(), revision: view.revision, timeline: (*view.timeline).clone() })
}
