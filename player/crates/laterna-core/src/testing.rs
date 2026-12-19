//! For tests without files or devices: a `SourceLoader` whose sources fill red, follow a control,
//! crash, hang or note their times; a show of such scenes with its state in memory; outputs that keep their frames in
//! memory; helpers to start a source and read its frame.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;
use std::time::{Duration, Instant, SystemTime};

use laterna_base_gl::{self as gl, GLuint, OffscreenGlContext};
use laterna_source::{Source, Param, ParamKind};
use serde_json::json;

use crate::catalog::{Catalog, Scene};
use crate::source_loader::SourceLoader;
use crate::output::{Output, OutputError};
use crate::route::{Route, Sink};
use crate::show::Show;
use crate::show_config::Group;
use crate::show_state::{RenderScale, Role, ShowState};
use crate::source::{SourceSpec, SourceThread, Status};
use crate::store::testing::MemoryStore;

/// Fills its frame red, opaque; keeps the numbers it is given (`outSeconds`).
pub const RED: &str = "red";
/// Fills its frame with red as strong as its control "level" (0..1, at first 0); its other controls ("tint", a colour,
/// and "on") are known before it runs.
pub const GLOW: &str = "glow";
/// Renders red and crashes in its third frame.
pub const CRASH: &str = "crash";
/// Its third frame takes until STUCK_GO is set.
pub const STUCK_AT_3: &str = "stuck-at-3";
pub static STUCK_GO: AtomicBool = AtomicBool::new(false);
/// Notes the time of every frame (`times`).
pub const TIMES: &str = "times";
static TIMES_SEEN: Mutex<Vec<f64>> = Mutex::new(Vec::new());

/// The times the TIMES source rendered, since the last call.
pub fn times() -> Vec<f64> {
    std::mem::take(&mut *TIMES_SEEN.lock())
}

/// Loads the test sources by file name (a scene's file is `<its folder>/<source>`); a folder found by `find` shows RED.
pub struct TestLoader;

impl SourceLoader for TestLoader {
    fn find(&self, dir: &Path) -> Option<PathBuf> {
        Some(dir.join(RED))
    }
    fn kind(&self, _file: &Path) -> &'static str {
        "test"
    }
    fn stamp(&self, _file: &Path) -> Option<SystemTime> {
        None
    }
    fn params(&self, file: &Path) -> Option<Vec<Param>> {
        (file.file_name()? == GLOW).then(glow_params)
    }
    fn load(&self, ctx: &OffscreenGlContext, file: &Path) -> Result<Box<dyn Source>, String> {
        Ok(match file.file_name().and_then(|n| n.to_str()).unwrap_or("") {
            RED => Box::new(Fill { gl: ctx.gl, level: 1.0, params: vec![], numbers: vec![] }),
            GLOW => Box::new(Fill { gl: ctx.gl, level: 0.0, params: glow_params(), numbers: vec![] }),
            CRASH => Box::new(Crash(ctx.gl, 0)),
            STUCK_AT_3 => Box::new(Stuck(0)),
            TIMES => Box::new(Times),
            _ => return Err(format!("{}: no such test source", file.display())),
        })
    }
}

fn glow_params() -> Vec<Param> {
    let p = |name: &str, kind, default| Param { name: name.into(), label: name.into(), kind, default };
    vec![
        p("level", ParamKind::Float { min: Some(0.0), max: Some(1.0) }, json!(0.0)),
        p("tint", ParamKind::Color, json!([0.0, 0.0, 1.0, 0.5])),
        p("on", ParamKind::Bool, json!(true)),
    ]
}

fn fill(g: &gl::Gl, fbo: GLuint, r: f32) {
    unsafe {
        (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
        (g.ClearColor)(r, 0.0, 0.0, 1.0);
        (g.Clear)(gl::COLOR_BUFFER_BIT);
    }
}

struct Fill {
    gl: gl::Gl,
    level: f32,
    params: Vec<Param>,
    numbers: Vec<(String, f64)>,
}

impl Source for Fill {
    fn frame(&mut self, _time: f64, fbo: GLuint) {
        fill(&self.gl, fbo, self.level);
    }
    fn params(&self) -> Vec<Param> {
        self.params.clone()
    }
    fn set_param(&mut self, name: &str, v: &serde_json::Value) {
        match (name, v.as_f64()) {
            ("level", Some(a)) if !self.params.is_empty() => self.level = a as f32,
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

impl Source for Crash {
    fn frame(&mut self, _time: f64, fbo: GLuint) {
        self.1 += 1;
        assert!(self.1 < 3, "third frame");
        fill(&self.0, fbo, 1.0);
    }
}

struct Stuck(u32);

impl Source for Stuck {
    fn frame(&mut self, _time: f64, _fbo: GLuint) {
        self.0 += 1;
        while self.0 == 3 && !STUCK_GO.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

struct Times;

impl Source for Times {
    fn frame(&mut self, time: f64, _fbo: GLuint) {
        TIMES_SEEN.lock().push(time);
    }
}

/// A show of one group "video" with four scenes: `video/01-red` (RED), `video/02-glow` (GLOW), `video/03-lt-key` (RED,
/// a key: it restarts on take) and `video/04-red` (RED); its state in memory.
pub fn test_show() -> (Show, Arc<MemoryStore>) {
    let root = PathBuf::from("/test");
    let groups = vec![Group { name: "video".into(), folder: root.join("video"), restart: None }];
    let scene = |name: &str, file: &str| Scene { id: format!("video/{}", name), name: name.into(), group: 0, file: root.join("video").join(name).join(file) };
    let scenes = vec![scene("01-red", RED), scene("02-glow", GLOW), scene("03-lt-key", RED), scene("04-red", RED)];
    // 03-lt-key is a key
    let mut state = ShowState::default();
    state.set_role("video/03-lt-key", Role::Key);
    let store = Arc::new(MemoryStore::new(state));
    let show = Show::with(Catalog::fixed(root.clone(), groups, scenes), Box::new(store.clone()), Arc::new(TestLoader), false).expect("a test show");
    (show, store)
}

/// A source thread of the test source `file` in `gl`'s share group.
pub fn spawn(name: &str, file: &str, size: (i32, i32), scale: RenderScale, held: bool, gl: &OffscreenGlContext) -> SourceThread {
    let spec = SourceSpec { name: name.into(), file: file.into(), loader: Arc::new(TestLoader), size, scale, held };
    SourceThread::spawn(spec, gl.share_group()).unwrap()
}

/// The log from now on kept for `log_lines` (the lines of every test in this process).
pub fn capture_log() {
    if log::set_logger(&CAPTURE).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}

/// The lines logged since `capture_log`, as a person reads them.
pub fn log_lines() -> String {
    CAPTURE.0.lock().join("\n")
}

/// laterna's lines at info and above, a warning or an error said so.
struct Capture(Mutex<Vec<String>>);

static CAPTURE: Capture = Capture(Mutex::new(Vec::new()));

impl log::Log for Capture {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info && m.target().starts_with("laterna")
    }

    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let line = match r.level() {
            log::Level::Error => format!("error: {}", r.args()),
            log::Level::Warn => format!("warning: {}", r.args()),
            _ => r.args().to_string(),
        };
        self.0.lock().push(line);
    }

    fn flush(&self) {}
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

/// Frames the recording outputs got, by the name in their route (`Sink::Png`'s folder): frame index, RGBA rows.
static RECORDED: Mutex<Option<HashMap<String, Vec<(u64, Vec<u8>)>>>> = Mutex::new(None);

/// Keeps the frames of a `Sink::Png` route in memory (`recorded`), those its route names.
struct Recorder {
    name: String,
    frames: Vec<u64>,
}

impl Output for Recorder {
    fn present(&mut self, gl: &OffscreenGlContext, src: GLuint, index: u64) -> Result<(), OutputError> {
        if self.frames.contains(&index) {
            let rgba = gl.read_rgba_from(src);
            RECORDED.lock().get_or_insert_default().entry(self.name.clone()).or_default().push((index, rgba));
        }
        Ok(())
    }
}

/// Opens `Sink::Png` routes as outputs that keep their frames in memory; other sinks do not open.
pub fn recording_outputs(routes: &[Route]) -> Result<Vec<Box<dyn Output>>, OutputError> {
    routes
        .iter()
        .map(|r| match &r.sink {
            Sink::Png(name, frames) => Ok(Box::new(Recorder { name: name.clone(), frames: frames.clone() }) as Box<dyn Output>),
            _ => Err(OutputError::GiveUp("test: recording outputs only".into())),
        })
        .collect()
}

/// The frames recorded under `name` so far: index, RGBA rows.
pub fn recorded(name: &str) -> Vec<(u64, Vec<u8>)> {
    RECORDED.lock().as_ref().and_then(|m| m.get(name).cloned()).unwrap_or_default()
}
