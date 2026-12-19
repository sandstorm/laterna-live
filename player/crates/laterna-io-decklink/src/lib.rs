//! Blackmagic DeckLink output (SDI / HDMI playout) as laterna-core's `Output`, through native/decklink_shim.cpp; and
//! the wizard that finds out how a card is cabled (`wizard`).
//!
//! A `DeckLinkOutput` (output.rs) is opened from a spec (spec.rs), packs each frame on the GPU (packing.rs) and hands
//! it to its group's sender thread (sender.rs), which schedules it on the card. ffi.rs is the only file that talks
//! to the shim.

#![cfg(any(target_os = "macos", target_os = "linux"))]

mod devices;
mod ffi;
mod output;
mod packing;
mod sender;
mod spec;
pub mod wizard;

pub use devices::{driver_version, list, specs};
pub use output::DeckLinkOutput;
