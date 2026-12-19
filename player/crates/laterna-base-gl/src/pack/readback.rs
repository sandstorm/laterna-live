//! `Readback`: RGBA8 frames read into a ring of pixel-pack buffers, handed out when the GPU is long done.

use crate::{self as gl, GLenum, GLuint, Gl};

const PIXEL_PACK_BUFFER: GLenum = 0x88EB;
const STREAM_READ: GLenum = 0x88E1;
const MAP_READ_BIT: GLenum = 0x0001;
pub const RING: usize = 3;

/// Reads RGBA8 frames into a ring of pixel-pack buffers and hands each one out RING-1 frames later, when the GPU
/// has long finished it (no stall). Rows in GL order (bottom-up).
pub struct Readback {
    pbos: [GLuint; RING],
    pushed: u64,
    width: i32,
    height: i32,
}

impl Readback {
    pub fn new(g: &Gl, width: i32, height: i32) -> Readback {
        let size = (width * height * 4) as isize;
        let mut pbos = [0; RING];
        unsafe {
            (g.GenBuffers)(RING as i32, pbos.as_mut_ptr());
            for &b in &pbos {
                (g.BindBuffer)(PIXEL_PACK_BUFFER, b);
                (g.BufferData)(PIXEL_PACK_BUFFER, size, std::ptr::null(), STREAM_READ);
            }
            (g.BindBuffer)(PIXEL_PACK_BUFFER, 0);
        }
        Readback { pbos, pushed: 0, width, height }
    }

    /// Starts reading framebuffer `src`; calls `sink(rgba, stride)` with the frame from RING-1 pushes ago.
    pub fn push(&mut self, g: &Gl, src: GLuint, mut sink: impl FnMut(&[u8], usize)) {
        let stride = self.width as usize * 4;
        let size = stride * self.height as usize;
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, src);
            (g.PixelStorei)(gl::PACK_ALIGNMENT, 1);
            (g.BindBuffer)(PIXEL_PACK_BUFFER, self.pbos[(self.pushed % RING as u64) as usize]);
            (g.ReadPixels)(0, 0, self.width, self.height, gl::RGBA, gl::UNSIGNED_BYTE, std::ptr::null_mut());
            self.pushed += 1;
            if self.pushed >= RING as u64 {
                let ready = self.pbos[(self.pushed % RING as u64) as usize]; // the oldest one
                (g.BindBuffer)(PIXEL_PACK_BUFFER, ready);
                let p = (g.MapBufferRange)(PIXEL_PACK_BUFFER, 0, size as isize, MAP_READ_BIT) as *const u8;
                if !p.is_null() {
                    sink(std::slice::from_raw_parts(p, size), stride);
                    (g.UnmapBuffer)(PIXEL_PACK_BUFFER);
                }
            }
            (g.BindBuffer)(PIXEL_PACK_BUFFER, 0);
        }
    }

    pub fn delete(&self, g: &Gl) {
        unsafe { (g.DeleteBuffers)(RING as i32, self.pbos.as_ptr()) }
    }
}
