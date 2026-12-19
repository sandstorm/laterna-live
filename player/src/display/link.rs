//! macOS: a display link (CoreVideo) that counts a display's refreshes, as laterna-core's `DisplayRefreshes`.

use std::ffi::c_void;
use std::time::Duration;

use parking_lot::{Condvar, Mutex};

type Callback = extern "C" fn(*mut c_void, *const c_void, *const c_void, u64, *mut u64, *mut c_void) -> i32;
#[link(name = "CoreVideo", kind = "framework")]
extern "C" {
    fn CVDisplayLinkCreateWithCGDisplay(id: u32, out: *mut *mut c_void) -> i32;
    fn CVDisplayLinkSetOutputCallback(link: *mut c_void, f: Callback, ctx: *mut c_void) -> i32;
    fn CVDisplayLinkStart(link: *mut c_void) -> i32;
    fn CVDisplayLinkStop(link: *mut c_void) -> i32;
    fn CVDisplayLinkRelease(link: *mut c_void);
}

#[derive(Default)]
struct Refreshes {
    n: Mutex<u64>,
    came: Condvar,
}

impl Refreshes {
    /// Until `n` refreshes after `last` (at once if they have passed), and how many more than `n` it were: those
    /// showed the old picture again. None: none came (the display sleeps or is gone).
    fn wait(&self, last: &mut u64, n: u64) -> Option<u64> {
        let due = *last + n;
        let mut now = self.n.lock();
        self.came.wait_while_for(&mut now, |now| *now < due, Duration::from_millis(150));
        *last = *now;
        now.checked_sub(due)
    }
}

extern "C" fn refreshed(_: *mut c_void, _: *const c_void, _: *const c_void, _: u64, _: *mut u64, ctx: *mut c_void) -> i32 {
    let r = unsafe { &*(ctx as *const Refreshes) };
    *r.n.lock() += 1;
    r.came.notify_all();
    0
}

/// Waits for a display's refreshes without GL. A swap that waits for them holds ANGLE's lock meanwhile, and every
/// other thread's GL calls wait with it.
pub struct Link {
    raw: *mut c_void,
    /// never freed (a few bytes per link): the callback may still run while the link ends
    refreshes: &'static Refreshes,
    last: u64,
}

impl Link {
    pub fn new(id: u32) -> Option<Link> {
        let mut raw = std::ptr::null_mut();
        if unsafe { CVDisplayLinkCreateWithCGDisplay(id, &mut raw) } != 0 || raw.is_null() {
            return None;
        }
        let refreshes: &'static Refreshes = Box::leak(Box::default());
        let link = Link { raw, refreshes, last: 0 };
        let context = refreshes as *const Refreshes as *mut c_void;
        let ok = unsafe { CVDisplayLinkSetOutputCallback(raw, refreshed, context) == 0 && CVDisplayLinkStart(raw) == 0 };
        ok.then_some(link)
    }

    /// See `Refreshes::wait`.
    pub fn wait(&mut self, n: u64) -> Option<u64> {
        self.refreshes.wait(&mut self.last, n)
    }
}

impl laterna_core::ports::DisplayRefreshes for Link {
    fn wait(&mut self, n: u64) -> Option<u64> {
        Link::wait(self, n)
    }
}

/// laterna-core's `OpenRefreshes`: a display link.
pub fn open_refreshes(id: u32) -> Option<Box<dyn laterna_core::ports::DisplayRefreshes>> {
    Link::new(id).map(|l| Box::new(l) as Box<dyn laterna_core::ports::DisplayRefreshes>)
}

impl Drop for Link {
    fn drop(&mut self) {
        unsafe {
            CVDisplayLinkStop(self.raw);
            CVDisplayLinkRelease(self.raw);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_refreshes_without_a_new_picture() {
        let r = Refreshes::default();
        let mut last = 0;
        let come = |n| *r.n.lock() += n;
        come(1);
        assert_eq!(r.wait(&mut last, 1), Some(0), "in time");
        come(3);
        assert_eq!(r.wait(&mut last, 1), Some(2), "two were missed");
        come(2);
        assert_eq!(r.wait(&mut last, 2), Some(0), "a picture every second refresh");
        assert_eq!(r.wait(&mut last, 1), None, "the display sleeps");
    }
}
