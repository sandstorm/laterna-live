//! What the socket sends (GET /api/state answers the first one).

use serde::Serialize;
use ts_rs::TS;

use super::Reply;
use crate::ui_state::StateParts;

/// A message to a page.
#[derive(Serialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ServerMessage {
    /// what is another than in the socket's last message; in the first one, everything
    State { parts: StateParts },
    /// a command that was wrong (one that was carried out gets no reply)
    Reply(Reply),
}
