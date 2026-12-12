//! Blackmagic DeckLink output (SDI/HDMI playout) through native/decklink_shim.cpp.
//!
//! `--decklink <device>[:<mode>][:fill|key|fillkey|internal][:psf]`, repeatable (psf: 1080p as segmented frames instead of true progressive):
//!   device   index or part of the display name (see `decklink-list`)
//!   mode     DeckLink mode name ("1080p50", "2160p25", "1080i59.94") or four-character code ("Hp50"); default 1080p50
//!   fill     colour only (default; alpha ignored by the card)
//!   key      alpha as grey: with a second --decklink … :fill on another device/connector, fill + key on two outputs
//!   fillkey  the card's external keyer: fill and key on its two connectors from one BGRA frame (needs a device or
//!            profile with external keying)
//!   internal the card's internal keyer (keys over its input)
//!
//! Frames are read back asynchronously (PBO ring, two frames of latency, no GPU stall) and scheduled on the card,
//! which blocks the render loop when its queue is full: in `play --no-window` the card's clock paces the patch.
//! The pixels go out as the patch rendered them (WebGL canvas semantics, premultiplied alpha).

use std::ffi::{c_char, c_int, c_long, c_void, CStr, CString};

use crate::gl::{self, GLenum, GLuint, Headless};
use crate::output::Output;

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
    fn cn_dl_output_stats(h: *mut c_void, completed: *mut u64, late: *mut u64, dropped: *mut u64);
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
    fps: f64,
    readback: Option<PboReadback>,
    grouped: bool,
}

impl DeckLinkOutput {
    /// Opens the output described by a `--decklink` value.
    pub fn open(spec: &str) -> Result<DeckLinkOutput, String> {
        Self::open_grouped(spec, 0, false)
    }

    /// Opens several outputs; without a keyer they share a playback group and start on the same frame (devices
    /// of one card; others start one after another).
    pub fn open_all(specs: &[&str]) -> Result<Vec<DeckLinkOutput>, String> {
        let group = if specs.len() > 1 { 1 } else { 0 };
        let mut outs = vec![];
        for (i, spec) in specs.iter().enumerate() {
            let o = Self::open_grouped(spec, group, i == 0)?;
            if group > 0 && !o.grouped && !spec.contains("fillkey") && !spec.contains("internal") {
                eprintln!("warning: --decklink {}: no synchronized start on this device; outputs may be a frame apart", spec);
            }
            outs.push(o);
        }
        Ok(outs)
    }

    fn open_grouped(spec: &str, group: c_int, leader: bool) -> Result<DeckLinkOutput, String> {
        // right after another player stopped (Ctrl+C), the driver may hold the output for a moment
        let mut tries = 0;
        loop {
            match Self::open_once(spec, group, leader) {
                Err(e) if e.contains("in use") && tries < 10 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(200));
                }
                r => return r,
            }
        }
    }

    fn open_once(spec: &str, group: c_int, leader: bool) -> Result<DeckLinkOutput, String> {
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
        Ok(DeckLinkOutput {
            handle,
            name: spec.to_string(),
            key_only: kind == "key",
            width: w as i32,
            height: h as i32,
            fps: if dur > 0 { scale as f64 / dur as f64 } else { 0.0 },
            readback: None,
            grouped: grouped != 0,
        })
    }
}

impl DeckLinkOutput {
    /// Frame size of the mode.
    pub fn size_cpu(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    pub fn fps_cpu(&self) -> f64 {
        self.fps
    }

    /// Schedules a CPU frame (BGRA, top row first); blocks while the card's queue is full.
    pub fn send_cpu(&mut self, bgra: &[u8], stride: usize) -> Result<(), String> {
        match unsafe { cn_dl_output_frame(self.handle, bgra.as_ptr(), stride as c_long, 0, self.key_only as c_int) } {
            0 => Ok(()),
            n => Err(format!("--decklink {}: scheduling a frame failed ({})", self.name, n)),
        }
    }
}

impl Output for DeckLinkOutput {
    fn present(&mut self, h: &Headless, src: GLuint, _index: u64) -> Result<(), String> {
        if h.width != self.width || h.height != self.height {
            return Err(format!(
                "--decklink {}: the patch renders {}x{}, the mode is {}x{} (leave out --width/--height)",
                self.name, h.width, h.height, self.width, self.height
            ));
        }
        let rb = self.readback.get_or_insert_with(|| PboReadback::new(h));
        let (handle, key_only) = (self.handle, self.key_only);
        let mut result = 0;
        rb.push(h, src, |bgra, stride| result = unsafe { cn_dl_output_frame(handle, bgra.as_ptr(), stride as c_long, 1, key_only as c_int) });
        match result {
            0 => Ok(()),
            1 => Err(format!("--decklink {}: the card stopped taking frames", self.name)),
            n => Err(format!("--decklink {}: scheduling a frame failed ({})", self.name, n)),
        }
    }

    fn close(&mut self, h: &Headless) {
        if let Some(rb) = self.readback.take() {
            rb.delete(h);
        }
    }

    fn frame_rate(&self) -> Option<f64> {
        Some(self.fps)
    }

    fn size(&self) -> Option<(i32, i32)> {
        Some((self.width, self.height))
    }
}

impl Drop for DeckLinkOutput {
    fn drop(&mut self) {
        let (mut done, mut late, mut dropped) = (0, 0, 0);
        unsafe {
            cn_dl_output_stats(self.handle, &mut done, &mut late, &mut dropped);
            cn_dl_output_close(self.handle);
        }
        eprintln!("decklink {}: {} frames out, {} late, {} dropped", self.name, done, late, dropped);
    }
}

// ---- asynchronous readback ------------------------------------------------------------------------------

const PIXEL_PACK_BUFFER: GLenum = 0x88EB;
const STREAM_READ: GLenum = 0x88E1;
const MAP_READ_BIT: GLenum = 0x0001;
const BGRA_EXT: GLenum = 0x80E1;
const RING: usize = 3;

/// Reads frames into a ring of pixel-pack buffers and hands each one out RING-1 frames later, when the GPU has
/// long finished it. BGRA straight from GL when the driver has EXT_read_format_bgra (ANGLE, Mesa), else RGBA
/// swizzled on the CPU. Rows stay bottom-up (GL order).
pub struct PboReadback {
    pbos: [GLuint; RING],
    pushed: u64,
    bgra: bool,
    size: usize,
    scratch: Vec<u8>,
}

impl PboReadback {
    pub fn new(h: &Headless) -> PboReadback {
        let size = (h.width * h.height * 4) as usize;
        let bgra = h.gl.string(gl::EXTENSIONS).split(' ').any(|e| e == "GL_EXT_read_format_bgra");
        let mut pbos = [0; RING];
        unsafe {
            (h.gl.GenBuffers)(RING as i32, pbos.as_mut_ptr());
            for &b in &pbos {
                (h.gl.BindBuffer)(PIXEL_PACK_BUFFER, b);
                (h.gl.BufferData)(PIXEL_PACK_BUFFER, size as isize, std::ptr::null(), STREAM_READ);
            }
            (h.gl.BindBuffer)(PIXEL_PACK_BUFFER, 0);
        }
        PboReadback { pbos, pushed: 0, bgra, size, scratch: vec![] }
    }

    /// Starts reading the current frame; calls `sink(bgra, stride)` with the frame from RING-1 frames ago.
    pub fn push(&mut self, h: &Headless, src: GLuint, mut sink: impl FnMut(&[u8], usize)) {
        let g = &h.gl;
        let stride = h.width as usize * 4;
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, src);
            (g.PixelStorei)(gl::PACK_ALIGNMENT, 1);
            (g.BindBuffer)(PIXEL_PACK_BUFFER, self.pbos[(self.pushed % RING as u64) as usize]);
            let fmt = if self.bgra { BGRA_EXT } else { gl::RGBA };
            (g.ReadPixels)(0, 0, h.width, h.height, fmt, gl::UNSIGNED_BYTE, std::ptr::null_mut());
            self.pushed += 1;
            if self.pushed >= RING as u64 {
                let ready = self.pbos[(self.pushed % RING as u64) as usize]; // the oldest one
                (g.BindBuffer)(PIXEL_PACK_BUFFER, ready);
                let p = (g.MapBufferRange)(PIXEL_PACK_BUFFER, 0, self.size as isize, MAP_READ_BIT) as *const u8;
                if !p.is_null() {
                    let px = std::slice::from_raw_parts(p, self.size);
                    if self.bgra {
                        sink(px, stride);
                    } else {
                        self.scratch.clear();
                        self.scratch.extend(px.chunks_exact(4).flat_map(|c| [c[2], c[1], c[0], c[3]]));
                        sink(&self.scratch, stride);
                    }
                    (g.UnmapBuffer)(PIXEL_PACK_BUFFER);
                }
            }
            (g.BindBuffer)(PIXEL_PACK_BUFFER, 0);
        }
    }

    pub fn delete(self, h: &Headless) {
        unsafe { (h.gl.DeleteBuffers)(RING as i32, self.pbos.as_ptr()) }
    }
}
