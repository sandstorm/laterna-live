//! Blackmagic DeckLink output (SDI / HDMI playout) as laterna-core's `Output`, through native/decklink_shim.cpp; and
//! the wizard that finds out how a card is cabled (`wizard`).
//!
//! A `DeckLinkOutput` (output.rs) is opened from a spec (spec.rs), packs each frame on the GPU (packing.rs) and
//! schedules it on the card; the last output of a group then waits until the cards have room for the next one. ffi.rs is the only file that talks
//! to the shim.

#![cfg(any(target_os = "macos", target_os = "linux"))]

mod devices;
mod ffi;
mod output;
mod packing;
mod spec;
pub mod wizard;

pub use devices::{devices, driver_version, Device, Mode, Pixels};
pub use ffi::CardFrames;
pub use output::DeckLinkOutput;
