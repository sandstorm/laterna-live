//! Sources for tests: a `ContentLoader` whose contents fill red, crash, hang or note their times, and helpers to start
//! a source and read its frame.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use laterna_base_gl::{self as gl, GLuint, OffscreenGlContext};
use laterna_content::{Content, Param, ParamKind};
use laterna_core::content_loader::ContentLoader;

use super::{RenderScale, SourceSpec, SourceThread, Status};
use crate::live::me::Log;

/// Fills its frame red times its control "amount" (default 1), opaque; keeps the numbers it is given (`outSeconds`).
pub const RED: &str = "red";
/// Renders red and crashes in its third frame.
pub const CRASH: &str = "crash";
/// Its third frame takes until STUCK_GO is set.
pub const STUCK_AT_3: &str = "stuck-at-3";
pub static STUCK_GO: AtomicBool = AtomicBool::new(false);
/// Notes the time of every frame (`times`).
pub const TIMES: &str = "times";
static TIMES_SEEN: Mutex<Vec<f64>> = Mutex::new(Vec::new());

/// The times the TIMES content rendered, since the last call.
pub fn times() -> Vec<f64> {
    std::mem::take(&mut *TIMES_SEEN.lock().unwrap())
}

/// Loads the test contents by file name; a folder holds the content named like the folder.
pub struct TestLoader;

impl ContentLoader for TestLoader {
    fn find(&self, dir: &Path) -> Option<PathBuf> {
        Some(dir.join(dir.file_name()?))
    }
    fn kind(&self, _file: &Path) -> &'static str {
        "test"
    }
    fn stamp(&self, _file: &Path) -> Option<SystemTime> {
        None
    }
    fn load(&self, ctx: &OffscreenGlContext, file: &Path) -> Result<Box<dyn Content>, String> {
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
        Ok(match name {
            CRASH => Box::new(Crash(ctx.gl, 0)),
            STUCK_AT_3 => Box::new(Stuck(0)),
            TIMES => Box::new(Times),
            n if n.starts_with(RED) => Box::new(Red { gl: ctx.gl, amount: 1.0, numbers: vec![] }),
            _ => return Err(format!("{}: no such test content", file.display())),
        })
    }
}

fn fill(g: &gl::Gl, fbo: GLuint, r: f32) {
    unsafe {
        (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
        (g.ClearColor)(r, 0.0, 0.0, 1.0);
        (g.Clear)(gl::COLOR_BUFFER_BIT);
    }
}

struct Red {
    gl: gl::Gl,
    amount: f32,
    numbers: Vec<(String, f64)>,
}

impl Content for Red {
    fn frame(&mut self, _time: f64, fbo: GLuint) {
        fill(&self.gl, fbo, self.amount);
    }
    fn params(&self) -> Vec<Param> {
        vec![Param { name: "amount".into(), label: "amount".into(), kind: ParamKind::Float { min: Some(0.0), max: Some(1.0) }, default: serde_json::json!(1.0) }]
    }
    fn set_param(&mut self, name: &str, v: &serde_json::Value) {
        match (name, v.as_f64()) {
            ("amount", Some(a)) => self.amount = a as f32,
            (n, Some(x)) => {
                self.numbers.retain(|(m, _)| m != n);
                self.numbers.push((n.to_string(), x));
            }
            _ => {}
        }
    }
    fn number(&self, name: &str) -> Option<f64> {
        self.numbers.iter().find(|(n, _)| n == name).map(|(_, x)| *x)
    }
}

struct Crash(gl::Gl, u32);

impl Content for Crash {
    fn frame(&mut self, _time: f64, fbo: GLuint) {
        self.1 += 1;
        assert!(self.1 < 3, "third frame");
        fill(&self.0, fbo, 1.0);
    }
}

struct Stuck(u32);

impl Content for Stuck {
    fn frame(&mut self, _time: f64, _fbo: GLuint) {
        self.0 += 1;
        while self.0 == 3 && !STUCK_GO.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

struct Times;

impl Content for Times {
    fn frame(&mut self, time: f64, _fbo: GLuint) {
        TIMES_SEEN.lock().unwrap().push(time);
    }
}

/// A source of the test content `file` in `gl`'s share group.
pub fn spawn(name: &str, file: &str, size: (i32, i32), scale: RenderScale, held: bool, gl: &OffscreenGlContext, log: Log) -> SourceThread {
    let spec = SourceSpec { name: name.into(), file: file.into(), loader: Arc::new(TestLoader), size, scale, held };
    SourceThread::spawn(spec, gl.share_group(), log, String::new()).unwrap()
}

/// Waits until it loaded (10 s at most).
pub fn wait_ready(s: &SourceThread) {
    let t = Instant::now();
    while s.status() != Status::Ready && t.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(s.status(), Status::Ready, "{:?}", s.load_note());
}

/// The pixel at `at` of its newest frame, read as reader `reader` (RGBA).
pub fn read_pixel(gl: &OffscreenGlContext, s: &SourceThread, reader: usize, (x, y): (i32, i32)) -> [u8; 4] {
    let g = &gl.gl;
    let tex = s.acquire(g, reader).expect("a frame");
    let mut px = [0u8; 4];
    unsafe {
        let mut fbo = 0;
        (g.GenFramebuffers)(1, &mut fbo);
        (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
        (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, tex, 0);
        (g.ReadPixels)(x, y, 1, 1, gl::RGBA, gl::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
        (g.BindFramebuffer)(gl::FRAMEBUFFER, 0);
        (g.DeleteFramebuffers)(1, &fbo);
    }
    s.release(g, reader);
    px
}
