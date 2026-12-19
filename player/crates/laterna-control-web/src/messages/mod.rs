//! The UI's messages and requests as typed values (their JSON, and their TypeScript types, see `typescript.rs`),
//! each with the `Command` it becomes; and the replies. An error is the text the UI shows.
//!
//! - `operate`: Operate's `Message`s (`{"act": …}`, `{"param": …}`, …), `Act`;
//! - `beat`: `{"beat": …}`;
//! - `setup`: Setup's requests (a routing, the test image, the MEs, the DeckLink setup);
//! - `reply`: what a request is answered with.

mod beat;
mod operate;
mod reply;
mod setup;
#[cfg(test)]
mod tests;

use serde::de::DeserializeOwned;
use serde_json::Value;

pub use beat::{BeatMessage, SoundSettings};
pub use operate::{Act, Action, Message};
pub use reply::{Reply, RoutingReply, UploadReply};
pub use setup::{IdentifyRequestJson, MesRequest, OutputsRequest, RoutingRequest, WizardRequestJson};

/// `v` as a `T`; the error says what was expected (`what`).
pub fn read<T: DeserializeOwned>(v: &Value, what: &str) -> Result<T, String> {
    T::deserialize(v).map_err(|e| format!("{}: {}", what, e))
}
