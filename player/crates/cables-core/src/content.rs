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
    /// an image file: its name in the patch's folder (as the patch has it), or "show:<path>" in the show's folder
    Image,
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
            ParamKind::Image => "image",
        };
        v["kind"] = json!(kind);
        v
    }
}

/// A source's picture maker, driven by one thread with its GL context current.
pub trait Content {
    /// Renders the frame `time` seconds after the start into `fbo` (at the size it was loaded for).
    fn frame(&mut self, time: f64, fbo: GLuint);
    /// It runs live (called once it has loaded): a frame that never ends (a Repeat with a huge count) panics instead of
    /// holding up the show, and images it is given from now on are read in the background.
    fn set_live(&mut self) {}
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
    /// its variables and its shaders' uniforms as loaded (their values are the defaults)
    params: Vec<Param>,
    /// a uniform control's ports by param name: per shader op that declares it, one port per component
    uniform_ports: std::collections::HashMap<String, Vec<Vec<crate::engine::PortId>>>,
    /// a control made of several number controls (XY: `pair_xy`, colour: `group_rgb`): its name -> their names
    pairs: std::collections::HashMap<String, Vec<String>>,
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
        let mut params = variables(&e);
        let mut uniform_ports = std::collections::HashMap::new();
        for (p, ports) in shader_uniforms(&e) {
            uniform_ports.insert(p.name.clone(), ports);
            params.push(p);
        }
        let mut pairs = group_rgb(&mut params);
        pairs.extend(pair_xy(&mut params));
        params.extend(images(&e));
        Ok((Patch { engine: e, base, logged: 0, note, params, uniform_ports, pairs }, report))
    }
}

/// The patch's variables. The title of the op setting one (renamed in the editor) can carry marks, as a shader
/// uniform's comment does: "speed  range 0 4" gives a slider, "hidden" no control.
fn variables(e: &Engine) -> Vec<Param> {
    let mut marks = std::collections::HashMap::new();
    for o in e.ops.iter().filter(|o| o.name.starts_with("Ops.Vars.VarSet") && !o.title.is_empty()) {
        if let Some(p) = o.ports.iter().copied().find(|&p| e.ports[p].name == "Variable") {
            marks.insert(e.ports[p].value.as_str().to_string(), parse_marks(&o.title));
        }
    }
    let mut out = vec![];
    for (name, v) in e.var_list() {
        let m = marks.get(&name).cloned().unwrap_or_default();
        if name.starts_with('_') || SWITCHER_VARS.contains(&name.as_str()) || m.hidden {
            continue;
        }
        let (kind, default) = match v {
            Value::Num(n) => (ParamKind::Float { min: m.range.map(|r| r.0), max: m.range.map(|r| r.1) }, json!(n)),
            Value::Bool(b) => (ParamKind::Bool, json!(b)),
            Value::Str(s) => (ParamKind::Text, json!(&*s)),
            _ => continue,
        };
        out.push(Param { label: name.clone(), name, kind, default });
    }
    out
}

/// Ops whose GLSL uniforms are ports (cables' CustomShader).
const SHADER_OPS: [&str; 1] = ["Ops.Gl.Shader.CustomShader_v2"];

/// A uniform declaration: type, name and what its line comment says (`// range 0 1`, `// hidden`, `// color`).
#[derive(Debug, PartialEq)]
struct Uniform {
    ty: String,
    name: String,
    range: Option<(f64, f64)>,
    hidden: bool,
    color: bool,
}

/// What a uniform's comment or a variable op's title says about its control.
#[derive(Clone, Debug, Default, PartialEq)]
struct Marks {
    range: Option<(f64, f64)>,
    hidden: bool,
    color: bool,
}

/// "range <min> <max>", "hidden", "color" anywhere in a text.
fn parse_marks(text: &str) -> Marks {
    let text = text.to_lowercase();
    let mut words = text.split_whitespace();
    let mut m = Marks::default();
    while let Some(w) = words.next() {
        match w {
            "range" => {
                let a = words.next().and_then(|x| x.parse().ok());
                let b = words.next().and_then(|x| x.parse().ok());
                m.range = a.zip(b);
            }
            "hidden" => m.hidden = true,
            "color" | "colour" => m.color = true,
            _ => {}
        }
    }
    m
}

/// "UNI <type> <name>[, <name>]; // comment" and "uniform ..." lines of GLSL.
fn parse_uniforms(src: &str) -> Vec<Uniform> {
    let mut out = vec![];
    for line in src.lines() {
        let (code, comment) = line.split_once("//").unwrap_or((line, ""));
        let Marks { range, hidden, color } = parse_marks(comment);
        for stmt in code.split(';') {
            let w: Vec<&str> = stmt.split_whitespace().collect();
            if w.len() < 3 || (w[0] != "UNI" && w[0] != "uniform") {
                continue;
            }
            for n in w[2..].join("").split(',').filter(|n| !n.is_empty() && !n.contains('[')) {
                out.push(Uniform { ty: w[1].to_string(), name: n.to_string(), range, hidden, color });
            }
        }
    }
    out
}

/// The controls of a patch's shaders: each uniform port of a CustomShader that is not linked (a linked one is
/// driven by the patch: time, resolution, audio), as a float / bool / point / colour. Name "shader/<uniform>",
/// label the uniform's name; shaders declaring the same uniform (passes of one effect) share the control.
/// Not: textures, matrices, arrays, uniforms starting with "_" or marked `// hidden`.
fn shader_uniforms(e: &Engine) -> Vec<(Param, Vec<Vec<crate::engine::PortId>>)> {
    let mut out: Vec<(Param, Vec<Vec<crate::engine::PortId>>)> = vec![];
    for slot in e.ops.iter().filter(|o| SHADER_OPS.contains(&o.name.as_str())) {
        let port = |name: &str| slot.ports.iter().copied().find(|&p| e.ports[p].name == name);
        let code = |name: &str| port(name).map(|p| e.ports[p].value.as_str().to_string()).unwrap_or_default();
        let mut seen = std::collections::HashSet::new();
        for u in parse_uniforms(&code("Vertex Code")).into_iter().chain(parse_uniforms(&code("Fragment Code"))) {
            if u.hidden || u.name.starts_with('_') || !seen.insert(u.name.clone()) {
                continue;
            }
            let comps: &[&str] = match u.ty.as_str() {
                "vec2" => &["X", "Y"],
                "vec3" => &["X", "Y", "Z"],
                "vec4" => &["X", "Y", "Z", "W"],
                _ => &[""],
            };
            let ports: Option<Vec<_>> = comps.iter().map(|c| port(&if c.is_empty() { u.name.clone() } else { format!("{} {}", u.name, c) })).collect();
            let Some(ports) = ports else { continue };
            if ports.iter().any(|&p| !e.ports[p].links.is_empty()) {
                continue;
            }
            let num = |p: crate::engine::PortId| match &e.ports[p].value {
                Value::Num(n) => *n,
                Value::Bool(b) => *b as i32 as f64,
                _ => 0.0,
            };
            let looks_color = u.color || u.name.to_lowercase().contains("col");
            let (kind, default) = match (u.ty.as_str(), comps.len()) {
                ("float" | "int", _) => (ParamKind::Float { min: u.range.map(|r| r.0), max: u.range.map(|r| r.1) }, json!(num(ports[0]))),
                ("bool", _) => (ParamKind::Bool, json!(num(ports[0]) != 0.0)),
                ("vec2", _) => {
                    let (min, max) = (u.range.map(|r| [r.0, r.0]), u.range.map(|r| [r.1, r.1]));
                    (ParamKind::Point { min, max }, json!([num(ports[0]), num(ports[1])]))
                }
                ("vec3" | "vec4", n) if looks_color => {
                    let a = if n == 4 { num(ports[3]) } else { 1.0 };
                    (ParamKind::Color, json!([num(ports[0]), num(ports[1]), num(ports[2]), a]))
                }
                _ => continue,
            };
            let name = format!("shader/{}", u.name);
            match out.iter_mut().find(|(p, _)| p.name == name) {
                // another pass of the effect: same control, if it is the same kind
                Some((p, groups)) => {
                    if std::mem::discriminant(&p.kind) == std::mem::discriminant(&kind) {
                        groups.push(ports);
                    }
                }
                None => out.push((Param { name, label: u.name.clone(), kind, default }, vec![ports])),
            }
        }
    }
    out
}

/// Three number variables named <prefix>R, <prefix>G and <prefix>B (e.g. "tint R", "tint G", "tint B") become one
/// colour control named "<r>|<g>|<b>", labelled with the prefix, at the place of the R one. Returns its parts.
fn group_rgb(params: &mut Vec<Param>) -> std::collections::HashMap<String, Vec<String>> {
    let mut groups = std::collections::HashMap::new();
    let mut i = 0;
    while i < params.len() {
        let r = &params[i];
        let prefix = match (&r.kind, r.name.strip_suffix('R')) {
            (ParamKind::Float { .. }, Some(p)) if !p.is_empty() && !r.name.contains('/') => p.to_string(),
            _ => {
                i += 1;
                continue;
            }
        };
        let find = |c: char| params.iter().position(|p| p.name == format!("{prefix}{c}") && matches!(p.kind, ParamKind::Float { .. }));
        let (Some(g), Some(b)) = (find('G'), find('B')) else {
            i += 1;
            continue;
        };
        let names: Vec<String> = [i, g, b].iter().map(|&k| params[k].name.clone()).collect();
        let num = |k: usize| params[k].default.as_f64().unwrap_or(0.0);
        let label = prefix.trim_end_matches(['_', ' ', '-']);
        let c = Param {
            name: names.join("|"),
            label: if label.is_empty() { "color".into() } else { label.to_string() },
            kind: ParamKind::Color,
            default: json!([num(i), num(g), num(b), 1.0]),
        };
        groups.insert(c.name.clone(), names.clone());
        params[i] = c;
        params.retain(|p| p.name != names[1] && p.name != names[2]);
        i = params.iter().position(|p| p.name == names.join("|")).unwrap() + 1;
    }
    groups
}

/// Two number controls named <prefix>X and <prefix>Y (posX / posY, x / y; variables or uniforms alike) become one
/// XY control named "<x name>|<y name>", labelled with the prefix, at the place of the X one. Returns its parts.
fn pair_xy(params: &mut Vec<Param>) -> std::collections::HashMap<String, Vec<String>> {
    let mut pairs = std::collections::HashMap::new();
    let mut i = 0;
    while i < params.len() {
        let x = &params[i];
        let (ParamKind::Float { min: xmin, max: xmax }, Some(prefix)) = (&x.kind, x.name.strip_suffix('X').or_else(|| x.name.strip_suffix('x'))) else {
            i += 1;
            continue;
        };
        let up = x.name.ends_with('X');
        let y_name = format!("{}{}", prefix, if up { 'Y' } else { 'y' });
        let Some(j) = params.iter().position(|p| p.name == y_name && matches!(p.kind, ParamKind::Float { .. })) else {
            i += 1;
            continue;
        };
        let ParamKind::Float { min: ymin, max: ymax } = params[j].kind else { unreachable!() };
        let both = |a: Option<f64>, b: Option<f64>| a.zip(b).map(|(a, b)| [a, b]);
        let label = x.label.strip_suffix(['X', 'x']).unwrap_or(&x.label).trim_end_matches(['_', ' ', '-']);
        let xy = Param {
            name: format!("{}|{}", x.name, y_name),
            label: if label.is_empty() { "xy".into() } else { label.to_string() },
            kind: ParamKind::Point { min: both(*xmin, ymin), max: both(*xmax, ymax) },
            default: json!([x.default.as_f64().unwrap_or(0.0), params[j].default.as_f64().unwrap_or(0.0)]),
        };
        pairs.insert(xy.name.clone(), vec![x.name.clone(), y_name]);
        params[i] = xy;
        params.remove(j);
        if j < i {
            i -= 1;
        }
        i += 1;
    }
    pairs
}

/// Ops showing an image file (their port "File").
const IMAGE_OPS: [&str; 2] = ["Ops.Gl.Texture_v3", "Ops.Gl.Texture_v2"];

/// The image files of a patch's texture ops whose File port nothing links: controls "port/<op id>/File" (the
/// switcher sets the port), labelled "image" (numbered when there are several).
fn images(e: &Engine) -> Vec<Param> {
    let ports: Vec<(String, Json)> = e
        .ops
        .iter()
        .filter(|o| IMAGE_OPS.contains(&o.name.as_str()))
        .filter_map(|o| {
            let p = o.ports.iter().copied().find(|&p| e.ports[p].name == "File")?;
            e.ports[p].links.is_empty().then(|| (o.id.clone(), json!(e.ports[p].value.as_str())))
        })
        .collect();
    let n = ports.len();
    ports
        .into_iter()
        .enumerate()
        .map(|(k, (op, default))| Param { name: format!("port/{}/File", op), label: if n > 1 { format!("image {}", k + 1) } else { "image".into() }, kind: ParamKind::Image, default })
        .collect()
}

fn to_value(v: &Json) -> Option<Value> {
    Some(match v {
        Json::Number(n) => Value::Num(n.as_f64()?),
        Json::Bool(b) => Value::Bool(*b),
        Json::String(s) => Value::Str(s.as_str().into()),
        _ => return None,
    })
}

/// How long a live frame may go on triggering once it has triggered very often (`Engine::trigger_limit`).
const LIVE_TRIGGERS: std::time::Duration = std::time::Duration::from_secs(2);

impl Content for Patch {
    fn set_live(&mut self) {
        self.engine.trigger_limit = Some(LIVE_TRIGGERS);
        self.engine.background_loading = true;
    }

    fn frame(&mut self, time: f64, fbo: GLuint) {
        self.engine.cgl.target_fbo = fbo;
        self.engine.loading = false;
        self.engine.fps_limit_slack_ms = 1.0;
        self.engine.frame(self.base + time);
    }

    /// The patch variables (numbers, bools, strings) as loaded, but the switcher's own and those starting with "_";
    /// then the unlinked uniforms of its shaders (`shader_uniforms`).
    fn params(&self) -> Vec<Param> {
        self.params.clone()
    }

    fn set_param(&mut self, name: &str, v: &Json) {
        // an XY or colour control: [x, y] or [r, g, b, a] to its parts (a colour's alpha has none)
        if let Some(parts) = self.pairs.get(name).cloned() {
            if let Some(a) = v.as_array().filter(|a| a.len() >= parts.len()) {
                for (part, v) in parts.iter().zip(a.clone()) {
                    self.set_param(part, &v);
                }
            }
            return;
        }
        // "port/<op id>/<port name>": a port set directly (a value edited in the cables editor)
        if let Some((op, port)) = name.strip_prefix("port/").and_then(|r| r.split_once('/')) {
            let e = &mut self.engine;
            if let Some(p) = e.ops.iter().position(|o| o.id == op).and_then(|o| e.find_port(o, port)) {
                if e.ports[p].links.is_empty() {
                    e.set(p, Value::from_json(v));
                }
            }
            return;
        }
        if let Some(groups) = self.uniform_ports.get(name) {
            // a number or bool for one port, [x, y(, z, w)] for a vector's components; in every shader declaring it
            let vals: Vec<Value> = match v {
                Json::Array(a) => a.iter().filter_map(to_value).collect(),
                v => to_value(v).into_iter().collect(),
            };
            for ports in groups {
                for (&p, val) in ports.iter().zip(vals.iter()) {
                    self.engine.set(p, val.clone());
                }
            }
            return;
        }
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

    fn load(name: &str, patch: Json) -> (Headless, Patch) {
        let ctx = Headless::new(16, 16).unwrap();
        let path = std::env::temp_dir().join(format!("cn-{}-{}.json", name, std::process::id()));
        std::fs::write(&path, patch.to_string()).unwrap();
        let p = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0).unwrap().0;
        let _ = std::fs::remove_file(&path);
        (ctx, p)
    }

    /// Repeats in repeats: the live frame ends with a panic (the source catches it) instead of never.
    #[test]
    fn endless_triggers_end_a_live_frame() {
        let _gl = crate::gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let link = |a: &str, p: &str, b: &str, q: &str| json!({"objOut": a, "portOut": p, "objIn": b, "portIn": q});
        let repeat = |id: &str, n: f64, out: Json| json!({"id": id, "objName": "Ops.Trigger.Repeat_v2", "portsIn": [{"name": "Repeats", "value": n}], "portsOut": [{"name": "Next", "links": out}]});
        let patch = |n: f64| json!({"ops": [
            {"id": "loop", "objName": "Ops.Gl.MainLoop_v2", "portsOut": [{"name": "trigger", "links": [link("loop", "trigger", "a", "Execute")]}]},
            repeat("a", n, json!([link("a", "Next", "b", "Execute")])),
            repeat("b", n, json!([])),
        ]});
        let (ctx, mut p) = load("repeat", patch(1e6));
        p.set_live();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.frame(0.0, ctx.fbo)));
        let e = *r.expect_err("it ends").downcast::<String>().unwrap();
        assert!(e.contains("endless triggers") && e.contains("Ops.Trigger.Repeat_v2"), "{}", e);
        // many, but not endless
        let (ctx, mut p) = load("repeat", patch(600.0));
        p.set_live();
        p.frame(0.0, ctx.fbo);
        p.frame(0.02, ctx.fbo);
    }

    /// Absurd counts and sizes: each is limited and logged once, and the patch goes on.
    #[test]
    fn counts_from_ports_are_limited() {
        let _gl = crate::gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let op = |id: &str, name: &str, port: &str, v: f64| json!({"id": id, "objName": name, "portsIn": [{"name": port, "value": v}]});
        let (_ctx, p) = load("limits", json!({"ops": [
            op("a", "Ops.Array.Array_v2", "Array length", 1e15),
            op("b", "Ops.String.LeftPad_v2", "Num", 1e15),
            op("c", "Ops.Math.GaussianRandomArray", "Num", 1e15),
        ]}));
        for what in ["Array", "LeftPad", "GaussianRandomArray"] {
            assert_eq!(p.engine.log.iter().filter(|l| l.starts_with(&format!("{}: ", what))).count(), 1, "{}: {:?}", what, p.engine.log);
        }
    }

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

    /// A variable's op title sets its range or hides it; three variables <p>R, <p>G, <p>B are one colour control.
    #[test]
    fn variable_marks_and_colours() {
        let _gl = crate::gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = Headless::new(16, 16).unwrap();
        let dir = std::env::temp_dir().join(format!("cn-marks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let set = |id: &str, var: &str, v: f64, title: &str| json!({"id": id, "objName": "Ops.Vars.VarSetNumber_v2", "uiAttribs": {"title": title},
            "portsIn": [{"name": "Variable", "value": var}, {"name": "Value", "value": v}]});
        let patch = json!({"ops": [set("a", "rings", 7.0, "rings  range 2 30"), set("b", "secret", 1.0, "secret hidden"),
            set("c", "tint R", 1.0, ""), set("d", "tint G", 0.5, ""), set("e", "tint B", 0.25, ""), set("f", "speed", 1.0, "VarSetNumber")]});
        let path = dir.join("patch.json");
        std::fs::write(&path, patch.to_string()).unwrap();
        let (mut p, _) = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let params = p.params();
        let got: Vec<(&str, &str, Json)> = params.iter().map(|q| (q.name.as_str(), q.label.as_str(), q.to_json()["kind"].clone())).collect();
        assert_eq!(got, [("rings", "rings", json!("float")), ("speed", "speed", json!("float")), ("tint R|tint G|tint B", "tint", json!("color"))]);
        assert_eq!(params[0].kind, ParamKind::Float { min: Some(2.0), max: Some(30.0) });
        assert_eq!(params[1].kind, ParamKind::Float { min: None, max: None });
        assert_eq!(params[2].default, json!([1.0, 0.5, 0.25, 1.0]));
        p.set_param("tint R|tint G|tint B", &json!([0.1, 0.2, 0.3, 1.0]));
        p.frame(0.0, 0);
        assert_eq!((p.number("tint R"), p.number("tint G"), p.number("tint B")), (Some(0.1), Some(0.2), Some(0.3)));
    }

    /// Tutorial 16d2 (the ring tunnel from ops) has the controls of its shader twin 16d: sliders and colour pickers.
    #[test]
    fn tutorial_op_version_controls() {
        let _gl = crate::gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = Headless::new(32, 18).unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tutorial/show/9-ducky/16d2-ring-tunnel-ops/patch.json");
        let (p, _) = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0).unwrap();
        let got: Vec<(String, Json)> = p.params().iter().map(|q| (q.label.clone(), q.to_json()["kind"].clone())).collect();
        for want in [("rings", "float"), ("twist", "float"), ("speed", "float"), ("colA", "color"), ("colB", "color"), ("colC", "color"), ("bg", "color"), ("gain", "float")] {
            assert!(got.contains(&(want.0.to_string(), json!(want.1))), "{:?} in {:?}", want, got);
        }
        let rings = p.params().into_iter().find(|q| q.label == "rings").unwrap();
        assert_eq!(rings.kind, ParamKind::Float { min: Some(9.0), max: Some(90.0) });
    }

    /// A lower third of shows/bauchbinde: its two texts are the string variables "name" and "role", text
    /// fields in the SEL strip, and setting one changes what its TextTexture draws.
    #[test]
    fn lower_third_texts_are_params() {
        let _gl = crate::gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = Headless::new(64, 36).unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../shows/bauchbinde/video/03-lt-neoscon-bar/patch.json");
        let (mut p, _) = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0).unwrap();
        let params = p.params();
        let text: Vec<(&str, Json)> = params.iter().filter(|q| q.to_json()["kind"] == "text").map(|q| (q.name.as_str(), q.default.clone())).collect();
        assert_eq!(text, [("name", json!("Alex Beispiel")), ("role", json!("Neos Core Team"))]);
        p.set_param("name", &json!("Ada Lovelace"));
        p.frame(0.0, 0);
        let e = &p.engine;
        let texts: Vec<String> = (0..e.ops.len())
            .filter(|&o| e.ops[o].name.starts_with("Ops.Gl.Textures.TextTexture"))
            .map(|o| e.get(e.find_port(o, "text").unwrap()).as_str())
            .collect();
        assert_eq!(texts, ["Ada Lovelace", "Neos Core Team"]);
    }

    /// The NeosCon text key: its text is a variable, posX / posY one XY control (both uniforms set from it), and a
    /// logo key's image file a control that takes another file (an absolute path: the show's images).
    #[test]
    fn xy_pairs_texts_and_images() {
        let _gl = crate::gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = Headless::new(64, 36).unwrap();
        let show = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../shows/neoscon");
        let (mut p, _) = Patch::load(&ctx, &show.join("29-key-text/patch.json").to_string_lossy(), None, 10.0).unwrap();
        let params = p.params();
        let names: Vec<(&str, &str, Json)> = params.iter().map(|q| (q.name.as_str(), q.label.as_str(), q.to_json()["kind"].clone())).collect();
        assert!(names.contains(&("text", "text", json!("text"))), "{:?}", names);
        assert!(names.contains(&("shader/posX|shader/posY", "pos", json!("point"))), "{:?}", names);
        assert!(!names.iter().any(|n| n.0 == "shader/posX" || n.0 == "shader/posY"));
        let xy = params.iter().find(|q| q.label == "pos").unwrap();
        assert_eq!(xy.default, json!([0.5, 0.55]));
        assert_eq!(xy.kind, ParamKind::Point { min: Some([0.0, 0.0]), max: Some([1.0, 1.0]) });
        p.set_param("shader/posX|shader/posY", &json!([0.25, 0.75]));
        p.set_param("text", &json!("HELLO"));
        p.frame(0.0, 0);
        let e = &p.engine;
        let shader = (0..e.ops.len()).find(|&o| SHADER_OPS.contains(&e.ops[o].name.as_str())).unwrap();
        let num = |n: &str| match e.get(e.find_port(shader, n).unwrap()) { Value::Num(v) => *v, _ => f64::NAN };
        assert_eq!((num("posX"), num("posY")), (0.25, 0.75));
        let tt = (0..e.ops.len()).find(|&o| e.ops[o].name.starts_with("Ops.Gl.Textures.TextTexture")).unwrap();
        assert_eq!(e.get(e.find_port(tt, "text").unwrap()).as_str(), "HELLO");

        let (mut p, _) = Patch::load(&ctx, &show.join("26-key-logo-neoscon/patch.json").to_string_lossy(), None, 10.0).unwrap();
        let img: Vec<Param> = p.params().into_iter().filter(|q| q.kind == ParamKind::Image).collect();
        assert_eq!(img.len(), 1);
        assert_eq!((img[0].label.as_str(), img[0].default.clone()), ("image", json!("neoscon.png")));
        let e = &p.engine;
        let tex = (0..e.ops.len()).find(|&o| IMAGE_OPS.contains(&e.ops[o].name.as_str())).unwrap();
        let width = |e: &Engine| match e.get(e.find_port(tex, "Width").unwrap()) { Value::Num(v) => *v, _ => f64::NAN };
        let before = width(e);
        let other = show.join("27-key-logo-sandstorm/sandstorm.png").canonicalize().unwrap();
        let want = crate::image::decode(&std::fs::read(&other).unwrap()).unwrap().width as f64;
        assert_ne!(before, want, "the two logos differ in width");
        p.set_param(&img[0].name, &json!(other.to_string_lossy()));
        p.frame(0.0, 0);
        assert_eq!(width(&p.engine), want);
    }

    /// Live, an image set while the patch runs is read in the background: the old one stays until then, of several
    /// changes in a row the last one is shown in the end, and a file that is no image changes nothing.
    #[test]
    fn live_images_load_in_the_background() {
        let _gl = crate::gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cn-bg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for w in [2u32, 300, 5, 7] {
            std::fs::write(dir.join(format!("{}.png", w)), crate::png::encode_rgba(w, 300, &vec![9u8; (w * 300 * 4) as usize])).unwrap();
        }
        std::fs::write(dir.join("bad.png"), "no").unwrap();
        let ctx = Headless::new(16, 16).unwrap();
        let path = dir.join("patch.json");
        std::fs::write(&path, json!({"ops": [{"id": "t", "objName": "Ops.Gl.Texture_v2", "portsIn": [{"name": "File", "value": "2.png"}]}]}).to_string()).unwrap();
        let (mut p, _) = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0).unwrap();
        p.set_live();
        let (file, width) = (p.engine.find_port(0, "File").unwrap(), p.engine.find_port(0, "Width").unwrap());
        let set = |p: &mut Patch, n: &str| p.engine.set(file, Value::Str(n.into()));
        p.frame(0.0, ctx.fbo);
        assert_eq!(p.engine.num(width), 2.0, "there from the first frame");
        for n in ["300.png", "5.png", "7.png"] {
            set(&mut p, n);
            assert_eq!(p.engine.num(width), 2.0, "the old one stays");
        }
        let mut seen = vec![2.0];
        let t = std::time::Instant::now();
        while *seen.last().unwrap() != 7.0 && t.elapsed().as_secs() < 10 {
            p.frame(t.elapsed().as_secs_f64(), ctx.fbo);
            let w = p.engine.num(width);
            if *seen.last().unwrap() != w {
                seen.push(w);
            }
        }
        assert_eq!(seen, [2.0, 300.0, 7.0]);
        set(&mut p, "bad.png");
        let t = std::time::Instant::now();
        while !p.engine.log.iter().any(|l| l.contains("bad.png")) && t.elapsed().as_secs() < 10 {
            p.frame(20.0 + t.elapsed().as_secs_f64(), ctx.fbo);
        }
        assert!(p.engine.log.iter().any(|l| l.contains("bad.png")) && p.engine.num(width) == 7.0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Serialized GL: a thread gives its turn up while it reads or waits, another one renders meanwhile, and the first
    /// one's context is current again afterwards (also when what it did panicked).
    #[test]
    fn others_render_without_the_turn() {
        use crate::gl::{self, SERIALIZE};
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = Headless::new(4, 4).unwrap();
        let group = ctx.share_group();
        ctx.release_current();
        SERIALIZE.store(true, std::sync::atomic::Ordering::Relaxed);
        let clear = |c: &Headless, v: f32| unsafe {
            (c.gl.BindFramebuffer)(gl::FRAMEBUFFER, c.fbo);
            (c.gl.ClearColor)(v, v, v, 1.0);
            (c.gl.Clear)(gl::COLOR_BUFFER_BIT);
        };
        let turn = ctx.turn().unwrap();
        clear(&ctx, 1.0);
        // it waits for the other thread's frame, which needs the turn: without giving it up this never ends
        let px = gl::without_turn(|| {
            std::thread::scope(|s| {
                s.spawn(move || {
                    let group = group;
                    let guard = gl::serial();
                    let other = Headless::new_shared(&group, 4, 4).unwrap();
                    clear(&other, 0.0);
                    let px = other.read_rgba()[0];
                    other.destroy();
                    drop(guard);
                    px
                })
                .join()
                .unwrap()
            })
        });
        assert_eq!((px, ctx.read_rgba()[0]), (0, 255));
        let r = std::panic::catch_unwind(|| gl::without_turn(|| panic!("while reading")));
        assert!(r.is_err());
        assert_eq!(ctx.read_rgba()[0], 255);
        drop(turn);
        assert!(gl::serial().is_some(), "the next one gets its turn");
        SERIALIZE.store(false, std::sync::atomic::Ordering::Relaxed);
        ctx.make_current_surfaceless();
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

    #[test]
    fn uniform_declarations_and_comments() {
        let u = parse_uniforms("IN vec2 texCoord;\nUNI float resX;\nUNI float speed; // range 0 2\nUNI vec3 tint; // colour\nuniform bool a, b;\nUNI float _hid;\nUNI float k[4];\nUNI sampler2D tex; // hidden");
        let names: Vec<(&str, &str)> = u.iter().map(|u| (u.ty.as_str(), u.name.as_str())).collect();
        assert_eq!(names, [("float", "resX"), ("float", "speed"), ("vec3", "tint"), ("bool", "a"), ("bool", "b"), ("float", "_hid"), ("sampler2D", "tex")]);
        assert_eq!(u[1].range, Some((0.0, 2.0)));
        assert!(u[2].color && u[6].hidden && !u[0].color);
    }

    /// A CustomShader's unlinked uniforms are controls (a linked one is not); setting one reaches its ports.
    #[test]
    fn shader_uniforms_are_params() {
        let _gl = crate::gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = Headless::new(16, 16).unwrap();
        let dir = std::env::temp_dir().join(format!("cn-uni-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let frag = "IN vec2 texCoord;\nUNI float time;\nUNI float amount; // range 0 4\nUNI vec3 color1;\nUNI vec2 center;\nUNI bool mirror;\nUNI float secret; // hidden\n{{MODULES_HEAD}}\nvoid main() { outColor = vec4(color1 * amount, 1.0); }";
        let patch = json!({"ops": [
            {"id": "timer", "objName": "Ops.Anim.Timer_v2", "portsOut": [{"name": "Time", "links": [{"objOut": "timer", "portOut": "Time", "objIn": "sh", "portIn": "time"}]}]},
            {"id": "sh", "objName": "Ops.Gl.Shader.CustomShader_v2", "portsIn": [
                {"name": "Fragment Code", "value": frag}, {"name": "amount", "value": 1.5}, {"name": "color1 X", "value": 1}, {"name": "color1 Y", "value": 0.5},
                {"name": "color1 Z", "value": 0}, {"name": "mirror", "value": true}]},
            {"id": "pass2", "objName": "Ops.Gl.Shader.CustomShader_v2", "portsIn": [{"name": "Fragment Code", "value": "UNI float amount;\n{{MODULES_HEAD}}\nvoid main() { outColor = vec4(amount); }"}]}
        ]});
        let path = dir.join("patch.json");
        std::fs::write(&path, patch.to_string()).unwrap();
        let (mut p, _) = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let params = p.params();
        let got: Vec<(&str, &str, Json)> = params.iter().map(|q| (q.name.as_str(), q.label.as_str(), q.default.clone())).collect();
        assert_eq!(got, [
            ("shader/amount", "amount", json!(1.5)),
            ("shader/color1", "color1", json!([1.0, 0.5, 0.0, 1.0])),
            ("shader/center", "center", json!([0.0, 0.0])),
            ("shader/mirror", "mirror", json!(true)),
        ], "time is linked, secret hidden");
        assert_eq!(params[0].kind, ParamKind::Float { min: Some(0.0), max: Some(4.0) });
        assert_eq!(params[1].kind, ParamKind::Color);
        p.set_param("shader/color1", &json!([0.25, 0.75, 1.0, 1.0]));
        p.set_param("shader/amount", &json!(3));
        let port = |op: &str, n: &str| p.engine.find_port(p.engine.ops.iter().position(|o| o.id == op).unwrap(), n).unwrap();
        assert_eq!((p.engine.num(port("sh", "color1 Y")), p.engine.num(port("sh", "amount"))), (0.75, 3.0));
        assert_eq!(p.engine.num(port("pass2", "amount")), 3.0, "the second pass's amount too");
        // a port by op id and name (the editor's value edits); a linked one is the patch's own
        let (amount, time) = (port("sh", "amount"), port("sh", "time"));
        p.set_param("port/sh/amount", &json!(0.5));
        p.set_param("port/sh/time", &json!(99));
        assert_eq!(p.engine.num(amount), 0.5);
        assert_ne!(p.engine.num(time), 99.0);
    }
}
