//! What a request is answered with (besides a state): done, or why not.

use serde::Serialize;
use ts_rs::TS;

/// A message or a request: carried out (`ok`), or the error the UI shows.
#[derive(Serialize, TS)]
pub struct Reply {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<String>,
}

impl Reply {
    pub fn of(result: Result<(), String>) -> Reply {
        Reply { ok: result.is_ok(), error: result.err() }
    }
}

/// POST /api/outputs: applied (and saved), or refused, or applied in part (the outputs that opened run), or saved for the
/// new start of the show that follows (`restarts`).
#[derive(Serialize, TS)]
pub struct RoutingReply {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub saved: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub partly: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub restarts: Option<bool>,
    /// refused: another device changed the routing since it was loaded
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stale: Option<bool>,
    /// the routing's revision with it (`Outputs::revision`)
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub revision: Option<u64>,
}

/// POST /api/upload: the image's value for an image control ("show:images/x.png"); POST /api/song: the sound file's name; or why
/// not.
#[derive(Serialize, TS)]
pub struct UploadReply {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub value: Option<String>,
}

impl UploadReply {
    pub fn of(result: Result<String, String>) -> UploadReply {
        match result {
            Ok(value) => UploadReply { ok: true, error: None, value: Some(value) },
            Err(e) => UploadReply { ok: false, error: Some(e), value: None },
        }
    }
}
