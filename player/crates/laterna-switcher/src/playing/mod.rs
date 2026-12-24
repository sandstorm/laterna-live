//! What plays in time while the show runs, and what a scene reads of it in every frame: the `beat` (the show's tempo and
//! sound levels), the timelines and the music player as they play (laterna-show-timeline's `PlayingTimelines`, laterna-show-music's `PlayingMusic`), the `songs` of both (their sound files, read by
//! the loader), and `ShowTime` (the show clock between its ticks). `Playing` holds them together.
//! Nothing here knows the scenes' sources or the MEs.

pub mod beat;
mod show_time;
pub mod songs;

use std::collections::BTreeSet;
use std::sync::Arc;

use laterna_core::show::published::Reader;
use laterna_show_timeline::PlayingTimelines;
use laterna_show_types::ids::SceneId;

use crate::clock::Clock;

pub(crate) use show_time::ShowTime;

/// The parts that play in time. Clones are the same.
#[derive(Clone)]
pub struct Playing {
    pub beat: Arc<beat::Beat>,
    pub clock: Arc<Clock>,
    /// the timelines as they play
    pub timelines: Reader<PlayingTimelines>,
    /// those that may play soon (besides those that play): on an ME's program or preview, or open in an editor. Only their
    /// songs are kept in memory
    pub near: Reader<BTreeSet<SceneId>>,
    /// the music player as it plays
    pub music: Reader<laterna_show_music::PlayingMusic>,
    /// the sound files of both
    pub songs: Arc<songs::Songs>,
}
