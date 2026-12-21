//! The ME's frames for the multiview: a ring of program and preview textures at the multiview's tile size.

use std::sync::Arc;

use laterna_base_gl::GLuint;

use crate::source::frame_ring::{FrameRing, RING};

/// The ME's frames for the multiview: a `FrameRing` (its flag: the frame has a preview).
pub struct Frames {
    /// the ME's frame size
    pub width: i32,
    pub height: i32,
    /// the program textures' size (the multiview's tile size) and the preview textures' (twice that: a timeline's preview
    /// fills the multiview)
    pub program_size: (i32, i32),
    pub preview_size: (i32, i32),
    /// per slot: (program texture, preview texture), shared with the multiview's context
    pub textures: [(GLuint, GLuint); RING],
    pub ring: FrameRing,
    /// how far the ME got (`timing::Lap::last`)
    pub mark: Arc<std::sync::atomic::AtomicU64>,
}

/// The width of a multiview tile at most.
pub const TILE_W: i32 = 640;

/// The size for frames of `w` x `h` in the multiview: at most `widest` wide, same aspect.
pub(super) fn shrunk_size(w: i32, h: i32, widest: i32) -> (i32, i32) {
    if w <= widest {
        (w, h)
    } else {
        (widest, ((h as i64 * widest as i64) / w.max(1) as i64).max(1) as i32)
    }
}
