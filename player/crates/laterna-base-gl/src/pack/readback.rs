//! `Readback`: RGBA8 frames read into a pixel-pack buffer, handed out when the GPU is done.

use std::time::Duration;

use crate::read::{map, GpuWork, PIXEL_PACK_BUFFER, STREAM_READ};
use crate::{self as gl, GLuint, Gl};

/// A frame the GPU is not done with after this long is left out: the ME goes on.
const LATE: Duration = Duration::from_millis(100);

/// Reads RGBA8 frames of one size. Each push waits until the GPU is done, the only safe moment to map a buffer (see read.rs):
/// then the frame just drawn is there too, and none has to be handed out later. Rows in GL order (bottom-up).
pub struct Readback {
    buffer: GLuint,
    width: i32,
    height: i32,
}

impl Readback {
    pub fn new(g: &Gl, width: i32, height: i32) -> Readback {
        let mut buffer = 0;
        unsafe {
            (g.GenBuffers)(1, &mut buffer);
            (g.BindBuffer)(PIXEL_PACK_BUFFER, buffer);
            (g.BufferData)(PIXEL_PACK_BUFFER, (width * height * 4) as isize, std::ptr::null(), STREAM_READ);
            (g.BindBuffer)(PIXEL_PACK_BUFFER, 0);
        }
        Readback { buffer, width, height }
    }

    /// Reads framebuffer `src` and calls `sink(rgba, stride)` with it (not at all if the GPU is late with it).
    pub fn push(&mut self, g: &Gl, src: GLuint, mut sink: impl FnMut(&[u8], usize)) {
        let stride = self.width as usize * 4;
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, src);
            (g.PixelStorei)(gl::PACK_ALIGNMENT, 1);
            (g.BindBuffer)(PIXEL_PACK_BUFFER, self.buffer);
            (g.ReadPixels)(0, 0, self.width, self.height, gl::RGBA, gl::UNSIGNED_BYTE, std::ptr::null_mut());
            (g.BindBuffer)(PIXEL_PACK_BUFFER, 0);
        }
        let work = GpuWork::so_far(g);
        if work.wait(g, LATE) {
            map(g, self.buffer, stride * self.height as usize, |bytes| sink(bytes, stride));
        }
        work.delete(g);
    }

    pub fn delete(self, g: &Gl) {
        unsafe { (g.DeleteBuffers)(1, &self.buffer) }
    }
}
