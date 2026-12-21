//! Test sources, loaded by file name: red, a control, a crash, a hang, their times.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use laterna_base_gl::{self as gl, GLuint, OffscreenGlContext};
use laterna_core::ports::{SourceKind, SourceLoader};
use laterna_source::{Param, ParamKind, ParamValue, Source};
use parking_lot::Mutex;

/// Fills its frame red, opaque; keeps the numbers it is given (`outSeconds`).
pub const RED: &str = "red";
/// Fills its frame with red as strong as its control "level" (0..1, at first 0); its other controls ("tint", a colour,
/// and "on") are known before it runs.
pub const GLOW: &str = "glow";
/// Fills its frame with its second colour "colB" (at first dark green); its main colour is "colA" (red).
pub const PAIR: &str = "pair";
/// Fills its frame with red as strong as it hears the sound (`set_audio_level`).
pub const HEARS: &str = "hears";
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

/// A timeline (in its place: red).
pub const TIMELINE: &str = "timeline.json";

/// Loads the test sources by file name (a scene's file is `<its folder>/<source>`); a folder found by `find` shows RED.
pub struct TestLoader;

impl SourceLoader for TestLoader {
    fn find(&self, dir: &Path) -> Option<PathBuf> {
        Some(dir.join(RED))
    }
    fn kind(&self, file: &Path) -> SourceKind {
        if file.ends_with(TIMELINE) { SourceKind::Timeline } else { SourceKind::Cables }
    }
    fn stamp(&self, _file: &Path) -> Option<SystemTime> {
        None
    }
    fn params(&self, file: &Path) -> Option<Vec<Param>> {
        (file.file_name()? == GLOW).then(glow_params)
    }
    fn load(&self, context: &OffscreenGlContext, file: &Path) -> Result<Box<dyn Source>, String> {
        Ok(match file.file_name().and_then(|name| name.to_str()).unwrap_or("") {
            RED | TIMELINE => Box::new(Fill { gl: context.gl, level: 1.0, params: vec![], numbers: vec![] }),
            GLOW => Box::new(Fill { gl: context.gl, level: 0.0, params: glow_params(), numbers: vec![] }),
            HEARS => Box::new(Hears { gl: context.gl, level: 1.0 }),
            PAIR => Box::new(Pair { gl: context.gl, second: [0.0, 0.5, 0.0, 1.0] }),
            CRASH => Box::new(Crash { gl: context.gl, frames: 0 }),
            STUCK_AT_3 => Box::new(Stuck { frames: 0 }),
            TIMES => Box::new(Times),
            _ => return Err(format!("{}: no such test source", file.display())),
        })
    }
}

fn glow_params() -> Vec<Param> {
    let param = |name: &str, kind, default| Param { name: name.into(), label: name.into(), kind, default };
    vec![
        param("level", ParamKind::Float { min: Some(0.0), max: Some(1.0) }, ParamValue::Float(0.0)),
        param("tint", ParamKind::Color, ParamValue::Color([0.0, 0.0, 1.0, 0.5])),
        param("on", ParamKind::Bool, ParamValue::Bool(true)),
    ]
}

fn fill(g: &gl::Gl, fbo: GLuint, red: f32) {
    unsafe {
        (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
        (g.ClearColor)(red, 0.0, 0.0, 1.0);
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
    fn set_param(&mut self, name: &str, value: &ParamValue) {
        match (name, value.as_f64()) {
            ("level", Some(level)) if !self.params.is_empty() => self.level = level as f32,
            (name, Some(number)) => {
                self.numbers.retain(|(kept, _)| kept != name);
                self.numbers.push((name.to_string(), number));
            }
            _ => {}
        }
    }
    fn number(&self, name: &str) -> Option<f64> {
        self.numbers.iter().find(|(kept, _)| kept == name).map(|(_, number)| *number)
    }
}

struct Hears {
    gl: gl::Gl,
    level: f32,
}

impl Source for Hears {
    fn frame(&mut self, _time: f64, fbo: GLuint) {
        fill(&self.gl, fbo, self.level);
    }
    fn set_audio_level(&mut self, level: f32) {
        self.level = level;
    }
}

struct Pair {
    gl: gl::Gl,
    second: [f64; 4],
}

impl Source for Pair {
    fn frame(&mut self, _time: f64, fbo: GLuint) {
        let [r, g, b, a] = self.second.map(|part| part as f32);
        unsafe {
            (self.gl.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (self.gl.ClearColor)(r, g, b, a);
            (self.gl.Clear)(gl::COLOR_BUFFER_BIT);
        }
    }
    fn params(&self) -> Vec<Param> {
        let color = |name: &str, default| Param { name: name.into(), label: name.into(), kind: ParamKind::Color, default: ParamValue::Color(default) };
        vec![color("colA", [1.0, 0.0, 0.0, 1.0]), color("colB", [0.0, 0.5, 0.0, 1.0])]
    }
    fn set_param(&mut self, name: &str, value: &ParamValue) {
        if let ("colB", Some(color)) = (name, value.as_color()) {
            self.second = color;
        }
    }
}

struct Crash {
    gl: gl::Gl,
    frames: u32,
}

impl Source for Crash {
    fn frame(&mut self, _time: f64, fbo: GLuint) {
        self.frames += 1;
        assert!(self.frames < 3, "third frame");
        fill(&self.gl, fbo, 1.0);
    }
}

struct Stuck {
    frames: u32,
}

impl Source for Stuck {
    fn frame(&mut self, _time: f64, _fbo: GLuint) {
        self.frames += 1;
        while self.frames == 3 && !STUCK_GO.load(Ordering::Relaxed) {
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

