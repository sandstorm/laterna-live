//! How the rest of the show meets the music player: its `MusicCommand`s, the `MusicView` controllers see, and `MusicFiles`, the
//! port through which it knows its sound files.

mod command;
mod files;
mod view;

pub use command::MusicCommand;
pub use files::{MusicFile, MusicFiles};
pub use view::{MusicTransport, MusicView};
