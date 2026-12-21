//! POST /api/renders: a render Setup ("Show") starts.

use serde::Deserialize;
use ts_rs::TS;

/// JSON: `{"job": "thumbnails"}`, `{"job": "audioGains", "song": "set/a.mp3"}`.
#[derive(Deserialize, TS, PartialEq, Debug)]
#[serde(tag = "job", rename_all = "camelCase")]
pub enum RenderRequest {
    Thumbnails,
    /// `song`: a song of the music player, as it names it
    AudioGains { song: String },
}
