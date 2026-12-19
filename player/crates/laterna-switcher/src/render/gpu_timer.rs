//! GPU time of a range of GL commands, without waiting: a timer query (EXT_disjoint_timer_query) per range, read a
//! frame or two later once the GPU has the result; only every `SAMPLE_EVERY`th frame is measured. Off with
//! `LATERNA_GPU_TIMING=0`, and where the extension or its counter is missing.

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

/// Frames per measured frame (60 fps: about 7 samples a second, enough for per-second means; the other frames issue no
/// query calls at all).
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
    fn load(context: &OffscreenGlContext) -> Option<Fns> {
        if std::env::var("LATERNA_GPU_TIMING").is_ok_and(|v| v == "0") {
            return None;
        }
        if !context.gl.string(laterna_base_gl::EXTENSIONS).split_whitespace().any(|extension| extension == "GL_EXT_disjoint_timer_query") {
            return None;
        }
        let proc = |name: &str| Some(context.proc_address(name)).filter(|f| !f.is_null());
        unsafe {
            let get_iv: unsafe extern "C" fn(GLenum, GLenum, *mut GLint) = std::mem::transmute::<*mut c_void, _>(proc("glGetQueryivEXT")?);
            let mut bits = 0;
            get_iv(TIME_ELAPSED, QUERY_COUNTER_BITS, &mut bits);
            if bits == 0 {
                return None;
            }
            Some(Fns {
                gen: std::mem::transmute::<*mut c_void, _>(proc("glGenQueries")?),
                del: std::mem::transmute::<*mut c_void, _>(proc("glDeleteQueries")?),
                begin: std::mem::transmute::<*mut c_void, _>(proc("glBeginQuery")?),
                end: std::mem::transmute::<*mut c_void, _>(proc("glEndQuery")?),
                get_u32: std::mem::transmute::<*mut c_void, _>(proc("glGetQueryObjectuiv")?),
                get_u64: std::mem::transmute::<*mut c_void, _>(proc("glGetQueryObjectui64vEXT")?),
            })
        }
    }
}

/// The GPU timers of one context: a number of ranges (e.g. the stages of an ME's frame). One timer per range;
/// ranges must not overlap (one TIME_ELAPSED query at a time).
///
/// On ANGLE/Metal (checked with `gpu-probe` on an M4 Max) the results follow the load with a floor of about 0.3 ms
/// per range: good to see which patch or stage takes the frame, not for fractions of a millisecond.
pub struct GpuTimers {
    fns: Fns,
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
    pub fn new(context: &OffscreenGlContext, ranges: usize) -> Option<GpuTimers> {
        let fns = Fns::load(context)?;
        let mut ids = vec![[0; RING]; ranges];
        for ring in ids.iter_mut() {
            unsafe { (fns.gen)(RING as i32, ring.as_mut_ptr()) };
        }
        Some(GpuTimers { fns, ids, pending: vec![[0; RING]; ranges], count: vec![0; ranges], next: vec![0; ranges], open: None, frame: 0 })
    }

    /// Starts range `range` in a sampled frame (skipped while all its queries are still pending, or another range is
    /// open).
    pub fn begin(&mut self, range: usize) {
        if !self.frame.is_multiple_of(SAMPLE_EVERY) || self.open.is_some() || self.count[range] as usize >= RING {
            return;
        }
        let slot = self.next[range];
        unsafe { (self.fns.begin)(TIME_ELAPSED, self.ids[range][slot as usize]) };
        self.open = Some(range);
    }

    /// Ends range `range` (if it was begun).
    pub fn end(&mut self, range: usize) {
        if self.open != Some(range) {
            return;
        }
        unsafe { (self.fns.end)(TIME_ELAPSED) };
        self.open = None;
        let slot = self.next[range];
        self.pending[range][self.count[range] as usize] = slot;
        self.count[range] += 1;
        self.next[range] = (slot + 1) % RING as u8;
    }

    /// Once per frame, before its ranges: the finished results since the last poll, the time per range (summed; None:
    /// nothing new), without waiting. A disjoint (the GPU's clock changed) drops what was pending.
    pub fn poll(&mut self, g: &Gl, out: &mut [Option<Duration>]) {
        self.frame = self.frame.wrapping_add(1);
        out.iter_mut().for_each(|time| *time = None);
        if self.count.iter().all(|count| *count == 0) {
            return;
        }
        let mut disjoint: GLint = 0;
        unsafe { (g.GetIntegerv)(GPU_DISJOINT, &mut disjoint) };
        for (range, time) in out.iter_mut().enumerate().take(self.ids.len()) {
            for ns in self.take_finished(range) {
                if disjoint == 0 {
                    *time.get_or_insert(Duration::ZERO) += Duration::from_nanos(ns);
                }
            }
        }
    }

    /// The results of range `range` the GPU has, oldest first (nanoseconds); their slots are free again.
    fn take_finished(&mut self, range: usize) -> Vec<u64> {
        let mut finished = vec![];
        while self.count[range] > 0 {
            let id = self.ids[range][self.pending[range][0] as usize];
            let mut available = 0u32;
            unsafe { (self.fns.get_u32)(id, QUERY_RESULT_AVAILABLE, &mut available) };
            if available == 0 {
                break;
            }
            let mut ns = 0u64;
            unsafe { (self.fns.get_u64)(id, QUERY_RESULT, &mut ns) };
            self.pending[range].copy_within(1.., 0);
            self.count[range] -= 1;
            finished.push(ns);
        }
        finished
    }

    pub fn delete(&mut self) {
        for ring in &self.ids {
            unsafe { (self.fns.del)(RING as i32, ring.as_ptr()) };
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
