//! The ME's side of the multiview: each frame its program and preview shrunk into a slot of the ring of tiles
//! (`Frames`) the multiview reads from another context.

use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use laterna_base_gl::{self as gl, GLuint, RenderTarget};

use crate::source::frame_ring::{FrameRing, RING};
use super::frames::{shrunk_size, Frames, MAX_SCALE, TILE_W};

/// The ME's tiles for the multiview and the slot it writes this frame.
pub(super) struct MultiviewTiles {
    /// The ring shared with the multiview: the tiles' textures, which slot is newest and which are being read, the
    /// ME's progress. The switcher's handle of the ME holds it too.
    frames: Arc<Frames>,
    /// Per slot of the ring: the program and preview targets, made in this context at the tile size.
    tiles: Vec<Tile>,
    /// The preview composed at the ME's size (with the keys the next take shows) before it shrinks into its tile.
    pvw_full: RenderTarget,
    /// The slot this frame is written to: picked by `program` (neither the newest nor one being read; 0 when none
    /// is free), published by `publish`.
    slot: usize,
    /// frames since the multiview took one; whether it takes this one
    since: u32,
    is_due: bool,
}

/// One slot's targets.
struct Tile {
    program: RenderTarget,
    preview: RenderTarget,
}

impl MultiviewTiles {
    /// Tiles for frames of `width` x `height`; `mark`: the ME's progress, for the multiview's watchdog.
    pub(super) fn new(g: &gl::Gl, (width, height): (i32, i32), mark: Arc<AtomicU64>) -> Result<MultiviewTiles, String> {
        // (as large as the multiview draws them: a program tile MAX_SCALE x TILE_W wide, a timeline's preview twice that)
        let (program_size, preview_size) = (shrunk_size(width, height, MAX_SCALE * TILE_W), shrunk_size(width, height, MAX_SCALE * 2 * TILE_W));
        let mut tiles = vec![];
        for _ in 0..RING {
            let tile = Tile { program: RenderTarget::new(g, program_size.0, program_size.1)?, preview: RenderTarget::new(g, preview_size.0, preview_size.1)? };
            linear(g, tile.program.texture);
            linear(g, tile.preview.texture);
            tiles.push(tile);
        }
        let pvw_full = RenderTarget::new(g, width, height)?;
        let textures = std::array::from_fn(|i| (tiles[i].program.texture, tiles[i].preview.texture));
        unsafe { (g.Finish)() };
        let frames = Arc::new(Frames { width, height, program_size, preview_size, textures, ring: FrameRing::default(), mark, stride: 1.into() });
        Ok(MultiviewTiles { frames, tiles, pvw_full, slot: 0, since: 0, is_due: true })
    }

    /// The ring, for the multiview.
    pub(super) fn frames(&self) -> &Arc<Frames> {
        &self.frames
    }

    /// Whether the multiview takes this frame (it takes every `stride`-th, none while nobody looks at it): decided once a frame, before `program`.
    pub(super) fn next_frame(&mut self) {
        // (0: nobody looks at the multiview)
        let stride = self.frames.stride.load(std::sync::atomic::Ordering::Relaxed);
        self.since = (self.since + 1) % stride.max(1);
        self.is_due = stride > 0 && self.since == 0;
    }

    /// The multiview takes this frame: its tiles are written (else neither the preview is composed nor a tile written).
    pub(super) fn is_due(&self) -> bool {
        self.is_due
    }

    /// The program of this frame (`from`, a full frame) into a free slot, which this frame then writes.
    pub(super) fn program(&mut self, g: &gl::Gl, from: GLuint) {
        if !self.is_due {
            return;
        }
        self.slot = self.frames.ring.begin_write(g).unwrap_or(0);
        self.shrink(g, from, self.tiles[self.slot].program.fbo, self.frames.program_size);
    }

    /// Where the preview is composed at the ME's size, before `preview` shrinks it into the slot.
    pub(super) fn preview_target(&self) -> GLuint {
        self.pvw_full.fbo
    }

    /// The preview (composed into `preview_target`) into this frame's slot.
    pub(super) fn preview(&self, g: &gl::Gl) {
        self.shrink(g, self.pvw_full.fbo, self.tiles[self.slot].preview.fbo, self.frames.preview_size);
    }

    /// This frame's slot is the newest; `has_preview`: it has a preview.
    pub(super) fn publish(&self, g: &gl::Gl, has_preview: bool) {
        if !self.is_due {
            return;
        }
        self.frames.ring.publish(g, self.slot, has_preview);
    }

    /// The multiview lets go of the ME's frames (before their textures go).
    pub(super) fn close(&self) {
        self.frames.ring.close();
    }

    /// The GL objects deleted (the context current).
    pub(super) fn delete(&mut self, g: &gl::Gl) {
        self.frames.ring.delete(g);
        for tile in self.tiles.drain(..) {
            tile.program.delete(g);
            tile.preview.delete(g);
        }
        self.pvw_full.delete(g);
    }

    /// A full frame into a texture of `size`.
    fn shrink(&self, g: &gl::Gl, from: GLuint, to: GLuint, size: (i32, i32)) {
        let (width, height) = (self.frames.width, self.frames.height);
        let filter = if size == (width, height) { gl::NEAREST } else { gl::LINEAR };
        unsafe {
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, from);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, to);
            (g.BlitFramebuffer)(0, 0, width, height, 0, 0, size.0, size.1, gl::COLOR_BUFFER_BIT, filter as u32);
        }
    }
}

/// Bilinear filtering, for a texture that is drawn scaled.
fn linear(g: &gl::Gl, texture: GLuint) {
    unsafe {
        (g.BindTexture)(gl::TEXTURE_2D, texture);
        (g.TexParameteri)(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR);
        (g.TexParameteri)(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR);
        (g.BindTexture)(gl::TEXTURE_2D, 0);
    }
}
