//! The display an output window is on: its mode (size, refresh rate, scaling) against the show's, and macOS's power
//! saving while a show runs.
//!
//! When an output goes fullscreen, its display is switched to the show's mode (1920 x 1080 without scaling, at the
//! show's frame rate) if it has one, and back when the output closes; macOS puts it back itself when the process ends.
//! The main display and a laptop's own are never switched: the operator works there. Linux: nothing here does anything.

/// A display mode: points, pixels (more than the points: scaled, "HiDPI") and refresh rate (0: unknown).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mode {
    pub size: (u64, u64),
    pub pixels: (u64, u64),
    pub hz: f64,
}

impl std::fmt::Display for Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} × {}", self.pixels.0, self.pixels.1)?;
        if self.hz > 0.0 {
            write!(f, " at {} Hz", rate(self.hz))?;
        }
        if self.pixels != self.size {
            write!(f, ", scaled")?;
        }
        Ok(())
    }
}

/// "50", "59.94"
fn rate(hz: f64) -> String {
    let r = (hz * 100.0).round() / 100.0;
    format!("{}", r)
}

use laterna_core::clock::Rate;
use laterna_core::me::refreshes;

/// The size an output's display should have: full HD, or the ME's if that is larger.
pub fn wanted_size((w, h): (i32, i32)) -> (u64, u64) {
    if w > 1920 || h > 1080 { (w as u64, h as u64) } else { (1920, 1080) }
}

/// The mode for a show at `fps`: that size without scaling, a frame lasting the fewest whole refreshes, the rate
/// closest to the show's.
fn pick(modes: &[Mode], size: (u64, u64), fps: Rate) -> Option<usize> {
    let mut fit: Vec<(u32, f64, usize)> = modes
        .iter()
        .enumerate()
        .filter(|(_, m)| m.size == size && m.pixels == size)
        .filter_map(|(i, m)| refreshes(m.hz, fps).map(|n| (n, (m.hz - n as f64 * fps.fps()).abs(), i)))
        .collect();
    fit.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    fit.first().map(|f| f.2)
}

/// What is wrong with the display for a show at `fps`. `own`: the operator's display (only its rate counts).
fn advice(m: &Mode, own: bool, mirrored: bool, size: (u64, u64), fps: Rate) -> Option<String> {
    let mut v = vec![];
    if m.hz > 0.0 && refreshes(m.hz, fps).is_none() {
        v.push(format!("it refreshes at {} Hz, the show is set to {} fps: set it to {} Hz", rate(m.hz), fps, fps));
    }
    if !own {
        if m.pixels != m.size {
            v.push(format!("it is scaled (HiDPI): set it to {} × {} without scaling", size.0, size.1));
        } else if m.pixels != size {
            v.push(format!("it runs at {} × {}, not {} × {}", m.pixels.0, m.pixels.1, size.0, size.1));
        }
    }
    if mirrored {
        v.push("it is mirrored: extend the displays instead".into());
    }
    (!v.is_empty()).then(|| v.join("; "))
}

#[cfg(target_os = "macos")]
pub use mac::*;

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use core_graphics::display::{CGConfigureOption, CGDisplay, CGDisplayMode};

    /// kDisplayModeInterlacedFlag (IOKit)
    const INTERLACED: u32 = 0x40;

    fn mode(m: &CGDisplayMode) -> Mode {
        Mode { size: (m.width(), m.height()), pixels: (m.pixel_width(), m.pixel_height()), hz: m.refresh_rate() }
    }

    /// The display's modes. Not core-graphics' own all_display_modes (0.23): it frees the list and with it the modes it
    /// returns, so dropping them crashes.
    fn modes(id: u32) -> Vec<CGDisplayMode> {
        use core_graphics::display::{CFArrayGetCount, CFArrayGetValueAtIndex, CFRelease, CGDisplayCopyAllDisplayModes, CGDisplayModeRetain};
        use foreign_types::ForeignType;
        unsafe {
            let list = CGDisplayCopyAllDisplayModes(id, std::ptr::null());
            if list.is_null() {
                return vec![];
            }
            let modes = (0..CFArrayGetCount(list))
                .map(|i| {
                    // the list's: retained, as the CGDisplayMode releases it when dropped
                    let m = CFArrayGetValueAtIndex(list, i) as *mut _;
                    CGDisplayModeRetain(m);
                    CGDisplayMode::from_ptr(m)
                })
                .collect();
            CFRelease(list as *const _);
            modes
        }
    }

    /// How many modes the display has (a test: they are freed once).
    #[cfg(test)]
    pub fn mode_count(id: u32) -> usize {
        modes(id).iter().map(mode).count()
    }

    fn own(d: &CGDisplay) -> bool {
        d.is_main() || d.is_builtin()
    }

    /// A display switched to the show's mode; dropped, it gets its old one back.
    pub struct Switched {
        id: u32,
        was: CGDisplayMode,
    }

    impl Drop for Switched {
        fn drop(&mut self) {
            let _ = set(self.id, &self.was);
        }
    }

    fn set(id: u32, m: &CGDisplayMode) -> Result<(), String> {
        let d = CGDisplay::new(id);
        let failed = |e| format!("display mode: error {}", e);
        let c = d.begin_configuration().map_err(failed)?;
        if let Err(e) = d.configure_display_with_display_mode(&c, m) {
            let _ = d.cancel_configuration(&c);
            return Err(failed(e));
        }
        d.complete_configuration(&c, CGConfigureOption::ConfigureForAppOnly).map_err(failed)
    }

    pub fn current(id: u32) -> Option<Mode> {
        CGDisplay::new(id).display_mode().map(|m| mode(&m))
    }

    /// Switches the display to the show's mode; None: it has that mode already, has none that fits, or is the
    /// operator's.
    pub fn switch(id: u32, size: (u64, u64), fps: Rate) -> Result<Option<Switched>, String> {
        let d = CGDisplay::new(id);
        let Some(was) = d.display_mode() else { return Ok(None) };
        if own(&d) || d.is_in_mirror_set() {
            return Ok(None);
        }
        let modes: Vec<CGDisplayMode> = modes(id).into_iter().filter(|m| m.io_flags() & INTERLACED == 0).collect();
        let Some(to) = pick(&modes.iter().map(mode).collect::<Vec<_>>(), size, fps).map(|i| &modes[i]) else { return Ok(None) };
        if mode(to) == mode(&was) {
            return Ok(None);
        }
        set(id, to)?;
        Ok(Some(Switched { id, was }))
    }

    impl Switched {
        /// After `old`: dropped, the display gets the mode it had before both.
        pub fn after(mut self, mut old: Switched) -> Switched {
            if old.id == self.id {
                std::mem::swap(&mut self.was, &mut old.was);
                std::mem::forget(old);
            }
            self
        }
    }

    /// The operator asks for it: the display's picture as it is, at a refresh rate that fits `fps` (also their own
    /// display's).
    pub fn set_rate(id: u32, fps: Rate) -> Result<Switched, String> {
        let was = CGDisplay::new(id).display_mode().ok_or("no such display")?;
        let now = mode(&was);
        let to = modes(id)
            .into_iter()
            .filter(|m| m.io_flags() & INTERLACED == 0 && (mode(m).size, mode(m).pixels) == (now.size, now.pixels))
            .filter_map(|m| Some((refreshes(mode(&m).hz, fps)?, m)))
            .min_by_key(|(n, _)| *n)
            .ok_or(format!("it has no refresh rate for {} fps at this size", fps))?
            .1;
        set(id, &to)?;
        Ok(Switched { id, was })
    }

    /// What is wrong with the display now.
    pub fn check(id: u32, size: (u64, u64), fps: Rate) -> Option<String> {
        let d = CGDisplay::new(id);
        advice(&mode(&d.display_mode()?), own(&d), d.is_in_mirror_set(), size, fps)
    }

    use std::ffi::c_void;
    use parking_lot::{Condvar, Mutex};
    use std::time::Duration;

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

    extern "C" fn refreshed(_: *mut c_void, _: *const c_void, _: *const c_void, _: u64, _: *mut u64, ctx: *mut c_void) -> i32 {
        let r = unsafe { &*(ctx as *const Refreshes) };
        *r.n.lock() += 1;
        r.came.notify_all();
        0
    }

    /// Waits for a display's refreshes without GL. A swap that waits for them holds ANGLE's lock meanwhile, and every
    /// other thread's GL calls wait with it.
    pub struct Link {
        pub id: u32,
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
            let link = Link { id, raw, refreshes, last: 0 };
            let ok = unsafe { CVDisplayLinkSetOutputCallback(raw, refreshed, refreshes as *const Refreshes as *mut c_void) == 0 && CVDisplayLinkStart(raw) == 0 };
            ok.then_some(link)
        }

        /// See `Refreshes::wait`.
        pub fn wait(&mut self, n: u64) -> Option<u64> {
            self.refreshes.wait(&mut self.last, n)
        }
    }

    impl laterna_core::output::DisplayRefreshes for Link {
        fn wait(&mut self, n: u64) -> Option<u64> {
            Link::wait(self, n)
        }
    }

    /// laterna-core's `OpenRefreshes`: a display link.
    pub fn open_refreshes(id: u32) -> Option<Box<dyn laterna_core::output::DisplayRefreshes>> {
        Link::new(id).map(|l| Box::new(l) as Box<dyn laterna_core::output::DisplayRefreshes>)
    }

    impl Drop for Link {
        fn drop(&mut self) {
            unsafe {
                CVDisplayLinkStop(self.raw);
                CVDisplayLinkRelease(self.raw);
            }
        }
    }

    /// Until the process ends: no display or system sleep, and no App Nap (macOS slows down an app whose windows are
    /// covered).
    pub fn stay_awake() {
        use objc2::runtime::AnyObject;
        use objc2::{class, msg_send};
        const USER_INITIATED: u64 = 0x00FF_FFFF; // includes "no idle system sleep"
        const LATENCY_CRITICAL: u64 = 0xFF_0000_0000;
        const NO_DISPLAY_SLEEP: u64 = 1 << 40;
        unsafe {
            let why: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: c"live show output".as_ptr()];
            let info: *mut AnyObject = msg_send![class!(NSProcessInfo), processInfo];
            let activity: *mut AnyObject = msg_send![info, beginActivityWithOptions: USER_INITIATED | LATENCY_CRITICAL | NO_DISPLAY_SLEEP, reason: why];
            // the activity lasts as long as this object: for good
            let _: *mut AnyObject = msg_send![activity, retain];
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn stay_awake() {}

/// How to wait for a display's refreshes, where that is possible (macOS: a display link).
pub fn refresh_waiter() -> Option<laterna_core::output::OpenRefreshes> {
    #[cfg(target_os = "macos")]
    return Some(open_refreshes);
    #[cfg(not(target_os = "macos"))]
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(fps: f64) -> Rate {
        Rate::from_fps(fps).unwrap()
    }

    fn m(size: (u64, u64), k: u64, hz: f64) -> Mode {
        Mode { size, pixels: (size.0 * k, size.1 * k), hz }
    }
    const HD: (u64, u64) = (1920, 1080);

    #[test]
    fn picks_the_shows_mode() {
        let modes = [m(HD, 2, 50.0), m((3840, 2160), 1, 50.0), m(HD, 1, 60.0), m(HD, 1, 59.94), m(HD, 1, 100.0), m(HD, 1, 50.0), m((1280, 720), 1, 50.0)];
        assert_eq!(pick(&modes, HD, r(50.0)), Some(5), "not scaled, not twice the rate");
        assert_eq!(pick(&modes, HD, r(60.0)), Some(2));
        assert_eq!(pick(&modes, HD, r(59.94)), Some(3));
        assert_eq!(pick(&modes, HD, r(30.0)), Some(2), "each frame twice");
        assert_eq!(pick(&modes, HD, r(24.0)), None);
        assert_eq!(pick(&modes, wanted_size((3840, 2160)), r(50.0)), Some(1));
        assert_eq!(wanted_size((768, 256)), HD, "a wall's processor gets full HD");
    }

    #[test]
    fn says_what_is_wrong() {
        assert_eq!(advice(&m(HD, 1, 50.0), false, false, HD, r(50.0)), None);
        assert_eq!(advice(&m(HD, 1, 59.94), false, false, HD, r(60.0)), None);
        assert!(advice(&m(HD, 1, 60.0), false, false, HD, r(50.0)).unwrap().contains("60 Hz, the show is set to 50 fps"));
        assert!(advice(&m(HD, 2, 50.0), false, false, HD, r(50.0)).unwrap().contains("scaled"));
        assert!(advice(&m((1280, 720), 1, 50.0), false, false, HD, r(50.0)).unwrap().contains("1280 × 720, not 1920 × 1080"));
        assert!(advice(&m(HD, 1, 50.0), false, true, HD, r(50.0)).unwrap().contains("mirrored"));
        // a laptop's own display: its size is the operator's matter, its rate may be unknown
        assert_eq!(advice(&m((1728, 1117), 2, 0.0), true, false, HD, r(50.0)), None);
        assert!(advice(&m((1728, 1117), 2, 120.0), true, false, HD, r(50.0)).is_some());
        assert_eq!(m(HD, 2, 59.94006).to_string(), "3840 × 2160 at 59.94 Hz, scaled");
    }

    /// The macOS calls themselves, reading only (the main display is never switched).
    #[cfg(target_os = "macos")]
    #[test]
    fn asks_macos() {
        let id = core_graphics::display::CGDisplay::main().id;
        println!("main display: {:?}, {:?}", current(id).map(|m| m.to_string()), check(id, HD, r(50.0)));
        assert!(switch(id, HD, r(50.0)).unwrap().is_none());
        let n = mode_count(id);
        println!("{} modes", n);
        assert!((0..20).all(|_| mode_count(id) == n));
        stay_awake();
        // (no display in a sandbox: no link)
        if let Some(mut l) = Link::new(id) {
            let t = std::time::Instant::now();
            let came = (0..5).filter(|_| l.wait(1).is_some()).count();
            println!("{} refreshes in {:?}", came, t.elapsed());
        }
    }
}
