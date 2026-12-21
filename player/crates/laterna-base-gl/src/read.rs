//! Pixels read back to the CPU. Everything that does goes through here (`Gl::read_pixels`, `pack::Readback`), because
//! ANGLE on Metal can hang for ever otherwise: glReadPixels into memory and glMapBufferRange wait for every command
//! buffer of the share group that was begun before, also for one another thread has begun and not committed yet. That
//! thread cannot commit it, as the one that waits holds the lock all GL calls need, and then every thread stands still.
//! So the thread first waits for a fence, without a GL call and without the GL turn. The fence alone is not enough: it
//! passes a moment before the bytes are there (black pixels, seen on macOS 27.3). glFinish then waits for exactly that;
//! as the context's work is done, it holds the lock for a moment only.

use std::ffi::c_void;
use std::time::{Duration, Instant};

use crate::{self as gl, without_turn, GLenum, GLuint, Gl};

pub(crate) const PIXEL_PACK_BUFFER: GLenum = 0x88EB;
pub(crate) const STREAM_READ: GLenum = 0x88E1;
const MAP_READ_BIT: GLenum = 0x0001;
const ALREADY_SIGNALED: GLenum = 0x911A;
const CONDITION_SATISFIED: GLenum = 0x911C;

/// How often a fence is looked at.
const LOOK: Duration = Duration::from_micros(100);
/// A GPU that takes longer for a picture has stopped.
const STOPPED: Duration = Duration::from_secs(5);

/// The GPU's work up to a moment.
pub(crate) struct GpuWork(*mut c_void);

impl GpuWork {
    /// What this context asked for so far; sent to the GPU.
    pub(crate) fn so_far(g: &Gl) -> GpuWork {
        unsafe {
            let fence = (g.FenceSync)(gl::SYNC_GPU_COMMANDS_COMPLETE, 0);
            (g.Flush)();
            GpuWork(fence)
        }
    }

    /// Waits until it is done and its bytes can be mapped, `limit` at most; whether it is. Nothing may be asked of the
    /// context in between: glFinish would wait for that with the lock held.
    pub(crate) fn wait(&self, g: &Gl, limit: Duration) -> bool {
        let until = Instant::now() + limit;
        loop {
            if matches!(unsafe { (g.ClientWaitSync)(self.0, 0, 0) }, ALREADY_SIGNALED | CONDITION_SATISFIED) {
                unsafe { (g.Finish)() };
                return true;
            }
            if Instant::now() >= until {
                return false;
            }
            without_turn(|| std::thread::sleep(LOOK));
        }
    }

    pub(crate) fn delete(self, g: &Gl) {
        unsafe { (g.DeleteSync)(self.0) }
    }
}

/// The first `size` bytes of `buffer`, which the GPU is done with, handed to `read`.
pub(crate) fn map(g: &Gl, buffer: GLuint, size: usize, read: impl FnOnce(&[u8])) {
    unsafe {
        (g.BindBuffer)(PIXEL_PACK_BUFFER, buffer);
        let bytes = (g.MapBufferRange)(PIXEL_PACK_BUFFER, 0, size as isize, MAP_READ_BIT) as *const u8;
        if !bytes.is_null() {
            read(std::slice::from_raw_parts(bytes, size));
            (g.UnmapBuffer)(PIXEL_PACK_BUFFER);
        }
        (g.BindBuffer)(PIXEL_PACK_BUFFER, 0);
    }
}

impl Gl {
    /// The pixels `[x, y, width, height]` of the framebuffer bound for reading, RGBA with a byte each, the bottom row
    /// first. Waits until the GPU has them.
    pub fn read_pixels(&self, area: [i32; 4]) -> Vec<u8> {
        self.read_now(area, gl::UNSIGNED_BYTE, 4)
    }

    /// `read_pixels` of a framebuffer with float colours.
    pub fn read_float_pixels(&self, area: [i32; 4]) -> Vec<f32> {
        self.read_now(area, gl::FLOAT, 16).chunks_exact(4).map(|bytes| f32::from_ne_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])).collect()
    }

    fn read_now(&self, [x, y, width, height]: [i32; 4], kind: GLenum, pixel_bytes: usize) -> Vec<u8> {
        let mut pixels = vec![0; width as usize * height as usize * pixel_bytes];
        let mut buffer = 0;
        unsafe {
            (self.GenBuffers)(1, &mut buffer);
            (self.BindBuffer)(PIXEL_PACK_BUFFER, buffer);
            (self.BufferData)(PIXEL_PACK_BUFFER, pixels.len() as isize, std::ptr::null(), STREAM_READ);
            (self.PixelStorei)(gl::PACK_ALIGNMENT, 1);
            (self.ReadPixels)(x, y, width, height, gl::RGBA, kind, std::ptr::null_mut());
            (self.BindBuffer)(PIXEL_PACK_BUFFER, 0);
        }
        let work = GpuWork::so_far(self);
        if work.wait(self, STOPPED) {
            map(self, buffer, pixels.len(), |bytes| pixels.copy_from_slice(bytes));
        }
        work.delete(self);
        unsafe { (self.DeleteBuffers)(1, &buffer) };
        pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::{Readback, RING};
    use crate::{OffscreenGlContext, RenderTarget};

    /// Another thread's context has begun work and not sent it. (Without the fence this test never ends.)
    #[test]
    fn unsent_work_of_another_context_does_not_hang_a_read() {
        let _gl = crate::TEST_LOCK.lock();
        let ctx = OffscreenGlContext::new(16, 16).unwrap();
        let group = ctx.share_group();
        let (begun, has_begun) = std::sync::mpsc::channel();
        let (read, has_read) = std::sync::mpsc::channel::<()>();
        let other = std::thread::spawn(move || {
            let other = OffscreenGlContext::new_shared(&group, 16, 16).unwrap();
            let target = RenderTarget::new(&other.gl, 16, 16).unwrap();
            unsafe {
                (other.gl.BindFramebuffer)(gl::FRAMEBUFFER, target.fbo);
                (other.gl.Clear)(gl::COLOR_BUFFER_BIT);
                other.bind_default();
                (other.gl.Clear)(gl::COLOR_BUFFER_BIT);
            }
            begun.send(()).unwrap();
            let _ = has_read.recv();
            target.delete(&other.gl);
            other.destroy();
        });
        has_begun.recv().unwrap();
        // (large: the GPU is still busy with it when it is asked for)
        let (g, size) = (&ctx.gl, 2048);
        let target = RenderTarget::new(g, size, size).unwrap();
        let mut readback = Readback::new(g, size, size);
        let green = |bytes: &[u8]| bytes[..4] == [0, 255, 0, 255] && bytes[bytes.len() - 4..] == [0, 255, 0, 255];
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, target.fbo);
            (g.ClearColor)(0.0, 1.0, 0.0, 1.0);
            (g.Clear)(gl::COLOR_BUFFER_BIT);
        }
        assert!(green(&g.read_pixels([0, 0, size, size])));
        let mut frames = 0;
        for _ in 0..RING + 2 {
            readback.push(g, target.fbo, |bytes, _| frames += green(bytes) as usize);
        }
        assert_eq!(frames, 3);
        readback.delete(g);
        target.delete(g);
        read.send(()).unwrap();
        other.join().unwrap();
    }
}
