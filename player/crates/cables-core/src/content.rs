//! What a live source shows, whatever made it: a cables patch here, an ISF or a Shadertoy shader in their own
//! crates. The switcher's source thread drives one `Content`: it renders a frame at a time into a framebuffer,
//! offers its controls (`params`, the switcher's SEL strip) and takes their values, and publishes numbers (a cables
//! patch's variables, e.g. `outSeconds` for a key's out animation).

use std::path::Path;

use serde_json::{json, Value as Json};

use crate::engine::{Engine, Value};
use crate::gl::{GLuint, Headless};

/// What kind of control a parameter takes.
#[derive(Clone, Debug, PartialEq)]
pub enum ParamKind {
    /// a number; with a range: a slider
    Float { min: Option<f64>, max: Option<f64> },
    Bool,
    /// one of a few numbers, with labels (ISF "long")
    Choice { values: Vec<f64>, labels: Vec<String> },
    /// RGBA, 0..1 each
    Color,
    /// x, y
    Point { min: Option<[f64; 2]>, max: Option<[f64; 2]> },
    Text,
    /// a trigger: true for one frame (ISF "event")
    Event,
}

/// A control of a content: its value is JSON (a number, a bool, [r, g, b, a], [x, y], a string).
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: String,
    pub label: String,
    pub kind: ParamKind,
    pub default: Json,
}

impl Param {
    /// For the web page: {name, label, kind, default, min?, max?, values?, labels?}.
    pub fn to_json(&self) -> Json {
        let mut v = json!({"name": self.name, "label": self.label, "default": self.default});
        let kind = match &self.kind {
            ParamKind::Float { min, max } => {
                v["min"] = json!(min);
                v["max"] = json!(max);
                "float"
            }
            ParamKind::Bool => "bool",
            ParamKind::Choice { values, labels } => {
                v["values"] = json!(values);
                v["labels"] = json!(labels);
                "choice"
            }
            ParamKind::Color => "color",
            ParamKind::Point { min, max } => {
                v["min"] = json!(min);
                v["max"] = json!(max);
                "point"
            }
            ParamKind::Text => "text",
            ParamKind::Event => "event",
        };
        v["kind"] = json!(kind);
        v
    }
}

/// A source's picture maker, driven by one thread with its GL context current.
pub trait Content {
    /// Renders the frame `time` seconds after the start into `fbo` (at the size it was loaded for).
    fn frame(&mut self, time: f64, fbo: GLuint);
    /// Its controls.
    fn params(&self) -> Vec<Param> {
        vec![]
    }
    /// A control's value (JSON as in `Param`), from the next frame on.
    fn set_param(&mut self, _name: &str, _v: &Json) {}
    /// A number it publishes (a cables patch: its number variables).
    fn number(&self, _name: &str) -> Option<f64> {
        None
    }
    /// Log lines since the last call.
    fn take_log(&mut self) -> Vec<String> {
        vec![]
    }
    /// What it can't do, if anything ("unsupported: …").
    fn note(&self) -> Option<String> {
        None
    }
}

/// Variables the switcher itself sets or reads (not controls).
pub const SWITCHER_VARS: [&str; 2] = ["onAir", "outSeconds"];

/// A cables patch as content.
pub struct Patch {
    pub engine: Engine,
    /// the engine's clock at time 0 (the frame protocol starts at 10 s)
    base: f64,
    logged: usize,
    note: Option<String>,
    /// its variables as loaded (their values are the defaults)
    params: Vec<Param>,
}

impl Patch {
    /// Loads `path` (patch.json) for the current context of `ctx`; its assets resolve against `assets`, else the
    /// patch's folder. The engine's clock starts at `base`.
    pub fn load(ctx: &Headless, path: &str, assets: Option<&Path>, base: f64) -> Result<(Patch, crate::engine::LoadReport), String> {
        let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path, e))?;
        let patch: Json = serde_json::from_str(&src).map_err(|e| format!("{}: {}", path, e))?;
        // The GL function table is plain function pointers (Copy): every engine gets its own copy.
        let mut e = Engine::new(crate::cgl::Cgl::new(ctx.gl, ctx.width, ctx.height));
        e.now = base;
        e.assets_dir = Some(match assets {
            Some(a) => a.to_path_buf(),
            None => Path::new(path).parent().map(|p| p.to_path_buf()).unwrap_or_default(),
        });
        let report = e.load(&patch, &crate::ops::registry());
        let note = (!report.unsupported.is_empty()).then(|| format!("unsupported: {}", report.unsupported.join(", ")));
        let params = variables(&e);
        Ok((Patch { engine: e, base, logged: 0, note, params }, report))
    }
}

fn variables(e: &Engine) -> Vec<Param> {
    let mut out = vec![];
    for (name, v) in e.var_list() {
        if name.starts_with('_') || SWITCHER_VARS.contains(&name.as_str()) {
            continue;
        }
        let (kind, default) = match v {
            Value::Num(n) => (ParamKind::Float { min: None, max: None }, json!(n)),
            Value::Bool(b) => (ParamKind::Bool, json!(b)),
            Value::Str(s) => (ParamKind::Text, json!(&*s)),
            _ => continue,
        };
        out.push(Param { label: name.clone(), name, kind, default });
    }
    out
}

fn to_value(v: &Json) -> Option<Value> {
    Some(match v {
        Json::Number(n) => Value::Num(n.as_f64()?),
        Json::Bool(b) => Value::Bool(*b),
        Json::String(s) => Value::Str(s.as_str().into()),
        _ => return None,
    })
}

impl Content for Patch {
    fn frame(&mut self, time: f64, fbo: GLuint) {
        self.engine.cgl.target_fbo = fbo;
        self.engine.loading = false;
        self.engine.fps_limit_slack_ms = 1.0;
        self.engine.frame(self.base + time);
    }

    /// The patch variables (numbers, bools, strings) as loaded, but the switcher's own and those starting with "_".
    fn params(&self) -> Vec<Param> {
        self.params.clone()
    }

    fn set_param(&mut self, name: &str, v: &Json) {
        if let Some(v) = to_value(v) {
            self.engine.set_var_value(name, v);
        }
    }

    fn number(&self, name: &str) -> Option<f64> {
        match self.engine.var_value(self.engine.get_var(name)?) {
            Value::Num(n) => Some(*n),
            _ => None,
        }
    }

    fn take_log(&mut self) -> Vec<String> {
        let new = self.engine.log[self.logged..].to_vec();
        self.logged = self.engine.log.len();
        new
    }

    fn note(&self) -> Option<String> {
        self.note.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A patch's variables are its controls (not the switcher's own); a value set shows in the next frame.
    #[test]
    fn patch_variables_are_params() {
        let _gl = crate::gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = Headless::new(16, 16).unwrap();
        let dir = std::env::temp_dir().join(format!("cn-vars-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let set = |id: &str, var: &str, v: Json| json!({"id": id, "objName": "Ops.Vars.VarSetNumber_v2", "portsIn": [{"name": "Variable", "value": var}, {"name": "Value", "value": v}]});
        let patch = json!({"ops": [set("a", "speed", json!(0.5)), set("b", "onAir", json!(1)), set("c", "_hidden", json!(1))]});
        let path = dir.join("patch.json");
        std::fs::write(&path, patch.to_string()).unwrap();
        let (mut p, _) = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let params = p.params();
        assert_eq!(params.iter().map(|q| q.name.as_str()).collect::<Vec<_>>(), ["speed"], "not the switcher's own, not _");
        assert_eq!(params[0].default, json!(0.5));
        assert_eq!(params[0].to_json()["kind"], "float");
        p.set_param("speed", &json!(2.5));
        p.frame(0.0, 0);
        assert_eq!(p.number("speed"), Some(2.5));
        assert_eq!(p.params()[0].default, json!(0.5), "the default stays the loaded value");
    }

    /// TextTexture makes a new texture when its text changes: the old ones are deleted (the number of live
    /// textures stays put over 60 changes), and the texture size limit is the context's own.
    #[test]
    fn text_textures_do_not_leak() {
        let _gl = crate::gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = Headless::new(64, 64).unwrap();
        let dir = std::env::temp_dir().join(format!("cn-leak-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let patch = json!({"ops": [
            {"id": "loop", "objName": "Ops.Gl.MainLoop_v2", "portsOut": [{"name": "trigger", "links": [{"objOut": "loop", "portOut": "trigger", "objIn": "text", "portIn": "Render"}]}]},
            {"id": "text", "objName": "Ops.Gl.Textures.TextTexture_v6", "portsIn": [{"name": "text", "value": "a"}, {"name": "Reuse Texture", "value": false}]}
        ]});
        let path = dir.join("patch.json");
        std::fs::write(&path, patch.to_string()).unwrap();
        let (mut p, _) = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(p.engine.cgl.max_tex_size >= 2048, "GL_MAX_TEXTURE_SIZE: {}", p.engine.cgl.max_tex_size);
        assert_eq!(p.engine.cgl.check_texture_size(1e9), p.engine.cgl.max_tex_size);
        let op = p.engine.ops.iter().position(|o| o.id == "text").unwrap();
        let port = p.engine.find_port(op, "text").unwrap();
        let live = || crate::texture::LIVE.load(std::sync::atomic::Ordering::Relaxed);
        let made = || crate::texture::MADE.load(std::sync::atomic::Ordering::Relaxed);
        let made_before = made();
        let mut after_warmup = 0;
        for k in 0..70 {
            p.engine.set(port, Value::Str(format!("text {}", k).as_str().into()));
            p.frame(k as f64 / 60.0, ctx.fbo);
            if k == 9 {
                after_warmup = live();
            }
        }
        assert!(made() >= made_before + 60, "a texture per text change: {} made", made() - made_before);
        assert!(live() <= after_warmup, "live textures grew from {} to {} over 60 text changes", after_warmup, live());
    }
}
