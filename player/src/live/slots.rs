//! Three frame slots handed from one thread's GL context to another's (a source to its bus, a bus to the UI),
//! synchronized on the GPU only: the producer fences each frame it writes and the consumer's GPU waits for that
//! fence before reading; the consumer fences its reads and the producer's GPU waits for that before writing the
//! slot again. No glFinish: on ANGLE a thread blocked in GL holds the lock every context of the share group
//! needs, so one waiting thread would stall all the others.
//!
//! The producer writes a slot that is neither the newest nor the one being read; the consumer reads the newest.
//! Fences are waited on and deleted only under the mutex, so neither side deletes one the other is about to use.

use std::ffi::c_void;
use std::sync::Mutex;

use crate::gl::{self, Gl};

pub const SLOTS: usize = 3;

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
    reading: Option<usize>,
    /// per slot: the producer's frame is complete
    written: [Fence; SLOTS],
    /// per slot: the consumer's reads are complete
    read: [Fence; SLOTS],
    /// per slot: a flag the producer passes along (a bus: the slot has a preview)
    flag: [bool; SLOTS],
}

pub struct Slots {
    state: Mutex<State>,
}

impl Default for Slots {
    fn default() -> Slots {
        Slots { state: Mutex::new(State { latest: None, reading: None, written: [Fence::NONE; SLOTS], read: [Fence::NONE; SLOTS], flag: [false; SLOTS] }) }
    }
}

impl Slots {
    /// Producer: the slot to write next; the GPU waits until the consumer's last reads of it are done.
    pub fn begin_write(&self, g: &Gl) -> usize {
        let s = self.state.lock().unwrap();
        let i = (0..SLOTS).find(|i| Some(*i) != s.latest && Some(*i) != s.reading).unwrap_or(0);
        s.read[i].wait(g);
        i
    }

    /// Producer: slot `i` is written (its commands are issued); it becomes the newest.
    pub fn publish(&self, g: &Gl, i: usize, flag: bool) {
        let f = Fence::insert(g);
        let mut s = self.state.lock().unwrap();
        s.written[i].delete(g);
        s.written[i] = f;
        s.flag[i] = flag;
        s.latest = Some(i);
    }

    /// Consumer: the newest slot and its flag, marked as being read until `release`; the GPU waits until it is
    /// written. None before the first frame.
    pub fn acquire(&self, g: &Gl) -> Option<(usize, bool)> {
        let mut s = self.state.lock().unwrap();
        let i = s.latest?;
        s.reading = Some(i);
        s.written[i].wait(g);
        Some((i, s.flag[i]))
    }

    /// Consumer: the reads of the acquired slot are issued.
    pub fn release(&self, g: &Gl) {
        let f = Fence::insert(g);
        let mut s = self.state.lock().unwrap();
        if let Some(i) = s.reading.take() {
            s.read[i].delete(g);
            s.read[i] = f;
        } else {
            let mut f = f;
            f.delete(g);
        }
    }

    /// Deletes the fences (the producer, at the end).
    pub fn delete(&self, g: &Gl) {
        let mut s = self.state.lock().unwrap();
        for i in 0..SLOTS {
            s.written[i].delete(g);
            s.read[i].delete(g);
        }
    }
}
