//! What plays in time while the show runs, and what a scene reads of it in every frame: the `beat` (the show's tempo and
//! sound levels), the `timelines` and the `music` player as they play, the `songs` of both (their sound files, read by
//! the loader), and `ShowTime` (the show clock between its ticks). `Playing` holds them together.
//! Nothing here knows the scenes' sources or the MEs.

pub mod beat;
pub mod music;
mod show_time;
pub mod songs;
pub mod timelines;

use std::sync::Arc;

use laterna_core::show::published::Reader;

pub(crate) use show_time::ShowTime;

/// The parts that play in time. Clones are the same.
#[derive(Clone)]
pub struct Playing {
    pub beat: Arc<beat::Beat>,
    /// the timelines as they play (the command loop sets them)
    pub timelines: Arc<timelines::LiveTimelines>,
    /// the music player as it plays
    pub music: Reader<music::PlayingMusic>,
    /// the sound files of both
    pub songs: Arc<songs::Songs>,
}
