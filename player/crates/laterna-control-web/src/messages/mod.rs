//! The UI's JSON that is no `Command` (the UI sends `Command`s as they are, see laterna-core's `command_json`):
//!
//! - `routing`: a routing as the Routing screen edits it, POST /api/outputs; it becomes a `RouteRequest`;
//! - `render`: a render Setup ("Show") starts, POST /api/renders;
//! - `reply`: what a command or request is answered with (done, or the error the UI shows);
//! - `server_message`: what the socket sends, the state in parts or a reply.

mod render;
mod reply;
mod routing;
mod server_message;

use serde::de::DeserializeOwned;
use serde_json::Value;

pub use render::RenderRequest;
pub use reply::{Reply, RoutingReply, UploadReply};
pub use routing::RoutingRequest;
pub use server_message::ServerMessage;

/// `v` as a `T`; the error says what was expected (`what`).
pub fn read<T: DeserializeOwned>(v: &Value, what: &str) -> Result<T, String> {
    T::deserialize(v).map_err(|e| format!("{}: {}", what, e))
}

/// Commands as the UI sends them: one, or several in a list (`[{…}, {…}]`), carried out in that order.
pub fn commands(v: &Value) -> Result<Vec<laterna_core::api::command::Command>, String> {
    match v {
        Value::Array(list) => list.iter().map(|c| read(c, "command")).collect(),
        one => read(one, "command").map(|c| vec![c]),
    }
}

#[cfg(test)]
mod tests;
