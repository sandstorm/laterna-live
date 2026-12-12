//! ISF (Interactive Shader Format, Vidvox; used by VDMX, HeavyM, …) shaders as live content. A shader folder holds
//! `<name>.fs` (and optionally `<name>.vs`) plus the images it imports. Supported: the inputs event, bool, long,
//! float, point2D, color (controls, see `Content::params`), image (a file named after the input in the folder),
//! audio / audioFFT (the machine's audio input); several passes with targets, persistent and float buffers,
//! sized by expressions; IMPORTED images; TIME, TIMEDELTA, RENDERSIZE, PASSINDEX, FRAMEINDEX, DATE.

pub mod doc;
pub mod glsl;

use std::collections::HashMap;
use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use cables_core::content::{Content, Param, ParamKind};
use cables_core::gl::{self, GLint, GLuint, Gl, Headless};
use serde_json::{json, Value as Json};

use doc::{Doc, Kind};

/// A texture the shader samples.
struct Tex {
    tex: GLuint,
    w: i32,
}

/// A pass target: two textures (what the passes read, what this pass writes), swapped after it is drawn.
struct Target {
    name: String,
    read: GLuint,
    write: GLuint,
    fbo: GLuint,
    w: i32,
    h: i32,
    persistent: bool,
}

pub struct Isf {
    g: Gl,
    w: i32,
    h: i32,
    doc: Doc,
    program: GLuint,
    vao: GLuint,
    locs: HashMap<String, GLint>,
    /// sampler name -> texture unit
    units: HashMap<String, i32>,
    /// the inputs' values (JSON as in Param)
    values: HashMap<String, Json>,
    /// events fired, true for the next frame
    fired: Vec<String>,
    images: HashMap<String, Tex>,
    targets: Vec<Target>,
    frame_index: i32,
    last_time: Option<f64>,
    audio: Option<Rc<cables_core::audio::AudioIn>>,
    analyser: cables_core::audio::Analyser,
    log: Vec<String>,
    note: Option<String>,
}

fn compile(g: &Gl, kind: gl::GLenum, src: &str, what: &str) -> Result<GLuint, String> {
    unsafe {
        let s = (g.CreateShader)(kind);
        let c = CString::new(src).map_err(|e| e.to_string())?;
        (g.ShaderSource)(s, 1, &c.as_ptr(), std::ptr::null());
        (g.CompileShader)(s);
        let mut ok = 0;
        (g.GetShaderiv)(s, gl::COMPILE_STATUS, &mut ok);
        if ok == 0 {
            let mut log = vec![0u8; 8192];
            let mut len = 0;
            (g.GetShaderInfoLog)(s, log.len() as i32, &mut len, log.as_mut_ptr() as *mut _);
            (g.DeleteShader)(s);
            return Err(format!("{} shader: {}", what, String::from_utf8_lossy(&log[..len.max(0) as usize]).trim()));
        }
        Ok(s)
    }
}

fn link(g: &Gl, vs: &str, fs: &str) -> Result<GLuint, String> {
    let v = compile(g, gl::VERTEX_SHADER, vs, "vertex")?;
    let f = compile(g, gl::FRAGMENT_SHADER, fs, "fragment")?;
    unsafe {
        let p = (g.CreateProgram)();
        (g.AttachShader)(p, v);
        (g.AttachShader)(p, f);
        (g.LinkProgram)(p);
        (g.DeleteShader)(v);
        (g.DeleteShader)(f);
        let mut ok = 0;
        (g.GetProgramiv)(p, gl::LINK_STATUS, &mut ok);
        if ok == 0 {
            let mut log = vec![0u8; 8192];
            let mut len = 0;
            (g.GetProgramInfoLog)(p, log.len() as i32, &mut len, log.as_mut_ptr() as *mut _);
            (g.DeleteProgram)(p);
            return Err(format!("link: {}", String::from_utf8_lossy(&log[..len.max(0) as usize]).trim()));
        }
        Ok(p)
    }
}

/// A texture with linear filtering, edges clamped; `data` RGBA8 bottom row first (or None).
fn texture(g: &Gl, w: i32, h: i32, float: bool, data: Option<&[u8]>) -> GLuint {
    unsafe {
        let mut t = 0;
        (g.GenTextures)(1, &mut t);
        (g.BindTexture)(gl::TEXTURE_2D, t);
        if float {
            (g.TexImage2D)(gl::TEXTURE_2D, 0, gl::RGBA16F as i32, w, h, 0, gl::RGBA, gl::HALF_FLOAT, std::ptr::null());
        } else {
            let p = data.map_or(std::ptr::null(), |d| d.as_ptr() as *const _);
            (g.TexImage2D)(gl::TEXTURE_2D, 0, gl::RGBA8 as i32, w, h, 0, gl::RGBA, gl::UNSIGNED_BYTE, p);
        }
        for (p, v) in [(gl::TEXTURE_MIN_FILTER, gl::LINEAR), (gl::TEXTURE_MAG_FILTER, gl::LINEAR), (gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE), (gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE)] {
            (g.TexParameteri)(gl::TEXTURE_2D, p, v);
        }
        t
    }
}

/// An image file as a texture (bottom row first, as ISF samples it); a missing or unreadable file: black, logged.
fn image_file(g: &Gl, path: &Path, log: &mut Vec<String>) -> Tex {
    let img = std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| cables_core::image::decode(&b));
    match img {
        Ok(i) => {
            let row = i.width as usize * 4;
            let mut flipped = Vec::with_capacity(i.data.len());
            for r in (0..i.height as usize).rev() {
                flipped.extend_from_slice(&i.data[r * row..(r + 1) * row]);
            }
            Tex { tex: texture(g, i.width as i32, i.height as i32, false, Some(&flipped)), w: i.width as i32 }
        }
        Err(e) => {
            log.push(format!("{}: {} (black instead)", path.display(), e));
            Tex { tex: texture(g, 1, 1, false, Some(&[0, 0, 0, 255])), w: 1 }
        }
    }
}

/// A file in `dir` named `name` with an image extension.
fn find_image(dir: &Path, name: &str) -> Option<PathBuf> {
    ["png", "jpg", "jpeg", "webp"].iter().map(|x| dir.join(format!("{}.{}", name, x))).find(|p| p.is_file())
}

impl Isf {
    /// Loads `<dir>/<name>.fs` (and `<name>.vs` next to it) for the current context of `ctx`, rendering at its size.
    pub fn load(ctx: &Headless, fs_path: &Path) -> Result<Isf, String> {
        let src = std::fs::read_to_string(fs_path).map_err(|e| format!("{}: {}", fs_path.display(), e))?;
        let vs = std::fs::read_to_string(fs_path.with_extension("vs")).ok();
        let dir = fs_path.parent().unwrap_or(Path::new("."));
        Isf::from_source(ctx, &src, vs.as_deref(), dir)
    }

    /// From the shader's text; images resolve against `dir`.
    pub fn from_source(ctx: &Headless, src: &str, vs: Option<&str>, dir: &Path) -> Result<Isf, String> {
        let g = ctx.gl;
        let doc = doc::parse(src)?;
        let mut log = vec![];
        // every sampler: image / audio inputs, imported images, pass targets
        let mut names: Vec<String> = doc.inputs.iter().filter(|i| i.is_image()).map(|i| i.name.clone()).collect();
        names.extend(doc.imported.iter().map(|(n, _)| n.clone()));
        for p in &doc.passes {
            if let Some(t) = &p.target {
                if !names.contains(t) {
                    names.push(t.clone());
                }
            }
        }
        let program = link(&g, &glsl::vertex(&doc, &names, vs), &glsl::fragment(&doc, &names))?;
        let mut images = HashMap::new();
        for (n, p) in &doc.imported {
            let path = dir.join(p);
            images.insert(n.clone(), if p.is_empty() { Tex { tex: texture(&g, 1, 1, false, Some(&[0, 0, 0, 255])), w: 1 } } else { image_file(&g, &path, &mut log) });
        }
        let mut audio_wanted = false;
        for i in doc.inputs.iter().filter(|i| i.is_image()) {
            match i.kind {
                Kind::Image => {
                    let t = match find_image(dir, &i.name) {
                        Some(p) => image_file(&g, &p, &mut log),
                        None => Tex { tex: texture(&g, 1, 1, false, Some(&[0, 0, 0, 255])), w: 1 },
                    };
                    images.insert(i.name.clone(), t);
                }
                _ => {
                    audio_wanted = true;
                    let n = i.samples.unwrap_or(if i.kind == Kind::Audio { 512 } else { 256 }).clamp(16, 4096) as i32;
                    images.insert(i.name.clone(), Tex { tex: texture(&g, n, 1, false, None), w: n });
                }
            }
        }
        let units: HashMap<String, i32> = names.iter().enumerate().map(|(k, n)| (n.clone(), k as i32)).collect();
        let mut vao = 0;
        unsafe { (g.GenVertexArrays)(1, &mut vao) };
        let values = doc.inputs.iter().filter(|i| !i.is_image()).map(|i| (i.name.clone(), default_of(i))).collect();
        let audio = if audio_wanted { cables_core::audio::input("Default") } else { None };
        let note = (audio_wanted && audio.is_none()).then(|| "no audio input: audio inputs are silent".to_string());
        Ok(Isf { g, w: ctx.width, h: ctx.height, doc, program, vao, locs: HashMap::new(), units, values, fired: vec![], images, targets: vec![], frame_index: 0, last_time: None, audio, analyser: Default::default(), log, note })
    }

    fn loc(&mut self, name: &str) -> GLint {
        if let Some(l) = self.locs.get(name) {
            return *l;
        }
        let c = CString::new(name).unwrap();
        let l = unsafe { (self.g.GetUniformLocation)(self.program, c.as_ptr()) };
        self.locs.insert(name.to_string(), l);
        l
    }

    /// A pass's size: its expressions against the render size and the float inputs.
    fn pass_size(&self, k: usize) -> (i32, i32) {
        let p = &self.doc.passes[k];
        let var = |n: &str| match n {
            "WIDTH" => Some(self.w as f64),
            "HEIGHT" => Some(self.h as f64),
            _ => self.values.get(n).and_then(|v| v.as_f64().or_else(|| v.as_bool().map(|b| b as i32 as f64))),
        };
        let size = |e: &Option<String>, full: i32| match e {
            Some(e) => match doc::eval(e, &var) {
                Ok(v) if v.is_finite() => (v.round() as i32).clamp(1, 8192),
                _ => full,
            },
            None => full,
        };
        (size(&p.width, self.w), size(&p.height, self.h))
    }

    /// The target `name` at (w, h), made (again) when its size changed.
    fn target(&mut self, name: &str, w: i32, h: i32, float: bool, persistent: bool) -> usize {
        if let Some(k) = self.targets.iter().position(|t| t.name == name) {
            if (self.targets[k].w, self.targets[k].h) == (w, h) {
                return k;
            }
            let t = self.targets.remove(k);
            unsafe {
                (self.g.DeleteTextures)(2, [t.read, t.write].as_ptr());
                (self.g.DeleteFramebuffers)(1, &t.fbo);
            }
        }
        let g = &self.g;
        let (mut read, mut write) = (texture(g, w, h, float, None), texture(g, w, h, float, None));
        let mut fbo = 0;
        unsafe {
            (g.GenFramebuffers)(1, &mut fbo);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, write, 0);
            if float && (g.CheckFramebufferStatus)(gl::FRAMEBUFFER) != gl::FRAMEBUFFER_COMPLETE {
                // no float render targets here: 8 bit
                (g.DeleteTextures)(2, [read, write].as_ptr());
                read = texture(g, w, h, false, None);
                write = texture(g, w, h, false, None);
                self.log.push(format!("{}: no float buffers here, 8 bit", name));
            }
            // both start transparent black
            for t in [read, write] {
                (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, t, 0);
                (g.ClearColor)(0.0, 0.0, 0.0, 0.0);
                (g.Clear)(gl::COLOR_BUFFER_BIT);
            }
        }
        self.targets.push(Target { name: name.to_string(), read, write, fbo, w, h, persistent });
        self.targets.len() - 1
    }

    /// The audio images: the waveform (samples around 0.5) and the spectrum (0..1), in all four channels.
    fn update_audio(&mut self) {
        let inputs: Vec<(String, Kind)> = self.doc.inputs.iter().filter(|i| matches!(i.kind, Kind::Audio | Kind::AudioFft)).map(|i| (i.name.clone(), i.kind)).collect();
        for (name, kind) in inputs {
            let Some(t) = self.images.get(&name) else { continue };
            let n = t.w as usize;
            let bytes: Vec<u8> = match kind {
                Kind::Audio => {
                    let s = self.audio.as_ref().map_or(vec![0.0; n], |a| a.latest(n));
                    s.iter().map(|v| ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0) as u8).collect()
                }
                _ => {
                    self.analyser.fft_size = (n * 2).next_power_of_two();
                    let s = self.audio.as_ref().map_or(vec![0.0; self.analyser.fft_size], |a| a.latest(self.analyser.fft_size));
                    let (freq, _) = self.analyser.analyse(&s);
                    freq.into_iter().take(n).collect()
                }
            };
            let rgba: Vec<u8> = bytes.iter().flat_map(|b| [*b, *b, *b, 255]).collect();
            unsafe {
                (self.g.BindTexture)(gl::TEXTURE_2D, t.tex);
                (self.g.TexImage2D)(gl::TEXTURE_2D, 0, gl::RGBA8 as i32, t.w, 1, 0, gl::RGBA, gl::UNSIGNED_BYTE, rgba.as_ptr() as *const _);
            }
        }
    }

    fn set_inputs(&mut self) {
        let inputs: Vec<(String, Kind)> = self.doc.inputs.iter().filter(|i| !i.is_image()).map(|i| (i.name.clone(), i.kind)).collect();
        for (name, kind) in inputs {
            let l = self.loc(&name);
            if l < 0 {
                continue;
            }
            let v = self.values.get(&name).cloned().unwrap_or(Json::Null);
            let num = |v: &Json| v.as_f64().or_else(|| v.as_bool().map(|b| b as i32 as f64)).unwrap_or(0.0);
            let arr = |v: &Json, k: usize| v.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
            let g = &self.g;
            unsafe {
                match kind {
                    Kind::Event => (g.Uniform1i)(l, self.fired.contains(&name) as i32),
                    Kind::Bool => (g.Uniform1i)(l, (num(&v) != 0.0) as i32),
                    Kind::Long => (g.Uniform1i)(l, num(&v).round() as i32),
                    Kind::Float => (g.Uniform1f)(l, num(&v) as f32),
                    Kind::Point2D => (g.Uniform2f)(l, arr(&v, 0), arr(&v, 1)),
                    Kind::Color => (g.Uniform4f)(l, arr(&v, 0), arr(&v, 1), arr(&v, 2), if v.get(3).is_some() { arr(&v, 3) } else { 1.0 }),
                    _ => {}
                }
            }
        }
    }

    /// Binds every sampler (images, the targets as the passes so far left them) with its size.
    fn bind_images(&mut self) {
        let mut list: Vec<(String, GLuint)> = self.images.iter().map(|(n, t)| (n.clone(), t.tex)).collect();
        list.extend(self.targets.iter().map(|t| (t.name.clone(), t.read)));
        for (name, tex) in list {
            let Some(unit) = self.units.get(&name).copied() else { continue };
            let ls = self.loc(&name);
            let g = &self.g;
            unsafe {
                (g.ActiveTexture)(gl::TEXTURE0 + unit as u32);
                (g.BindTexture)(gl::TEXTURE_2D, tex);
                (g.Uniform1i)(ls, unit);
            }
        }
        unsafe { (self.g.ActiveTexture)(gl::TEXTURE0) };
    }

    fn delete(&mut self) {
        let g = &self.g;
        unsafe {
            (g.DeleteProgram)(self.program);
            (g.DeleteVertexArrays)(1, &self.vao);
            for t in self.images.values() {
                (g.DeleteTextures)(1, &t.tex);
            }
            for t in &self.targets {
                (g.DeleteTextures)(2, [t.read, t.write].as_ptr());
                (g.DeleteFramebuffers)(1, &t.fbo);
            }
        }
        self.images.clear();
        self.targets.clear();
    }
}

impl Drop for Isf {
    fn drop(&mut self) {
        self.delete();
    }
}

/// An input's value before any is set: DEFAULT (or IDENTITY), else what its type starts at.
fn default_of(i: &doc::Input) -> Json {
    if !i.default.is_null() {
        return i.default.clone();
    }
    match i.kind {
        Kind::Event | Kind::Bool => json!(false),
        Kind::Long => json!(i.values.first().copied().unwrap_or(0.0)),
        Kind::Float => json!(i.min.as_f64().unwrap_or(0.0)),
        Kind::Point2D => json!([0.0, 0.0]),
        Kind::Color => json!([0.0, 0.0, 0.0, 1.0]),
        _ => Json::Null,
    }
}

/// The controls of a document: its inputs but images and audio.
pub fn params(doc: &Doc) -> Vec<Param> {
    let num = |v: &Json| v.as_f64();
    let pt = |v: &Json| Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?]);
    doc
        .inputs
        .iter()
        .filter(|i| !i.is_image())
        .map(|i| Param {
            name: i.name.clone(),
            label: i.label.clone().unwrap_or_else(|| i.name.clone()),
            kind: match i.kind {
                Kind::Event => ParamKind::Event,
                Kind::Bool => ParamKind::Bool,
                Kind::Long => ParamKind::Choice { values: i.values.clone(), labels: if i.labels.len() == i.values.len() { i.labels.clone() } else { i.values.iter().map(|v| v.to_string()).collect() } },
                Kind::Float => ParamKind::Float { min: num(&i.min).or(Some(0.0)), max: num(&i.max).or(Some(1.0)) },
                Kind::Point2D => ParamKind::Point { min: pt(&i.min), max: pt(&i.max) },
                _ => ParamKind::Color,
            },
            default: default_of(i),
        })
        .collect()
}

/// The controls of the shader in `fs_path` (no GL needed).
pub fn file_params(fs_path: &Path) -> Result<Vec<Param>, String> {
    let src = std::fs::read_to_string(fs_path).map_err(|e| format!("{}: {}", fs_path.display(), e))?;
    Ok(params(&doc::parse(&src)?))
}

/// UTC date as ISF's DATE: (year, month, day, seconds into the day).
fn date_now() -> [f32; 4] {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
    let days = (t / 86400.0).floor() as i64;
    let secs = t - days as f64 * 86400.0;
    // days since 1970-01-01 to a civil date (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    [y as f32, m as f32, d as f32, secs as f32]
}

impl Content for Isf {
    fn frame(&mut self, time: f64, fbo: GLuint) {
        let dt = self.last_time.map_or(0.0, |l| (time - l).max(0.0));
        self.last_time = Some(time);
        self.update_audio();
        let g = self.g;
        unsafe {
            (g.UseProgram)(self.program);
            (g.BindVertexArray)(self.vao);
            (g.Disable)(gl::BLEND);
            (g.Disable)(gl::DEPTH_TEST);
            (g.Disable)(gl::CULL_FACE);
            (g.Disable)(gl::SCISSOR_TEST);
            (g.ColorMask)(1, 1, 1, 1);
        }
        let (lt, ltd, ldate, lframe) = (self.loc("TIME"), self.loc("TIMEDELTA"), self.loc("DATE"), self.loc("FRAMEINDEX"));
        let date = date_now();
        unsafe {
            (g.Uniform1f)(lt, time as f32);
            (g.Uniform1f)(ltd, dt as f32);
            (g.Uniform4f)(ldate, date[0], date[1], date[2], date[3]);
            (g.Uniform1i)(lframe, self.frame_index);
        }
        self.set_inputs();
        let n = self.doc.passes.len();
        let mut last_target = None;
        for k in 0..n {
            let (pw, ph) = self.pass_size(k);
            let pass = self.doc.passes[k].clone();
            let to = pass.target.as_ref().map(|t| self.target(t, pw, ph, pass.float, pass.persistent));
            self.bind_images();
            let (lp, lr) = (self.loc("PASSINDEX"), self.loc("RENDERSIZE"));
            unsafe {
                (g.Uniform1i)(lp, k as i32);
                (g.Uniform2f)(lr, pw as f32, ph as f32);
                match to {
                    Some(t) => {
                        let t = &self.targets[t];
                        (g.BindFramebuffer)(gl::FRAMEBUFFER, t.fbo);
                        (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, t.write, 0);
                        (g.Viewport)(0, 0, t.w, t.h);
                        if !t.persistent {
                            (g.ClearColor)(0.0, 0.0, 0.0, 0.0);
                            (g.Clear)(gl::COLOR_BUFFER_BIT);
                        }
                    }
                    None => {
                        (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
                        (g.Viewport)(0, 0, self.w, self.h);
                        (g.ClearColor)(0.0, 0.0, 0.0, 0.0);
                        (g.Clear)(gl::COLOR_BUFFER_BIT);
                    }
                }
                (g.DrawArrays)(gl::TRIANGLES, 0, 3);
            }
            if let Some(ti) = to {
                let t = &mut self.targets[ti];
                // a persistent buffer keeps what it drew: the next frame draws over a copy of it
                std::mem::swap(&mut t.read, &mut t.write);
                if t.persistent {
                    unsafe {
                        (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, t.fbo);
                        (g.FramebufferTexture2D)(gl::READ_FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, t.read, 0);
                        (g.BindTexture)(gl::TEXTURE_2D, t.write);
                        (g.CopyTexSubImage2D)(gl::TEXTURE_2D, 0, 0, 0, 0, 0, t.w, t.h);
                    }
                }
                last_target = Some(ti);
            } else {
                last_target = None;
            }
        }
        // the last pass drew into a buffer: that is the picture
        if let Some(t) = last_target {
            let t = &self.targets[t];
            unsafe {
                (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, t.fbo);
                (g.FramebufferTexture2D)(gl::READ_FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, t.read, 0);
                (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, fbo);
                (g.BlitFramebuffer)(0, 0, t.w, t.h, 0, 0, self.w, self.h, gl::COLOR_BUFFER_BIT, gl::LINEAR as u32);
            }
        }
        unsafe {
            (g.BindVertexArray)(0);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
        }
        self.fired.clear();
        self.frame_index += 1;
    }

    fn params(&self) -> Vec<Param> {
        params(&self.doc)
    }

    fn set_param(&mut self, name: &str, v: &Json) {
        let Some(i) = self.doc.inputs.iter().find(|i| i.name == name) else { return };
        if i.kind == Kind::Event {
            if v.as_bool() != Some(false) {
                self.fired.push(name.to_string());
            }
        } else {
            self.values.insert(name.to_string(), v.clone());
        }
    }

    fn take_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
    }

    fn note(&self) -> Option<String> {
        self.note.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(ctx: &Headless, fbo: GLuint, x: i32, y: i32) -> [u8; 4] {
        let mut px = [0u8; 4];
        unsafe {
            (ctx.gl.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (ctx.gl.ReadPixels)(x, y, 1, 1, gl::RGBA, gl::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
        }
        px
    }

    /// Inputs as uniforms, a persistent buffer that adds up over frames, the last pass to the output.
    #[test]
    fn passes_inputs_and_a_persistent_buffer() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = Headless::new(8, 8).unwrap();
        let src = r#"/*{
  "ISFVSN": "2",
  "INPUTS": [{"NAME": "level", "TYPE": "float", "DEFAULT": 0.25, "MIN": 0, "MAX": 1},
             {"NAME": "tint", "TYPE": "color", "DEFAULT": [0, 1, 0, 1]}],
  "PASSES": [{"TARGET": "acc", "PERSISTENT": true, "WIDTH": "$WIDTH/2", "HEIGHT": "$HEIGHT/2"}, {}]
}*/
void main() {
  if (PASSINDEX == 0) {
    // adds 0.25 of red every frame (8 bit: 64 a frame)
    gl_FragColor = IMG_NORM_PIXEL(acc, isf_FragNormCoord) + vec4(level, 0.0, 0.0, 0.0);
  } else {
    gl_FragColor = vec4(IMG_THIS_PIXEL(acc).r, tint.g, float(IMG_SIZE(acc).x) / 255.0, 1.0);
  }
}"#;
        let mut s = Isf::from_source(&ctx, src, None, Path::new(".")).unwrap();
        assert_eq!(s.params().len(), 2);
        assert_eq!(s.params()[0].kind, ParamKind::Float { min: Some(0.0), max: Some(1.0) });
        s.frame(0.0, ctx.fbo);
        assert_eq!(read(&ctx, ctx.fbo, 3, 3), [64, 255, 4, 255], "one frame: 0.25 red, the tint's green, the buffer is 4 wide");
        s.frame(0.016, ctx.fbo);
        assert_eq!(read(&ctx, ctx.fbo, 3, 3)[0], 128, "the buffer kept the first frame");
        s.set_param("tint", &json!([0, 0, 0, 1]));
        s.frame(0.033, ctx.fbo);
        assert_eq!(read(&ctx, ctx.fbo, 3, 3)[..2], [192, 0]);
    }

    /// A compile error says where.
    #[test]
    fn compile_errors_are_reported() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = Headless::new(8, 8).unwrap();
        let err = Isf::from_source(&ctx, "/*{\"ISFVSN\": \"2\"}*/\nvoid main() { gl_FragColor = nope; }", None, Path::new(".")).err().unwrap();
        assert!(err.contains("fragment shader") && err.contains("nope"), "{}", err);
    }
}
