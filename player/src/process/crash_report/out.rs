//! Text written from a signal handler: formatted into a buffer on the stack (no allocation, no lock), written with
//! `write(2)` to stderr, the log file and the supervisor's file.

use std::fmt;
use std::sync::atomic::{AtomicI32, Ordering};

/// The log file and the supervisor's file (-1: none).
static LOG: AtomicI32 = AtomicI32::new(-1);
static SUPERVISOR: AtomicI32 = AtomicI32::new(-1);

/// A crash also goes to this file: the log's.
pub fn also_to_log(fd: i32) {
    LOG.store(fd, Ordering::Relaxed);
}

pub fn also_to_supervisor(fd: i32) {
    SUPERVISOR.store(fd, Ordering::Relaxed);
}

/// A line at a time.
pub struct Out {
    buffer: [u8; 512],
    len: usize,
}

impl Out {
    pub fn new() -> Out {
        Out { buffer: [0; 512], len: 0 }
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(self.buffer.len()) {
            if self.len + chunk.len() > self.buffer.len() {
                self.flush();
            }
            self.buffer[self.len..self.len + chunk.len()].copy_from_slice(chunk);
            self.len += chunk.len();
        }
    }

    /// The line ends: written.
    pub fn end_line(&mut self) {
        self.bytes(b"\n");
        self.flush();
    }

    fn flush(&mut self) {
        for fd in [libc::STDERR_FILENO, LOG.load(Ordering::Relaxed), SUPERVISOR.load(Ordering::Relaxed)] {
            if fd >= 0 {
                unsafe { libc::write(fd, self.buffer.as_ptr().cast(), self.len) };
            }
        }
        self.len = 0;
    }
}

impl fmt::Write for Out {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.bytes(s.as_bytes());
        Ok(())
    }
}
