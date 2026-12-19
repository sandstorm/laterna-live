//! Blackmagic DeckLink output (SDI/HDMI playout) through native/decklink_shim.cpp, as a laterna-core `Output`; the
//! wizard that finds out how a card is cabled (`wizard`).
//!
//! A spec: `<device>[:<mode>][:fill|key|fillkey|internal][:psf]` (psf: 1080p as segmented frames instead of true progressive):
//!   device   index or part of the display name (see `list`)
//!   mode     DeckLink mode name ("1080p50", "2160p25", "1080i59.94") or four-character code ("Hp50"); default 1080p50
//!   fill     colour only (default; alpha ignored by the card)
//!   key      alpha as grey: with a second spec … :fill on another device/connector, fill + key on two outputs
//!   fillkey  the card's external keyer: fill and key on its two connectors from one BGRA frame (needs a device or
//!            profile with external keying)
//!   internal the card's internal keyer (keys over its input)
//!
//! Each frame is packed on the GPU into the card's pixel format (laterna_base_gl::pack: 8-bit YUV 4:2:2 without a keyer, BGRA
//! for the keyers; a key output gets the alpha as grey), read back asynchronously (PBO ring, two frames of
//! latency, no GPU stall) and handed to a sender thread, one per group of outputs opened together: it
//! schedules the frames on the cards in the order they came, so the outputs of a group stay in step and a card
//! waiting for room never holds up the rest of the render loop's frame. The sender takes one frame per output
//! ahead; when the cards' queues are full it waits, and so does the next `present`: the cards' clock still paces
//! the loop.
//! The pixels go out as they were rendered (WebGL canvas semantics, premultiplied alpha).

#![cfg(any(target_os = "macos", target_os = "linux"))]

use std::ffi::{c_char, c_int, c_long, c_void, CStr, CString};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::Arc;

use parking_lot::Mutex;

use laterna_base_gl::pack::{Format, Packer};
use laterna_base_gl::{OffscreenGlContext, GLuint};
use laterna_core::clock::Rate;
use laterna_core::output::{Output, OutputError};

pub mod wizard;

extern "C" {
    fn cn_dl_free(p: *mut c_void);
    fn cn_dl_driver_version() -> *mut c_char;
    fn cn_dl_list() -> *mut c_char;
    fn cn_dl_output_open(
        selector: *const c_char, mode: *const c_char, keying: c_int, psf: c_int, preroll: c_int, group: c_int, leader: c_int,
        err: *mut c_char, errlen: c_int, width: *mut c_long, height: *mut c_long, duration: *mut i64, scale: *mut i64,
        grouped: *mut c_int,
    ) -> *mut c_void;
    fn cn_dl_output_frame(h: *mut c_void, src: *const u8, stride: c_long, bottom_up: c_int, key_only: c_int) -> c_int;
    fn cn_dl_output_packed(h: *mut c_void, src: *const u8, stride: c_long) -> c_int;
    fn cn_dl_output_format(h: *mut c_void, rec601: *mut c_int) -> c_int;
    fn cn_dl_output_stats(h: *mut c_void, completed: *mut u64, late: *mut u64, dropped: *mut u64);
    fn cn_dl_output_result(h: *mut c_void) -> u32;
    fn cn_dl_output_close(h: *mut c_void);
}

fn take_string(p: *mut c_char) -> String {
    unsafe {
        let s = CStr::from_ptr(p).to_string_lossy().into_owned();
        cn_dl_free(p as *mut c_void);
        s
    }
}

/// The installed Desktop Video driver's API version, None without a driver.
pub fn driver_version() -> Option<String> {
    Some(take_string(unsafe { cn_dl_driver_version() })).filter(|v| !v.is_empty())
}

/// Devices and their output modes, as text.
pub fn list() -> String {
    take_string(unsafe { cn_dl_list() })
}

/// "<device>:<mode>" for every device and output mode (shell completion of --decklink).
pub fn specs() -> Vec<String> {
    let mut out = vec![];
    let mut dev = None;
    for line in list().lines() {
        if let Some((i, _)) = line.split_once(": ").filter(|_| !line.starts_with(' ')) {
            dev = Some(i.to_string());
        } else if let (Some(d), Some(mode)) = (&dev, line.split_whitespace().next()) {
            out.push(format!("{}:{}", d, mode));
        }
    }
    out
}

pub struct DeckLinkOutput {
    handle: *mut c_void,
    name: String,
    key_only: bool,
    width: i32,
    height: i32,
    rate: Option<Rate>,
    format: Format,
    packer: Option<Packer>,
    grouped: bool,
    sender: Arc<Sender>,
    back: Arc<Mutex<Back>>,
}

// the SDK's output calls are thread-safe, and the packer's GL objects are gone (`close`) before an output moves to
// the thread that closes the card (`retire`)
unsafe impl Send for DeckLinkOutput {}

/// A card handle that crosses to the sender thread (the SDK's output calls are thread-safe).
#[derive(Clone, Copy)]
struct Handle(*mut c_void);
unsafe impl Send for Handle {}

/// The card did not take a frame: what it was asked, and the SDK's answer.
fn refused(name: &str, step: c_int, handle: *mut c_void) -> String {
    let what = match step {
        3 => "it did not take a frame",
        4 => "it did not start playing",
        _ => "no memory for a frame",
    };
    format!("--decklink {}: {} (error {:08x})", name, what, unsafe { cn_dl_output_result(handle) })
}

/// What the sender thread hands back to an output: its spent buffers (reused: no 4 MB allocation per frame)
/// and the first error.
#[derive(Default)]
struct Back {
    pool: Vec<Vec<u8>>,
    err: Option<String>,
    /// the card did not take a frame: what is still queued for it is dropped (each frame would wait for the card
    /// again and hold up the group's other outputs)
    failed: bool,
}

enum Job {
    Frame { handle: Handle, name: String, buf: Vec<u8>, stride: usize, back: Arc<Mutex<Back>> },
    /// answers once every frame before it is scheduled
    Flush(std::sync::mpsc::Sender<()>),
}

/// The thread that schedules the frames of a group of outputs on their cards.
struct Sender {
    tx: Option<SyncSender<Job>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Sender {
    /// `outputs`: how many outputs send through it (the queue holds one frame of each).
    fn new(outputs: usize) -> Sender {
        let (tx, rx) = sync_channel::<Job>(outputs.max(1));
        let thread = std::thread::Builder::new()
            .name("decklink-send".into())
            .spawn(move || {
                for job in rx {
                    match job {
                        Job::Frame { handle, name, buf, stride, back } => {
                            let skip = back.lock().failed;
                            let r = if skip { 0 } else { unsafe { cn_dl_output_packed(handle.0, buf.as_ptr(), stride as c_long) } };
                            let mut b = back.lock();
                            if r != 0 {
                                b.failed = true;
                                b.err = Some(match r {
                                    1 => format!("--decklink {}: the card stopped taking frames", name),
                                    n => refused(&name, n, handle.0),
                                });
                            }
                            if b.pool.len() < 3 {
                                b.pool.push(buf);
                            }
                        }
                        Job::Flush(done) => {
                            let _ = done.send(());
                        }
                    }
                }
            })
            .ok();
        Sender { tx: Some(tx), thread }
    }

    fn send(&self, job: Job) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(job);
        }
    }

    fn flush(&self) {
        let (done, wait) = std::sync::mpsc::channel();
        self.send(Job::Flush(done));
        let _ = wait.recv();
    }
}

impl Drop for Sender {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl DeckLinkOutput {
    /// Opens the output described by a `--decklink` value.
    pub fn open(spec: &str) -> Result<DeckLinkOutput, String> {
        Self::open_grouped(spec, 0, false, Arc::new(Sender::new(1)))
    }

    /// Opens several outputs; without a keyer they share a playback group and start on the same frame (devices
    /// of one card; others start one after another).
    pub fn open_all(specs: &[&str]) -> Result<Vec<DeckLinkOutput>, String> {
        // a card that failed may still be closing: that would switch off the output opened here
        laterna_core::output::join_retired();
        let group = if specs.len() > 1 { 1 } else { 0 };
        let sender = Arc::new(Sender::new(specs.len()));
        let mut outs = vec![];
        for (i, spec) in specs.iter().enumerate() {
            let o = Self::open_grouped(spec, group, i == 0, sender.clone())?;
            if group > 0 && !o.grouped && !spec.contains("fillkey") && !spec.contains("internal") {
                eprintln!("warning: --decklink {}: no synchronized start on this device; outputs may be a frame apart", spec);
            }
            outs.push(o);
        }
        Ok(outs)
    }

    fn open_grouped(spec: &str, group: c_int, leader: bool, sender: Arc<Sender>) -> Result<DeckLinkOutput, String> {
        // right after another player stopped (Ctrl+C), the driver may hold the output for a moment
        let mut tries = 0;
        loop {
            match Self::open_once(spec, group, leader, sender.clone()) {
                Err(e) if e.contains("in use") && tries < 10 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(200));
                }
                r => return r,
            }
        }
    }

    fn open_once(spec: &str, group: c_int, leader: bool, sender: Arc<Sender>) -> Result<DeckLinkOutput, String> {
        let mut parts = spec.split(':');
        let device = parts.next().filter(|s| !s.is_empty()).unwrap_or("0");
        let mut mode = "1080p50";
        let mut kind = "fill";
        let mut psf = 0;
        for p in parts {
            match p {
                "fill" | "key" | "fillkey" | "internal" => kind = p,
                "psf" => psf = 1,
                "" => {}
                m => mode = m,
            }
        }
        let keying = match kind {
            "fillkey" => 1,
            "internal" => 2,
            _ => 0,
        };
        let (c_dev, c_mode) = (CString::new(device).map_err(|e| e.to_string())?, CString::new(mode).map_err(|e| e.to_string())?);
        let mut err = vec![0 as c_char; 512];
        let (mut w, mut h, mut dur, mut scale, mut grouped) = (0 as c_long, 0 as c_long, 0i64, 0i64, 0 as c_int);
        let handle = unsafe {
            cn_dl_output_open(
                c_dev.as_ptr(), c_mode.as_ptr(), keying, psf, 3, group, leader as c_int, err.as_mut_ptr(), err.len() as c_int,
                &mut w, &mut h, &mut dur, &mut scale, &mut grouped,
            )
        };
        if handle.is_null() {
            let msg = unsafe { CStr::from_ptr(err.as_ptr()) }.to_string_lossy().into_owned();
            return Err(format!("--decklink {}: {}", spec, msg));
        }
        let mut rec601 = 0;
        let format = match unsafe { cn_dl_output_format(handle, &mut rec601) } {
            1 => Format::Yuv422 { rec601: rec601 != 0 },
            _ => Format::Bgra,
        };
        Ok(DeckLinkOutput {
            handle,
            name: spec.to_string(),
            key_only: kind == "key",
            width: w as i32,
            height: h as i32,
            rate: (dur > 0 && scale > 0).then(|| Rate::new(scale as u32, dur as u32)),
            format,
            packer: None,
            grouped: grouped != 0,
            sender,
            back: Arc::default(),
        })
    }
}

impl DeckLinkOutput {
    /// Frame size of the mode.
    pub fn size_cpu(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    pub fn fps_cpu(&self) -> f64 {
        self.rate.map_or(0.0, Rate::fps)
    }

    /// Schedules a CPU frame (BGRA, top row first); blocks while the card's queue is full.
    pub fn send_cpu(&mut self, bgra: &[u8], stride: usize) -> Result<(), String> {
        match unsafe { cn_dl_output_frame(self.handle, bgra.as_ptr(), stride as c_long, 0, self.key_only as c_int) } {
            0 => Ok(()),
            n => Err(refused(&self.name, n, self.handle)),
        }
    }
}

impl Output for DeckLinkOutput {
    fn present(&mut self, h: &OffscreenGlContext, src: GLuint, _index: u64) -> Result<(), OutputError> {
        if h.width != self.width || h.height != self.height {
            return Err(OutputError::GiveUp(format!(
                "--decklink {}: the patch renders {}x{}, the mode is {}x{} (leave out --width/--height)",
                self.name, h.width, h.height, self.width, self.height
            )));
        }
        if let Some(e) = self.back.lock().err.take() {
            return Err(OutputError::Retry(e));
        }
        if self.packer.is_none() {
            self.packer = Some(Packer::new(&h.gl, self.width, self.height, self.format, self.key_only).map_err(OutputError::Reopen)?);
        }
        let packer = self.packer.as_mut().unwrap();
        let mut frame = None;
        let back = &self.back;
        packer.push(&h.gl, src, |bytes, stride| {
            let mut buf = back.lock().pool.pop().unwrap_or_default();
            buf.clear();
            buf.extend_from_slice(bytes);
            frame = Some((buf, stride));
        });
        if let Some((buf, stride)) = frame {
            let job = Job::Frame { handle: Handle(self.handle), name: self.name.clone(), buf, stride, back: self.back.clone() };
            self.sender.send(job);
        }
        Ok(())
    }

    fn close(&mut self, h: &OffscreenGlContext) {
        if let Some(p) = self.packer.take() {
            p.delete(&h.gl);
        }
    }

    fn retire(self: Box<Self>) {
        laterna_core::output::retire_on_thread(self);
    }

    fn frame_rate(&self) -> Option<Rate> {
        self.rate
    }

    fn size(&self) -> Option<(i32, i32)> {
        Some((self.width, self.height))
    }
}

impl Drop for DeckLinkOutput {
    fn drop(&mut self) {
        // the frames still queued for this card go out first
        self.sender.flush();
        let (mut done, mut late, mut dropped) = (0, 0, 0);
        unsafe {
            cn_dl_output_stats(self.handle, &mut done, &mut late, &mut dropped);
            cn_dl_output_close(self.handle);
        }
        eprintln!("decklink {}: {} frames out, {} late, {} dropped", self.name, done, late, dropped);
    }
}
