//! `Readback`: RGBA8 frames read into a ring of pixel-pack buffers, handed out when the GPU is done.

use std::time::Duration;

use crate::read::{map, GpuWork, PIXEL_PACK_BUFFER, STREAM_READ};
use crate::{self as gl, GLuint, Gl};

pub const RING: usize = 3;

/// A frame the GPU is not done with after this long is left out: the ME goes on.
const LATE: Duration = Duration::from_millis(100);

/// Reads RGBA8 frames into a ring of pixel-pack buffers and hands each one out RING-1 frames later. Each push
/// waits until the GPU is done, the only safe moment to map one (see read.rs). Rows in GL order (bottom-up).
pub struct Readback {
    buffers: [GLuint; RING],
    pushed: usize,
    width: i32,
    height: i32,
}

impl Readback {
    pub fn new(g: &Gl, width: i32, height: i32) -> Readback {
        let size = (width * height * 4) as isize;
        let mut buffers = [0; RING];
        unsafe {
            (g.GenBuffers)(RING as i32, buffers.as_mut_ptr());
            for &b in &buffers {
                (g.BindBuffer)(PIXEL_PACK_BUFFER, b);
                (g.BufferData)(PIXEL_PACK_BUFFER, size, std::ptr::null(), STREAM_READ);
            }
            (g.BindBuffer)(PIXEL_PACK_BUFFER, 0);
        }
        Readback { buffers, pushed: 0, width, height }
    }

    /// Starts reading framebuffer `src`; calls `sink(rgba, stride)` with the frame from RING-1 pushes ago (not at all if
    /// the GPU is late with it).
    pub fn push(&mut self, g: &Gl, src: GLuint, mut sink: impl FnMut(&[u8], usize)) {
        let stride = self.width as usize * 4;
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, src);
            (g.PixelStorei)(gl::PACK_ALIGNMENT, 1);
            (g.BindBuffer)(PIXEL_PACK_BUFFER, self.buffers[self.pushed % RING]);
            (g.ReadPixels)(0, 0, self.width, self.height, gl::RGBA, gl::UNSIGNED_BYTE, std::ptr::null_mut());
            (g.BindBuffer)(PIXEL_PACK_BUFFER, 0);
        }
        // everything asked for so far, the older frames too
        let work = GpuWork::so_far(g);
        let done = work.wait(g, LATE);
        work.delete(g);
        self.pushed += 1;
        if done && self.pushed >= RING {
            let oldest = self.buffers[self.pushed % RING];
            map(g, oldest, stride * self.height as usize, |bytes| sink(bytes, stride));
        }
    }

    pub fn delete(self, g: &Gl) {
        unsafe { (g.DeleteBuffers)(RING as i32, self.buffers.as_ptr()) }
    }
}
