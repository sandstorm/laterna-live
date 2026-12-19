//! GPU time of a range of GL commands, without waiting: a timer query (EXT_disjoint_timer_query) per range, read
//! a frame or two later once the GPU has the result. Sampled: only every `SAMPLE_EVERY`th frame of a context is
//! measured (enough for per-second means; the other frames issue no query calls at all). One timer per range and context; ranges of one context must
//! not overlap (one TIME_ELAPSED query at a time).
//!
//! On ANGLE/Metal (checked with `gpu-probe` on an M4 Max) the results follow the load with a floor of about
//! 0.3 ms per range: good to see which patch or stage takes the frame, not for fractions of a millisecond.
//! Off with `LATERNA_GPU_TIMING=0`, and where the extension or its counter is missing.

use std::ffi::c_void;
use std::time::Duration;

use laterna_base_gl::{GLenum, GLint, GLuint, Gl, OffscreenGlContext};

const TIME_ELAPSED: GLenum = 0x88BF;
const QUERY_COUNTER_BITS: GLenum = 0x8864;
const QUERY_RESULT: GLenum = 0x8866;
const QUERY_RESULT_AVAILABLE: GLenum = 0x8867;
const GPU_DISJOINT: GLenum = 0x8FBB;

/// Queries in flight per timer: results come 1-2 frames late; with all of them pending a range goes unmeasured.
const RING: usize = 4;

/// Frames per measured frame (60 fps: about 7 samples a second).
const SAMPLE_EVERY: u32 = 8;

#[derive(Clone, Copy)]
struct Fns {
    gen: unsafe extern "C" fn(i32, *mut GLuint),
    del: unsafe extern "C" fn(i32, *const GLuint),
    begin: unsafe extern "C" fn(GLenum, GLuint),
    end: unsafe extern "C" fn(GLenum),
    get_u32: unsafe extern "C" fn(GLuint, GLenum, *mut u32),
    get_u64: unsafe extern "C" fn(GLuint, GLenum, *mut u64),
}

impl Fns {
    /// None when this context cannot time itself (or LATERNA_GPU_TIMING=0).
    fn load(h: &OffscreenGlContext) -> Option<Fns> {
        if std::env::var("LATERNA_GPU_TIMING").is_ok_and(|v| v == "0") {
            return None;
        }
        if !h.gl.string(laterna_base_gl::EXTENSIONS).split_whitespace().any(|e| e == "GL_EXT_disjoint_timer_query") {
            return None;
        }
        let p = |n: &str| Some(h.proc_address(n)).filter(|f| !f.is_null());
        unsafe {
            let get_iv: unsafe extern "C" fn(GLenum, GLenum, *mut GLint) = std::mem::transmute::<*mut c_void, _>(p("glGetQueryivEXT")?);
            let mut bits = 0;
            get_iv(TIME_ELAPSED, QUERY_COUNTER_BITS, &mut bits);
            if bits == 0 {
                return None;
            }
            Some(Fns {
                gen: std::mem::transmute::<*mut c_void, _>(p("glGenQueries")?),
                del: std::mem::transmute::<*mut c_void, _>(p("glDeleteQueries")?),
                begin: std::mem::transmute::<*mut c_void, _>(p("glBeginQuery")?),
                end: std::mem::transmute::<*mut c_void, _>(p("glEndQuery")?),
                get_u32: std::mem::transmute::<*mut c_void, _>(p("glGetQueryObjectuiv")?),
                get_u64: std::mem::transmute::<*mut c_void, _>(p("glGetQueryObjectui64vEXT")?),
            })
        }
    }
}

/// The GPU timers of one context: `n` ranges (e.g. the stages of an ME's frame).
pub struct GpuTimers {
    f: Fns,
    ids: Vec<[GLuint; RING]>,
    /// per range: the ring slots begun and not yet read, oldest first (slot indexes)
    pending: Vec<[u8; RING]>,
    count: Vec<u8>,
    next: Vec<u8>,
    /// the range whose query is open
    open: Option<usize>,
    /// frames seen (`poll` once per frame): every SAMPLE_EVERY-th is measured
    frame: u32,
}

impl GpuTimers {
    /// None when the context has no usable timer queries.
    pub fn new(h: &OffscreenGlContext, n: usize) -> Option<GpuTimers> {
        let f = Fns::load(h)?;
        let mut ids = vec![[0; RING]; n];
        for r in ids.iter_mut() {
            unsafe { (f.gen)(RING as i32, r.as_mut_ptr()) };
        }
        Some(GpuTimers { f, ids, pending: vec![[0; RING]; n], count: vec![0; n], next: vec![0; n], open: None, frame: 0 })
    }

    /// Starts range `r` in a sampled frame (skipped while all its queries are still pending, or another range is
    /// open).
    pub fn begin(&mut self, r: usize) {
        if !self.frame.is_multiple_of(SAMPLE_EVERY) || self.open.is_some() || self.count[r] as usize >= RING {
            return;
        }
        let slot = self.next[r];
        unsafe { (self.f.begin)(TIME_ELAPSED, self.ids[r][slot as usize]) };
        self.open = Some(r);
    }

    /// Ends range `r` (if it was begun).
    pub fn end(&mut self, r: usize) {
        if self.open != Some(r) {
            return;
        }
        unsafe { (self.f.end)(TIME_ELAPSED) };
        self.open = None;
        let slot = self.next[r];
        self.pending[r][self.count[r] as usize] = slot;
        self.count[r] += 1;
        self.next[r] = (slot + 1) % RING as u8;
    }

    /// Once per frame, before its ranges: the finished results since the last poll, the time per range (summed; None:
    /// nothing new), without waiting. A disjoint (the GPU's clock changed) drops what was pending.
    pub fn poll(&mut self, g: &Gl, out: &mut [Option<Duration>]) {
        self.frame = self.frame.wrapping_add(1);
        out.iter_mut().for_each(|o| *o = None);
        if self.count.iter().all(|c| *c == 0) {
            return;
        }
        let mut dis: GLint = 0;
        unsafe { (g.GetIntegerv)(GPU_DISJOINT, &mut dis) };
        for r in 0..self.ids.len() {
            while self.count[r] > 0 {
                let id = self.ids[r][self.pending[r][0] as usize];
                let mut avail = 0u32;
                unsafe { (self.f.get_u32)(id, QUERY_RESULT_AVAILABLE, &mut avail) };
                if avail == 0 {
                    break;
                }
                let mut ns = 0u64;
                unsafe { (self.f.get_u64)(id, QUERY_RESULT, &mut ns) };
                self.pending[r].copy_within(1.., 0);
                self.count[r] -= 1;
                if dis == 0 {
                    *out[r].get_or_insert(Duration::ZERO) += Duration::from_nanos(ns);
                }
            }
        }
    }

    pub fn delete(&mut self) {
        for r in &self.ids {
            unsafe { (self.f.del)(RING as i32, r.as_ptr()) };
        }
        self.ids.clear();
        self.count.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sampled: of 16 frames two are measured, and their results come in without waiting.
    #[test]
    fn sampled_ranges_report_without_waiting() {
        let _gl = laterna_base_gl::TEST_LOCK.lock();
        let h = OffscreenGlContext::new(64, 64).unwrap();
        let Some(mut t) = GpuTimers::new(&h, 2) else { return eprintln!("no timer queries here: skipped") };
        let g = &h.gl;
        let mut out = [None; 2];
        let mut got = 0;
        for _ in 0..16 {
            t.poll(g, &mut out);
            got += out.iter().flatten().count();
            t.begin(0);
            unsafe { (g.Clear)(0x4000) };
            t.end(0);
            t.begin(1);
            t.end(1);
        }
        assert_eq!(t.count.iter().map(|c| *c as usize).sum::<usize>() + got, 4, "two sampled frames, two ranges each");
        let start = std::time::Instant::now();
        while t.count.iter().any(|c| *c > 0) && start.elapsed().as_secs() < 5 {
            unsafe { (g.Flush)() };
            t.poll(g, &mut out);
            got += out.iter().flatten().count();
        }
        assert!(got >= 2, "results arrive");
        t.delete();
    }
}
