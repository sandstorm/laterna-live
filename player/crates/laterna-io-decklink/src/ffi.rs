//! The C ABI of native/decklink_shim.cpp and thin safe wrappers over it. Nothing else in the crate calls `cn_dl_*`.

use std::ffi::{c_char, c_int, c_long, c_void, CStr, CString};

extern "C" {
    fn cn_dl_free(p: *mut c_void);
    fn cn_dl_driver_version() -> *mut c_char;
    fn cn_dl_list() -> *mut c_char;
    fn cn_dl_describe() -> *mut c_char;
    fn cn_dl_set_profile(index: c_int, id: *const c_char, err: *mut c_char, errlen: c_int) -> c_int;
    fn cn_dl_output_open(
        selector: *const c_char, mode: *const c_char, keying: c_int, psf: c_int, frames: c_int, group: c_int, leader: c_int,
        err: *mut c_char, errlen: c_int, width: *mut c_long, height: *mut c_long, duration: *mut i64, scale: *mut i64,
        grouped: *mut c_int,
    ) -> *mut c_void;
    fn cn_dl_output_frame(h: *mut c_void, src: *const u8, stride: c_long, bottom_up: c_int, key_only: c_int) -> c_int;
    fn cn_dl_output_packed(h: *mut c_void, src: *const u8, stride: c_long) -> c_int;
    fn cn_dl_output_wait(h: *mut c_void);
    fn cn_dl_output_format(h: *mut c_void, rec601: *mut c_int) -> c_int;
    fn cn_dl_output_stats(h: *mut c_void, completed: *mut u64, late: *mut u64, dropped: *mut u64);
    fn cn_dl_output_result(h: *mut c_void) -> u32;
    fn cn_dl_output_close(h: *mut c_void);
}

/// A string the shim allocated, copied and freed.
fn take_string(p: *mut c_char) -> String {
    unsafe {
        let s = CStr::from_ptr(p).to_string_lossy().into_owned();
        cn_dl_free(p as *mut c_void);
        s
    }
}

/// The text of an error buffer the shim filled.
fn error_text(err: &[c_char]) -> String {
    unsafe { CStr::from_ptr(err.as_ptr()) }.to_string_lossy().into_owned()
}

/// The driver's API version; empty without a driver.
pub(crate) fn driver_version() -> String {
    take_string(unsafe { cn_dl_driver_version() })
}

/// The devices and their output modes as tab-separated lines ("device\t…", "mode\t…").
pub(crate) fn list() -> String {
    take_string(unsafe { cn_dl_list() })
}

/// The card's devices and profiles as tab-separated lines ("device\t…", "profile\t…").
pub(crate) fn describe() -> String {
    take_string(unsafe { cn_dl_describe() })
}

/// Switches the card the device belongs to to another profile ("4dhd", "2dfd", …).
pub(crate) fn set_profile(device: usize, id: &str) -> Result<(), String> {
    let id = CString::new(id).map_err(|e| e.to_string())?;
    let mut err = vec![0 as c_char; 256];
    match unsafe { cn_dl_set_profile(device as c_int, id.as_ptr(), err.as_mut_ptr(), err.len() as c_int) } {
        0 => Ok(()),
        _ => Err(error_text(&err)),
    }
}

/// How many frames a card holds: the one it shows and those that wait. Each waiting one is a frame of delay, and as much longer a
/// frame may take to render before the card has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardFrames(i32);

impl Default for CardFrames {
    fn default() -> CardFrames {
        CardFrames(3)
    }
}

impl std::str::FromStr for CardFrames {
    type Err = String;

    fn from_str(text: &str) -> Result<CardFrames, String> {
        text.parse().ok().filter(|frames| (2..=8).contains(frames)).map(CardFrames).ok_or_else(|| "2 to 8 frames".into())
    }
}

/// What `CardOutput::open` asks the shim for.
pub(crate) struct OpenRequest<'a> {
    pub device: &'a str,
    pub mode: &'a str,
    /// 0 none, 1 the external keyer (fill + key), 2 the internal keyer
    pub keying: i32,
    pub psf: bool,
    pub frames: CardFrames,
    /// outputs with the same group number > 0 start on the same frame
    pub group: i32,
    /// the group's first output, which starts it
    pub leader: bool,
}

/// What the card answered when it opened.
pub(crate) struct Opened {
    pub output: CardOutput,
    pub width: i32,
    pub height: i32,
    /// the mode's frame duration over its time scale; 0 when unknown
    pub duration: i64,
    pub scale: i64,
    /// joined the playback group
    pub grouped: bool,
}

/// One open output of a card, closed when it is dropped.
pub(crate) struct CardOutput(*mut c_void);

// the SDK's output calls are thread-safe, and the shim guards what they share
unsafe impl Send for CardOutput {}
unsafe impl Sync for CardOutput {}

impl Drop for CardOutput {
    fn drop(&mut self) {
        unsafe { cn_dl_output_close(self.0) }
    }
}

/// The card did not take a frame (the shim's return codes 2-4).
pub(crate) enum Refusal {
    NoMemory,
    NotTaken,
    NotStarted,
}

impl Refusal {
    fn from_code(code: c_int) -> Refusal {
        match code {
            3 => Refusal::NotTaken,
            4 => Refusal::NotStarted,
            _ => Refusal::NoMemory,
        }
    }
}

/// Why scheduling a frame failed.
pub(crate) enum SendError {
    /// the card stopped taking frames (code 1)
    Stopped,
    Refused(Refusal),
}

fn send_result(code: c_int) -> Result<(), SendError> {
    match code {
        0 => Ok(()),
        1 => Err(SendError::Stopped),
        n => Err(SendError::Refused(Refusal::from_code(n))),
    }
}

impl CardOutput {
    pub(crate) fn open(request: &OpenRequest) -> Result<Opened, String> {
        let device = CString::new(request.device).map_err(|e| e.to_string())?;
        let mode = CString::new(request.mode).map_err(|e| e.to_string())?;
        let mut err = vec![0 as c_char; 512];
        let (mut width, mut height, mut duration, mut scale, mut grouped) = (0 as c_long, 0 as c_long, 0i64, 0i64, 0 as c_int);
        let handle = unsafe {
            cn_dl_output_open(
                device.as_ptr(), mode.as_ptr(), request.keying, request.psf as c_int, request.frames.0, request.group,
                request.leader as c_int, err.as_mut_ptr(), err.len() as c_int, &mut width, &mut height, &mut duration,
                &mut scale, &mut grouped,
            )
        };
        if handle.is_null() {
            return Err(error_text(&err));
        }
        Ok(Opened {
            output: CardOutput(handle),
            width: width as i32,
            height: height as i32,
            duration,
            scale,
            grouped: grouped != 0,
        })
    }

    /// The pixel format the card takes in its mode: Some(rec601) for 8-bit YUV 4:2:2, None for BGRA.
    pub(crate) fn yuv_format(&self) -> Option<bool> {
        let mut rec601 = 0;
        match unsafe { cn_dl_output_format(self.0, &mut rec601) } {
            1 => Some(rec601 != 0),
            _ => None,
        }
    }

    /// Schedules a BGRA frame, top row first (`key_only`: its alpha as grey); blocks while the queue is full.
    pub(crate) fn send_bgra(&self, bgra: &[u8], stride: usize, key_only: bool) -> Result<(), SendError> {
        send_result(unsafe { cn_dl_output_frame(self.0, bgra.as_ptr(), stride as c_long, 0, key_only as c_int) })
    }

    /// Schedules a frame already in the card's pixel format; blocks while the queue is full.
    pub(crate) fn send_packed(&self, frame: &[u8], stride: usize) -> Result<(), SendError> {
        send_result(unsafe { cn_dl_output_packed(self.0, frame.as_ptr(), stride as c_long) })
    }

    /// Waits until the card has room for a frame (not for long: a card that stopped is noticed by the next `send_packed`).
    pub(crate) fn wait_for_room(&self) {
        unsafe { cn_dl_output_wait(self.0) }
    }

    /// The SDK's result code of the last call that failed.
    pub(crate) fn last_result(&self) -> u32 {
        unsafe { cn_dl_output_result(self.0) }
    }

    /// Frames (completed, late, dropped) so far.
    pub(crate) fn stats(&self) -> (u64, u64, u64) {
        let (mut done, mut late, mut dropped) = (0, 0, 0);
        unsafe { cn_dl_output_stats(self.0, &mut done, &mut late, &mut dropped) };
        (done, late, dropped)
    }
}
