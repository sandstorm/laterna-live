//! The UI's JSON that is no `Command` (the UI sends `Command`s as they are, see laterna-core's `command_json`):
//!
//! - `routing`: a routing as Setup edits it (each output window's "open" and display beside its route), POST
//!   /api/outputs; it becomes a `RouteRequest`, which keeps routes and windows apart;
//! - `reply`: what a command or request is answered with (done, or the error the UI shows);
//! - `server_message`: what the socket sends, the state in parts or a reply.

mod reply;
mod routing;
mod server_message;

use serde::de::DeserializeOwned;
use serde_json::Value;

pub use reply::{Reply, RoutingReply, UploadReply};
pub use routing::{RoutingRequest, SetupRoute};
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
