//! `OutSurface`: an ME's output window, made on the window system's thread and presented by the ME's.

use std::sync::atomic::{AtomicU64, Ordering};

use laterna_base_gl::WindowSurface;
use laterna_core::ports::OpenRefreshes;
use parking_lot::Mutex;

use crate::clock::FrameRate;

/// An ME's output window (HDMI): made on the thread that owns the windows, presented by the ME thread, so the
/// program reaches the display at the ME's pace whatever that thread does.
pub struct OutSurface {
    pub surface: WindowSurface,
    /// the window's size in pixels (w << 32 | h), kept current by the windows' thread
    pub(super) size: AtomicU64,
    /// its display's refresh rate in mHz (0: unknown), kept current by the windows' thread
    pub(super) refresh_mhz: AtomicU64,
    /// its display's system id (0: unknown)
    pub(super) display: std::sync::atomic::AtomicU32,
    /// how to wait for its display's refreshes, where that is possible
    pub(super) open_refreshes: Option<OpenRefreshes>,
    /// what is wrong with its display's mode, as the windows' thread sees it
    pub(super) advice: Mutex<Option<String>>,
}

impl OutSurface {
    pub fn new(surface: WindowSurface, open_refreshes: Option<OpenRefreshes>) -> OutSurface {
        OutSurface {
            surface,
            size: AtomicU64::new(0),
            refresh_mhz: AtomicU64::new(0),
            display: Default::default(),
            open_refreshes,
            advice: Mutex::new(None),
        }
    }
    pub fn set_display(&self, id: u32) {
        self.display.store(id, Ordering::Relaxed);
    }
    /// Its display and how to wait for that one's refreshes, if both are known.
    pub(in crate::me) fn refreshes(&self) -> Option<(u32, OpenRefreshes)> {
        let id = self.display.load(Ordering::Relaxed);
        self.open_refreshes.filter(|_| id != 0).map(|o| (id, o))
    }
    /// Notes what is wrong with the display; whether that is new.
    pub fn set_advice(&self, a: Option<String>) -> bool {
        let mut now = self.advice.lock();
        let new = *now != a;
        *now = a;
        new
    }
    pub fn advice(&self) -> Option<String> {
        self.advice.lock().clone()
    }
    pub fn set_refresh(&self, mhz: u32) {
        self.refresh_mhz.store(mhz as u64, Ordering::Relaxed);
    }
    /// The display's refresh rate (0: unknown).
    pub fn hz(&self) -> f64 {
        self.refresh_mhz.load(Ordering::Relaxed) as f64 / 1000.0
    }
    /// Swaps at every n-th refresh, so a 120 Hz display shows a 60 fps ME without rendering twice as often.
    pub(in crate::me) fn interval(&self, rate: FrameRate) -> i32 {
        let hz = self.hz();
        if hz <= 0.0 {
            return 1;
        }
        ((hz / rate.fps()).round() as i32).max(1)
    }
    pub fn set_size(&self, w: u32, h: u32) {
        self.size.store((w as u64) << 32 | h as u64, Ordering::Relaxed);
    }
    pub(in crate::me) fn size(&self) -> (i32, i32) {
        let v = self.size.load(Ordering::Relaxed);
        ((v >> 32) as i32, (v & 0xffff_ffff) as i32)
    }
}
