//! Frames handed from one thread's GL context to others': `frame_ring` (a `FrameRing` of four, from a source to the MEs
//! that use it and from an ME to the multiview), `me_frames` (`Frames`: an ME's program and preview frames for the
//! multiview, at its tiles' size).

mod frame_ring;
mod me_frames;

pub use frame_ring::{FrameRing, RING};
pub(crate) use me_frames::shrunk_size;
pub use me_frames::{Frames, MAX_SCALE, TILE_W};
