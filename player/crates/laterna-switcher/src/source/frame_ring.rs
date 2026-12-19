//! A ring of four frames handed from one thread's GL context to others' (a source to the MEs that use it, an ME to the multiview),
//! synchronized on the GPU only: the producer fences each frame it writes and the consumer's GPU waits for that
//! fence before reading; the consumer fences its reads and the producer's GPU waits for that before writing the
//! frame again. No glFinish: on ANGLE a thread blocked in GL holds the lock every context of the share group
//! needs, so one waiting thread would stall all the others.
//!
//! The producer writes a frame that is neither the newest nor one being read; each consumer (a reader number: a
//! source shared by two MEs has two) reads the newest. With every frame busy the producer skips that frame.
//! Fences are waited on and deleted only under the mutex, so neither side deletes one the other is about to use.

use std::ffi::c_void;

use laterna_base_gl::{self as gl, Gl};
use parking_lot::Mutex;

pub const RING: usize = 4;

#[derive(Clone, Copy)]
struct Fence(*mut c_void);
// a GL sync object: shared by the contexts of the share group
unsafe impl Send for Fence {}

impl Fence {
    const NONE: Fence = Fence(std::ptr::null_mut());

    /// After this context's commands so far; flushed, so another context can wait for it.
    fn insert(g: &Gl) -> Fence {
        unsafe {
            let f = (g.FenceSync)(gl::SYNC_GPU_COMMANDS_COMPLETE, 0);
            (g.Flush)();
            Fence(f)
        }
    }
    /// This context's GPU waits for it (the CPU does not).
    fn wait(self, g: &Gl) {
        if !self.0.is_null() {
            unsafe { (g.WaitSync)(self.0, 0, gl::TIMEOUT_IGNORED) };
        }
    }
    fn delete(&mut self, g: &Gl) {
        if !self.0.is_null() {
            unsafe { (g.DeleteSync)(self.0) };
            self.0 = std::ptr::null_mut();
        }
    }
}

struct State {
    latest: Option<usize>,
    /// per reader: the frame it reads
    reading: Vec<Option<usize>>,
    /// per frame: the producer's frame is complete
    written: [Fence; RING],
    /// per reader, per frame: its reads are complete
    read: Vec<[Fence; RING]>,
    /// per frame: a flag the producer passes along (an ME: the frame has a preview)
    flag: [bool; RING],
    /// the producer is going: no frame is handed out any more
    closed: bool,
}

pub struct FrameRing {
    state: Mutex<State>,
}

impl Default for FrameRing {
    fn default() -> FrameRing {
        FrameRing { state: Mutex::new(State { latest: None, reading: vec![], written: [Fence::NONE; RING], read: vec![], flag: [false; RING], closed: false }) }
    }
}

impl FrameRing {
    /// Producer: the frame to write next, None when all are busy (skip this frame); the GPU waits until the
    /// consumers' last reads of it are done.
    pub fn begin_write(&self, g: &Gl) -> Option<usize> {
        let s = self.state.lock();
        let i = (0..RING).find(|i| Some(*i) != s.latest && !s.reading.contains(&Some(*i)))?;
        for r in &s.read {
            r[i].wait(g);
        }
        Some(i)
    }

    /// Producer: frame `i` is written (its commands are issued); it becomes the newest.
    pub fn publish(&self, g: &Gl, i: usize, flag: bool) {
        let f = Fence::insert(g);
        let mut s = self.state.lock();
        s.written[i].delete(g);
        s.written[i] = f;
        s.flag[i] = flag;
        s.latest = Some(i);
    }

    /// Consumer `reader`: the newest frame and its flag, marked as being read until `release`; the GPU waits until
    /// it is written. None before the first frame.
    pub fn acquire(&self, g: &Gl, reader: usize) -> Option<(usize, bool)> {
        let mut s = self.state.lock();
        if s.closed {
            return None;
        }
        let i = s.latest?;
        if s.reading.len() <= reader {
            s.reading.resize(reader + 1, None);
            s.read.resize(reader + 1, [Fence::NONE; RING]);
        }
        s.reading[reader] = Some(i);
        s.written[i].wait(g);
        Some((i, s.flag[i]))
    }

    /// Consumer `reader`: the reads of the acquired frame are issued.
    pub fn release(&self, g: &Gl, reader: usize) {
        let f = Fence::insert(g);
        let mut s = self.state.lock();
        if let Some(i) = s.reading.get_mut(reader).and_then(|r| r.take()) {
            s.read[reader][i].delete(g);
            s.read[reader][i] = f;
        } else {
            let mut f = f;
            f.delete(g);
        }
    }

    /// The producer is going (its textures go next): waits until no consumer reads a frame (a second at most), then
    /// hands out none any more. Without a GL turn held: a consumer releases with one.
    pub fn close(&self) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(1);
        loop {
            let mut s = self.state.lock();
            if s.reading.iter().all(|r| r.is_none()) || std::time::Instant::now() >= until {
                s.closed = true;
                return;
            }
            drop(s);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// Deletes the fences (the producer, at the end).
    pub fn delete(&self, g: &Gl) {
        let mut s = self.state.lock();
        for f in s.written.iter_mut() {
            f.delete(g);
        }
        for r in s.read.iter_mut() {
            for f in r.iter_mut() {
                f.delete(g);
            }
        }
    }
}
