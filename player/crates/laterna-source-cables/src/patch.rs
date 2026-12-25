//! A cables patch as a live source (`laterna_source::Source`): its variables and its shaders' uniforms become
//! controls, its number variables the numbers it publishes.

mod combined_controls;
mod images;
mod marks;
mod shader_uniforms;
mod variables;
mod videos;

use std::path::Path;
use laterna_base_gl::{GLuint, OffscreenGlContext};
use laterna_source::{Env, Param, ParamValue, Source};
use serde_json::Value as Json;
use crate::engine::{Engine, Value};
use combined_controls::{group_rgb, pair_xy};
use images::images;
use shader_uniforms::shader_uniforms;
use variables::variables;
use videos::video_loops;

/// Variables set or read from outside the patch: `onAir` (1 while it is on air), `outSeconds` (how long it takes to go);
/// not controls.
pub const SWITCHER_VARS: [&str; 2] = ["onAir", "outSeconds"];

/// A cables patch as a source.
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
    /// patch's folder. The engine's clock starts at `base`; `env`: live or a render, Math.random's seed.
    pub fn load(ctx: &OffscreenGlContext, path: &str, assets: Option<&Path>, base: f64, env: Env) -> Result<(Patch, crate::engine::LoadReport), String> {
        let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path, e))?;
        let patch: Json = serde_json::from_str(&src).map_err(|e| format!("{}: {}", path, e))?;
        // The GL function table is plain function pointers (Copy): every engine gets its own copy.
        let mut e = Engine::new(crate::cgl::Cgl::new(ctx.gl, ctx.width, ctx.height), env);
        e.now = base;
        e.assets_dir = Some(match assets {
            Some(a) => a.to_path_buf(),
            None => Path::new(path).parent().map(|p| p.to_path_buf()).unwrap_or_default(),
        });
        let report = e.load(&patch, &crate::ops::registry());
        if env.live {
            e.trigger_limit = Some(LIVE_TRIGGERS);
        }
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
        params.extend(video_loops(&e));
        Ok((Patch { engine: e, base, logged: 0, note, params, uniform_ports, pairs }, report))
    }
}

/// A control's value as a port or variable takes it: a number, a bool, a string (a colour or point: its numbers).
fn to_value(v: &ParamValue) -> Value {
    match v {
        ParamValue::Float(n) => Value::Num(*n),
        ParamValue::Bool(b) => Value::Bool(*b),
        ParamValue::Text(s) => Value::Str(s.as_str().into()),
        ParamValue::Color(_) | ParamValue::Point(_) => Value::Arr(std::rc::Rc::new(v.numbers())),
    }
}

/// How long a live frame may go on triggering once it has triggered very often (`Engine::trigger_limit`).
const LIVE_TRIGGERS: std::time::Duration = std::time::Duration::from_secs(2);

impl Source for Patch {
    fn set_audio_level(&mut self, level: f32) {
        self.engine.audio_level = level;
    }

    fn set_sound_follow(&mut self, follow: Option<laterna_source::SoundFollow>) {
        self.engine.sound_follow = follow;
    }

    fn frame(&mut self, time: f64, fbo: GLuint) {
        self.engine.cgl.target_fbo = fbo;
        self.engine.loading = false;
        self.engine.fps_limit_slack_ms = 1.0;
        let is_first = self.engine.frame == 0;
        if is_first && self.engine.live {
            // it goes on air as it is: drawn twice, as an op may read what a later one draws (a render does not: cables shows
            // that first frame, and it is compared)
            self.engine.frame(self.base + time);
            self.engine.background_loading = true;
        }
        self.engine.frame(self.base + time);
    }

    /// The patch variables (numbers, bools, strings) as loaded, but `SWITCHER_VARS` and those starting with "_";
    /// then the unlinked uniforms of its shaders (`shader_uniforms`).
    fn params(&self) -> Vec<Param> {
        self.params.clone()
    }

    fn set_param(&mut self, name: &str, v: &ParamValue) {
        // an XY or colour control: [x, y] or [r, g, b, a] to its parts (a colour's alpha has none)
        if let Some(parts) = self.pairs.get(name).cloned() {
            let numbers = v.numbers();
            if numbers.len() >= parts.len() {
                for (part, n) in parts.iter().zip(numbers) {
                    self.set_param(part, &ParamValue::Float(n));
                }
            }
            return;
        }
        // "port/<op id>/<port name>": a port set directly (a value edited in the cables editor)
        if let Some((op, port)) = name.strip_prefix("port/").and_then(|r| r.split_once('/')) {
            let e = &mut self.engine;
            if let Some(p) = e.ops.iter().position(|o| o.id == op).and_then(|o| e.find_port(o, port)) {
                if e.ports[p].links.is_empty() {
                    e.set(p, to_value(v));
                }
            }
            return;
        }
        if let Some(groups) = self.uniform_ports.get(name) {
            // a number or bool for one port, [x, y(, z, w)] for a vector's components; in every shader declaring it
            let vals: Vec<Value> = match v {
                ParamValue::Color(_) | ParamValue::Point(_) => v.numbers().into_iter().map(Value::Num).collect(),
                v => vec![to_value(v)],
            };
            for ports in groups {
                for (&p, val) in ports.iter().zip(vals.iter()) {
                    self.engine.set(p, val.clone());
                }
            }
            return;
        }
        if !matches!(v, ParamValue::Color(_) | ParamValue::Point(_)) {
            self.engine.set_var_value(name, to_value(v));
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
    use laterna_source::ParamKind;
    use serde_json::json;
    use super::*;
    use super::images::IMAGE_OPS;
    use super::shader_uniforms::SHADER_OPS;

    fn value(v: Json) -> ParamValue {
        ParamValue::from_json(&v).unwrap()
    }

    const RENDER: Env = Env::render(Env::PROTOCOL_SEED);
    const LIVE: Env = Env::live(Env::PROTOCOL_SEED);

    fn load(name: &str, env: Env, patch: Json) -> (OffscreenGlContext, Patch) {
        let ctx = OffscreenGlContext::new(16, 16).unwrap();
        let path = std::env::temp_dir().join(format!("cn-{}-{}.json", name, std::process::id()));
        std::fs::write(&path, patch.to_string()).unwrap();
        let p = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0, env).unwrap().0;
        let _ = std::fs::remove_file(&path);
        (ctx, p)
    }

    /// Repeats in repeats: the live frame ends with a panic (the source catches it) instead of never.
    #[test]
    fn endless_triggers_end_a_live_frame() {
        let _gl = laterna_base_gl::TEST_LOCK.lock();
        let link = |a: &str, p: &str, b: &str, q: &str| json!({"objOut": a, "portOut": p, "objIn": b, "portIn": q});
        let repeat = |id: &str, n: f64, out: Json| json!({"id": id, "objName": "Ops.Trigger.Repeat_v2", "portsIn": [{"name": "Repeats", "value": n}], "portsOut": [{"name": "Next", "links": out}]});
        let patch = |n: f64| json!({"ops": [
            {"id": "loop", "objName": "Ops.Gl.MainLoop_v2", "portsOut": [{"name": "trigger", "links": [link("loop", "trigger", "a", "Execute")]}]},
            repeat("a", n, json!([link("a", "Next", "b", "Execute")])),
            repeat("b", n, json!([])),
        ]});
        let (ctx, mut p) = load("repeat", LIVE, patch(1e6));
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.frame(0.0, ctx.fbo)));
        let e = *r.expect_err("it ends").downcast::<String>().unwrap();
        assert!(e.contains("endless triggers") && e.contains("Ops.Trigger.Repeat_v2"), "{}", e);
        // many, but not endless
        let (ctx, mut p) = load("repeat", LIVE, patch(600.0));
        p.frame(0.0, ctx.fbo);
        p.frame(0.02, ctx.fbo);
    }

    /// Absurd counts and sizes: each is limited and logged once, and the patch goes on.
    #[test]
    fn counts_from_ports_are_limited() {
        let _gl = laterna_base_gl::TEST_LOCK.lock();
        let op = |id: &str, name: &str, port: &str, v: f64| json!({"id": id, "objName": name, "portsIn": [{"name": port, "value": v}]});
        let (_ctx, p) = load("limits", RENDER, json!({"ops": [
            op("a", "Ops.Array.Array_v2", "Array length", 1e15),
            op("b", "Ops.String.LeftPad_v2", "Num", 1e15),
            op("c", "Ops.Math.GaussianRandomArray", "Num", 1e15),
        ]}));
        for what in ["Array", "LeftPad", "GaussianRandomArray"] {
            assert_eq!(p.engine.log.iter().filter(|l| l.starts_with(&format!("{}: ", what))).count(), 1, "{}: {:?}", what, p.engine.log);
        }
    }

    /// A patch's variables are its controls (not `SWITCHER_VARS`); a value set shows in the next frame.
    #[test]
    fn patch_variables_are_params() {
        let _gl = laterna_base_gl::TEST_LOCK.lock();
        let ctx = OffscreenGlContext::new(16, 16).unwrap();
        let dir = std::env::temp_dir().join(format!("cn-vars-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let set = |id: &str, var: &str, v: Json| json!({"id": id, "objName": "Ops.Vars.VarSetNumber_v2", "portsIn": [{"name": "Variable", "value": var}, {"name": "Value", "value": v}]});
        let patch = json!({"ops": [set("a", "speed", json!(0.5)), set("b", "onAir", json!(1)), set("c", "_hidden", json!(1))]});
        let path = dir.join("patch.json");
        std::fs::write(&path, patch.to_string()).unwrap();
        let (mut p, _) = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0, RENDER).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let params = p.params();
        assert_eq!(params.iter().map(|q| q.name.as_str()).collect::<Vec<_>>(), ["speed"], "not SWITCHER_VARS, not _");
        assert_eq!(params[0].default, value(json!(0.5)));
        assert_eq!(params[0].to_json()["kind"], "float");
        p.set_param("speed", &value(json!(2.5)));
        p.frame(0.0, 0);
        assert_eq!(p.number("speed"), Some(2.5));
        assert_eq!(p.params()[0].default, value(json!(0.5)), "the default stays the loaded value");
    }

    /// A variable's op title sets its range or hides it; three variables <p>R, <p>G, <p>B are one colour control.
    #[test]
    fn variable_marks_and_colours() {
        let _gl = laterna_base_gl::TEST_LOCK.lock();
        let ctx = OffscreenGlContext::new(16, 16).unwrap();
        let dir = std::env::temp_dir().join(format!("cn-marks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let set = |id: &str, var: &str, v: f64, title: &str| json!({"id": id, "objName": "Ops.Vars.VarSetNumber_v2", "uiAttribs": {"title": title},
            "portsIn": [{"name": "Variable", "value": var}, {"name": "Value", "value": v}]});
        let patch = json!({"ops": [set("a", "rings", 7.0, "rings  range 2 30"), set("b", "secret", 1.0, "secret hidden"),
            set("c", "tint R", 1.0, ""), set("d", "tint G", 0.5, ""), set("e", "tint B", 0.25, ""), set("f", "speed", 1.0, "VarSetNumber")]});
        let path = dir.join("patch.json");
        std::fs::write(&path, patch.to_string()).unwrap();
        let (mut p, _) = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0, RENDER).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let params = p.params();
        let got: Vec<(&str, &str, Json)> = params.iter().map(|q| (q.name.as_str(), q.label.as_str(), q.to_json()["kind"].clone())).collect();
        assert_eq!(got, [("rings", "rings", json!("float")), ("speed", "speed", json!("float")), ("tint R|tint G|tint B", "tint", json!("color"))]);
        assert_eq!(params[0].kind, ParamKind::Float { min: Some(2.0), max: Some(30.0) });
        assert_eq!(params[1].kind, ParamKind::Float { min: None, max: None });
        assert_eq!(params[2].default, value(json!([1.0, 0.5, 0.25, 1.0])));
        p.set_param("tint R|tint G|tint B", &value(json!([0.1, 0.2, 0.3, 1.0])));
        p.frame(0.0, 0);
        assert_eq!((p.number("tint R"), p.number("tint G"), p.number("tint B")), (Some(0.1), Some(0.2), Some(0.3)));
    }

    /// A lower third: its two texts are the string variables "name" and "role", text
    /// controls, and setting one changes what its TextTexture draws.
    #[test]
    fn lower_third_texts_are_params() {
        let _gl = laterna_base_gl::TEST_LOCK.lock();
        let ctx = OffscreenGlContext::new(64, 36).unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../shows/showcase/lowerthirds/03-lt-neoscon-bar/patch.json");
        let (mut p, _) = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0, RENDER).unwrap();
        let params = p.params();
        let text: Vec<(&str, Json)> = params.iter().filter(|q| q.to_json()["kind"] == "text").map(|q| (q.name.as_str(), q.default.to_json())).collect();
        assert_eq!(text, [("name", json!("Alex Beispiel")), ("role", json!("Neos Core Team"))]);
        p.set_param("name", &value(json!("Ada Lovelace")));
        p.frame(0.0, 0);
        let e = &p.engine;
        let texts: Vec<String> = (0..e.ops.len())
            .filter(|&o| e.ops[o].name.starts_with("Ops.Gl.Textures.TextTexture"))
            .map(|o| e.get(e.find_port(o, "text").unwrap()).as_str())
            .collect();
        assert_eq!(texts, ["Ada Lovelace", "Neos Core Team"]);
    }

    /// The video key plays once; "loop" is a control that reaches the video's port.
    #[test]
    fn a_video_can_loop_or_not() {
        let _gl = laterna_base_gl::TEST_LOCK.lock();
        let ctx = OffscreenGlContext::new(64, 36).unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../shows/showcase/keys-logos/30-key-video-drop/patch.json");
        let (mut p, _) = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0, RENDER).unwrap();
        let control = p.params().into_iter().find(|q| q.label == "loop").unwrap();
        assert_eq!((control.kind, control.default), (ParamKind::Bool, ParamValue::Bool(false)));
        p.set_param(&control.name, &ParamValue::Bool(true));
        let e = &p.engine;
        let video = e.ops.iter().position(|o| o.name.contains("VideoTexture")).unwrap();
        assert!(e.bool(e.find_port(video, "loop").unwrap()));
    }

    /// The NeosCon text key: its text is a variable, posX / posY one XY control (both uniforms set from it), and a
    /// logo key's image file a control that takes another file (an absolute path: the show's images).
    #[test]
    fn xy_pairs_texts_and_images() {
        let _gl = laterna_base_gl::TEST_LOCK.lock();
        let ctx = OffscreenGlContext::new(64, 36).unwrap();
        let show = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../shows/showcase/keys-logos");
        let (mut p, _) = Patch::load(&ctx, &show.join("29-key-text/patch.json").to_string_lossy(), None, 10.0, RENDER).unwrap();
        let params = p.params();
        let names: Vec<(&str, &str, Json)> = params.iter().map(|q| (q.name.as_str(), q.label.as_str(), q.to_json()["kind"].clone())).collect();
        assert!(names.contains(&("text", "text", json!("text"))), "{:?}", names);
        assert!(names.contains(&("shader/posX|shader/posY", "pos", json!("point"))), "{:?}", names);
        assert!(!names.iter().any(|n| n.0 == "shader/posX" || n.0 == "shader/posY"));
        let xy = params.iter().find(|q| q.label == "pos").unwrap();
        assert_eq!(xy.default, value(json!([0.5, 0.55])));
        assert_eq!(xy.kind, ParamKind::Point { min: Some([0.0, 0.0]), max: Some([1.0, 1.0]) });
        p.set_param("shader/posX|shader/posY", &value(json!([0.25, 0.75])));
        p.set_param("text", &value(json!("HELLO")));
        p.frame(0.0, 0);
        let e = &p.engine;
        let shader = (0..e.ops.len()).find(|&o| SHADER_OPS.contains(&e.ops[o].name.as_str())).unwrap();
        let num = |n: &str| match e.get(e.find_port(shader, n).unwrap()) { Value::Num(v) => *v, _ => f64::NAN };
        assert_eq!((num("posX"), num("posY")), (0.25, 0.75));
        let tt = (0..e.ops.len()).find(|&o| e.ops[o].name.starts_with("Ops.Gl.Textures.TextTexture")).unwrap();
        assert_eq!(e.get(e.find_port(tt, "text").unwrap()).as_str(), "HELLO");

        let (mut p, _) = Patch::load(&ctx, &show.join("26-key-logo-neoscon/patch.json").to_string_lossy(), None, 10.0, RENDER).unwrap();
        let img: Vec<Param> = p.params().into_iter().filter(|q| q.kind == ParamKind::Image).collect();
        assert_eq!(img.len(), 1);
        assert_eq!((img[0].label.as_str(), img[0].default.to_json()), ("image", json!("neoscon.png")));
        let e = &p.engine;
        let tex = (0..e.ops.len()).find(|&o| IMAGE_OPS.contains(&e.ops[o].name.as_str())).unwrap();
        let width = |e: &Engine| match e.get(e.find_port(tex, "Width").unwrap()) { Value::Num(v) => *v, _ => f64::NAN };
        let before = width(e);
        let other = show.join("27-key-logo-sandstorm/sandstorm.png").canonicalize().unwrap();
        let want = laterna_base_media::image::decode(&std::fs::read(&other).unwrap()).unwrap().width as f64;
        assert_ne!(before, want, "the two logos differ in width");
        p.set_param(&img[0].name, &value(json!(other.to_string_lossy())));
        p.frame(0.0, 0);
        assert_eq!(width(&p.engine), want);
    }

    /// Live, an image set while the patch runs is read in the background: the old one stays until then, of several
    /// changes in a row the last one is shown in the end, and a file that is no image changes nothing.
    #[test]
    fn live_images_load_in_the_background() {
        let _gl = laterna_base_gl::TEST_LOCK.lock();
        let dir = std::env::temp_dir().join(format!("cn-bg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for w in [2u32, 300, 5, 7] {
            std::fs::write(dir.join(format!("{}.png", w)), laterna_base_media::png::encode_rgba(w, 300, &vec![9u8; (w * 300 * 4) as usize])).unwrap();
        }
        std::fs::write(dir.join("bad.png"), "no").unwrap();
        let ctx = OffscreenGlContext::new(16, 16).unwrap();
        let path = dir.join("patch.json");
        std::fs::write(&path, json!({"ops": [{"id": "t", "objName": "Ops.Gl.Texture_v2", "portsIn": [{"name": "File", "value": "2.png"}]}]}).to_string()).unwrap();
        let (mut p, _) = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0, LIVE).unwrap();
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

    /// Live, the first frame goes on air: it is whole, also when an op reads what a later one draws in the same frame (without
    /// care it is black here, and the next one nearly white).
    #[test]
    fn the_first_live_frame_is_whole() {
        let _gl = laterna_base_gl::TEST_LOCK.lock();
        let ctx = OffscreenGlContext::new(64, 36).unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../shows/showcase/led-scenes/16-plezier-glass/patch.json");
        let env = Env { sound_inputs: false, ..LIVE };
        let (mut p, _) = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0, env).unwrap();
        let mut brightness = |time: f64| {
            p.frame(time, ctx.fbo);
            let rgba = ctx.read_rgba_from(ctx.fbo);
            rgba.iter().map(|part| *part as f64).sum::<f64>() / rgba.len() as f64
        };
        let (first, second) = (brightness(0.0), brightness(0.02));
        assert!((first - second).abs() < 3.0, "{first} then {second}");
    }

    /// Live, an image chosen for the scene (set before its first frame) is there in the first frame, not the patch's own one.
    #[test]
    fn a_chosen_image_is_in_the_first_live_frame() {
        let _gl = laterna_base_gl::TEST_LOCK.lock();
        let dir = std::env::temp_dir().join(format!("cn-first-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for w in [2u32, 300] {
            std::fs::write(dir.join(format!("{}.png", w)), laterna_base_media::png::encode_rgba(w, 300, &vec![9u8; (w * 300 * 4) as usize])).unwrap();
        }
        let ctx = OffscreenGlContext::new(16, 16).unwrap();
        let path = dir.join("patch.json");
        std::fs::write(&path, json!({"ops": [{"id": "t", "objName": "Ops.Gl.Texture_v2", "portsIn": [{"name": "File", "value": "2.png"}]}]}).to_string()).unwrap();
        let (mut p, _) = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0, LIVE).unwrap();
        let (file, width) = (p.engine.find_port(0, "File").unwrap(), p.engine.find_port(0, "Width").unwrap());
        p.engine.set(file, Value::Str("300.png".into()));
        p.frame(0.0, ctx.fbo);
        assert_eq!(p.engine.num(width), 300.0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Serialized GL: a thread gives its turn up while it reads or waits, another one renders meanwhile, and the first
    /// one's context is current again afterwards (also when what it did panicked).
    #[test]
    fn others_render_without_the_turn() {
        use laterna_base_gl::{self as gl, SERIALIZE};
        let _gl = gl::TEST_LOCK.lock();
        let ctx = OffscreenGlContext::new(4, 4).unwrap();
        let group = ctx.share_group();
        ctx.release_current();
        SERIALIZE.store(true, std::sync::atomic::Ordering::Relaxed);
        let clear = |c: &OffscreenGlContext, v: f32| unsafe {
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
                    let other = OffscreenGlContext::new_shared(&group, 4, 4).unwrap();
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
        let _gl = laterna_base_gl::TEST_LOCK.lock();
        let ctx = OffscreenGlContext::new(64, 64).unwrap();
        let dir = std::env::temp_dir().join(format!("cn-leak-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let patch = json!({"ops": [
            {"id": "loop", "objName": "Ops.Gl.MainLoop_v2", "portsOut": [{"name": "trigger", "links": [{"objOut": "loop", "portOut": "trigger", "objIn": "text", "portIn": "Render"}]}]},
            {"id": "text", "objName": "Ops.Gl.Textures.TextTexture_v6", "portsIn": [{"name": "text", "value": "a"}, {"name": "Reuse Texture", "value": false}]}
        ]});
        let path = dir.join("patch.json");
        std::fs::write(&path, patch.to_string()).unwrap();
        let (mut p, _) = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0, RENDER).unwrap();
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
    fn shader_uniforms_are_params() {
        let _gl = laterna_base_gl::TEST_LOCK.lock();
        let ctx = OffscreenGlContext::new(16, 16).unwrap();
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
        let (mut p, _) = Patch::load(&ctx, &path.to_string_lossy(), None, 10.0, RENDER).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let params = p.params();
        let got: Vec<(&str, &str, ParamValue)> = params.iter().map(|q| (q.name.as_str(), q.label.as_str(), q.default.clone())).collect();
        assert_eq!(got, [
            ("shader/amount", "amount", ParamValue::Float(1.5)),
            ("shader/color1", "color1", ParamValue::Color([1.0, 0.5, 0.0, 1.0])),
            ("shader/center", "center", ParamValue::Point([0.0, 0.0])),
            ("shader/mirror", "mirror", ParamValue::Bool(true)),
        ], "time is linked, secret hidden");
        assert_eq!(params[0].kind, ParamKind::Float { min: Some(0.0), max: Some(4.0) });
        assert_eq!(params[1].kind, ParamKind::Color);
        p.set_param("shader/color1", &value(json!([0.25, 0.75, 1.0, 1.0])));
        p.set_param("shader/amount", &value(json!(3)));
        let port = |op: &str, n: &str| p.engine.find_port(p.engine.ops.iter().position(|o| o.id == op).unwrap(), n).unwrap();
        assert_eq!((p.engine.num(port("sh", "color1 Y")), p.engine.num(port("sh", "amount"))), (0.75, 3.0));
        assert_eq!(p.engine.num(port("pass2", "amount")), 3.0, "the second pass's amount too");
        // a port by op id and name (the editor's value edits); a linked one is the patch's own
        let (amount, time) = (port("sh", "amount"), port("sh", "time"));
        p.set_param("port/sh/amount", &value(json!(0.5)));
        p.set_param("port/sh/time", &value(json!(99)));
        assert_eq!(p.engine.num(amount), 0.5);
        assert_ne!(p.engine.num(time), 99.0);
    }
}
