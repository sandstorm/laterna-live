//! `PlayingTimelines`: the timelines as those that show and play them read them in every frame. Built whole by
//! `Timelines::playing`, never changed.

use std::collections::BTreeMap;
use std::sync::Arc;

use laterna_show_types::ids::SceneId;

use super::transport::Transport;
use crate::timeline::Timeline;

/// A timeline and where it is.
#[derive(Clone, PartialEq, Debug)]
pub struct PlayingTimeline {
    pub timeline: Arc<Timeline>,
    pub transport: Transport,
}

/// Every timeline of the show, by its scene.
pub type PlayingTimelines = BTreeMap<SceneId, PlayingTimeline>;
