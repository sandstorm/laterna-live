//! Sound. Live audio input: a capture stream (cpal) on a chosen device, mixed down to mono into a ring buffer that every
//! reader of the process shares. And its output: a device opened to write to (`Speaker`, speaker.rs), and sound files
//! decoded whole (`SoundFile`, sound_file.rs) and measured (`Loudness`, loudness.rs).
//!
//! `Feed` (feed.rs) is an input that this program writes.
//!
//! `input` / `select` (registry.rs) find or open an `AudioIn` (input.rs) by a device spec (spec.rs); device.rs opens
//! the cpal stream, whose callback writes into a `Sink` (sink.rs). A device that stops delivering is silent and is
//! opened again once it is back.

mod device;
mod feed;
mod input;
mod loudness;
mod node;
mod registry;
mod sink;
mod sound_file;
mod speaker;
mod spec;

pub use device::{devices, list};
pub use feed::Feed;
pub use input::AudioIn;
pub use loudness::Loudness;
pub use node::AudioNode;
pub use registry::{input, select, set_level, SPEC};
pub use sound_file::SoundFile;
pub use speaker::{Speaker, Speakers, SystemSpeakers};
