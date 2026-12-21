//! The ME's frames for the multiview: a ring of program and preview textures at the multiview's tile size.

use std::sync::Arc;
use std::sync::atomic::AtomicU32;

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
    /// the multiview takes every this many frames (set by it; 0: nobody looks at it): the ME writes its tiles only for those, the
    /// live picture comes first
    pub stride: AtomicU32,
}

/// The width of a multiview tile in the multiview's layout (it draws its picture up to MAX_SCALE times that).
pub const TILE_W: i32 = 640;

/// How many times its layout's size the multiview draws at most (a large window).
pub const MAX_SCALE: i32 = 3;

/// The size for frames of `w` x `h` in the multiview: at most `widest` wide, same aspect.
pub(super) fn shrunk_size(w: i32, h: i32, widest: i32) -> (i32, i32) {
    if w <= widest {
        (w, h)
    } else {
        (widest, ((h as i64 * widest as i64) / w.max(1) as i64).max(1) as i32)
    }
}
