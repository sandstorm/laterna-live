//! A scene's controls (the page's SEL strip, the controller's faders): its params (its ISF inputs, its cables
//! variables) take values the page sets. They are kept in the show's state and reach every running copy of the scene
//! at once and every new one from its first frame. 14 preset slots per scene store and recall all values and what
//! they follow; reset goes back to the defaults; randomize picks floats, colours and points within their ranges. A
//! value can follow the beat or the sound (beat.rs `Follow`).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::SystemTime;

use laterna_content::{Param, ParamKind};
use laterna_core::catalog::Catalog;
use laterna_core::command::BeatCommand;
use laterna_core::show_state::{Values, PRESETS};
use parking_lot::Mutex;
use serde_json::{json, Value};

use super::beat::{Beat, Ends, Follow};
use laterna_core::show_state::for_content;
use super::source_thread::{Kind, SourceThread, Status, AUDIO};
use super::sources::SourceRegistry;
use super::state::State;

pub struct Controls {
    catalog: Arc<Catalog>,
    state: Arc<State>,
    sources: Arc<SourceRegistry>,
    /// the show's beat and sound, which values can follow
    pub beat: Arc<Beat>,
    /// per id: the controls its content offers (with the file's save time they were read for)
    defs: Mutex<HashMap<String, (Option<SystemTime>, Vec<Param>)>>,
    /// per id: the scene file's save time
    saved: Cached<Option<SystemTime>>,
    rng: Mutex<u64>,
    /// per id and control: the colour as its fader set it
    hues: Mutex<HashMap<(String, String), super::hue::Set>>,
}

impl Controls {
    /// Every new source of `sources` gets the values set and what they follow before its first frame.
    pub fn new(catalog: Arc<Catalog>, state: Arc<State>, sources: Arc<SourceRegistry>, beat: Arc<Beat>) -> Arc<Controls> {
        let rng = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) | 1;
        let c = Arc::new(Controls { catalog, state, sources, beat, defs: Default::default(), saved: Default::default(), rng: Mutex::new(rng), hues: Default::default() });
        let w = Arc::downgrade(&c);
        c.sources.on_new(Box::new(move |id, s| {
            if let Some(c) = w.upgrade() {
                c.prime(id, s);
            }
        }));
        c
    }

    /// The values set on the page and what they follow, for a new source of `id`.
    fn prime(&self, id: &str, s: &SourceThread) {
        for (n, v) in self.state.values(id) {
            s.set_param(&n, self.for_content(v));
        }
        s.set_follows(&self.beat, self.follows_of(id));
    }

    fn for_content(&self, v: Value) -> Value {
        for_content(self.catalog.root(), v)
    }

    /// The controls of the scene `id`: first, for every scene, how strongly the sound moves it; then its own.
    pub fn param_defs(&self, id: &str) -> Vec<Param> {
        let audio = Param { name: AUDIO.into(), label: "audio".into(), kind: ParamKind::Float { min: Some(0.0), max: Some(2.0) }, default: json!(1.0) };
        std::iter::once(audio).chain(self.own_params(id)).collect()
    }

    /// The scene's own controls: what its running content offers, an ISF file's inputs, else none known yet (a cables
    /// patch's variables show once it ran).
    pub fn own_params(&self, id: &str) -> Vec<Param> {
        let Some(e) = self.catalog.find(id) else { return vec![] };
        let mtime = self.saved.get(id, || super::source_thread::stamp(&e.file));
        if let Some((t, d)) = self.defs.lock().get(id) {
            if *t == mtime {
                return d.clone();
            }
        }
        // a copy that has loaded knows (none is an answer too)
        let running = self.sources.running(id).into_iter().find(|s| s.status() == Status::Ready).map(|s| s.params());
        let d = match running {
            Some(p) => p,
            None if Kind::of(&e.file) == Kind::Isf => laterna_content_isf::file_params(&e.file).unwrap_or_default(),
            None => return vec![],
        };
        self.defs.lock().insert(id.to_string(), (mtime, d.clone()));
        d
    }

    /// Whether the controls of `id` are known (an ISF file's, or its content loaded once): none known means none.
    pub fn params_known(&self, id: &str) -> bool {
        self.defs.lock().contains_key(id)
    }

    /// What the values of a source follow; only of controls that are numbers or colours, with ends of their kind.
    fn follows_of(&self, id: &str) -> super::source_thread::Follows {
        let defs = self.param_defs(id);
        let fits = |n: &str, a: &Follow| defs.iter().find(|p| p.name == n).is_none_or(|p| matches!((&p.kind, a.ends), (ParamKind::Float { .. }, Ends::Numbers(..)) | (ParamKind::Color, Ends::Colors(..))));
        Arc::new(self.state.follows(id).iter().filter_map(|(n, v)| Some((n.clone(), Follow::parse(v)?))).filter(|(n, a)| fits(n, a)).collect())
    }

    /// The values of `id` that follow something, as they are now.
    pub fn follow_values(&self, id: &str) -> Values {
        let now = self.beat.now(self.beat.time());
        let level = self.state.values(id).get(AUDIO).and_then(|v| v.as_f64()).unwrap_or(1.0);
        self.follows_of(id).iter().map(|(n, a)| (n.clone(), a.value(n, &now, level))).collect()
    }

    fn set_follows(&self, id: &str, follows: Values) {
        self.state.change(|s| s.set_follows(id, follows));
        let a = self.follows_of(id);
        for s in self.sources.running(id) {
            s.set_follows(&self.beat, a.clone());
        }
    }

    /// The value `name` follows this from now on (null: fixed again, at what it was set to).
    pub fn set_follow(&self, id: &str, name: &str, v: &Value) -> Result<(), String> {
        let mut all = self.state.follows(id);
        if !v.is_null() {
            Follow::parse(v).ok_or("anim {mode: beat | audio, curve, beats | band, each, soft, from, to}")?;
        }
        // what it followed is kept, one per mode, for `next_anim`
        if let Some(old) = all.remove(name).filter(|old| old["mode"] != v["mode"]) {
            self.state.change(|s| s.keep_follow(id, name, old));
        }
        if !v.is_null() {
            all.insert(name.to_string(), v.clone());
        }
        self.set_follows(id, all);
        if v.is_null() {
            let fixed = self.state.values(id).get(name).cloned().or_else(|| self.param_defs(id).iter().find(|p| p.name == name).map(|p| p.default.clone()));
            if let Some(v) = fixed {
                for s in self.sources.running(id) {
                    s.set_param(name, self.for_content(v.clone()));
                }
            }
        }
        Ok(())
    }

    /// The button over a fader: fixed, then with the beat, then with the sound, then fixed again. Beat and sound as they
    /// were last for this value, else: a number goes up and down over 4 beats, or with the level of the bass, between its
    /// value and the farther end of its range; a colour is another one on each beat, or at each hit of the bass.
    pub fn next_anim(&self, id: &str, name: &str) {
        let now = self.state.follows(id).get(name).cloned();
        let mode = match now.as_ref().and_then(|a| a["mode"].as_str()) {
            None => "beat",
            Some("beat") => "audio",
            Some(_) => return self.follow(id, name, &Value::Null),
        };
        if let Some(last) = self.state.read(|s| s.kept_follows(id, name)).get(mode).filter(|a| Follow::parse(a).is_some()) {
            return self.follow(id, name, last);
        }
        let Some(p) = self.own_params(id).into_iter().find(|p| p.name == name) else { return };
        let value = self.state.values(id).get(name).cloned().unwrap_or_else(|| p.default.clone());
        let color = p.kind == ParamKind::Color;
        let (from, to) = match (now, &p.kind) {
            // the ends it has
            (Some(a), _) => (a["from"].clone(), a["to"].clone()),
            (None, ParamKind::Color) => {
                let Some(c) = super::hue::color_of(&value) else { return };
                (json!(c), json!([1.0 - c[0], 1.0 - c[1], 1.0 - c[2], c[3]]))
            }
            (None, ParamKind::Float { min: Some(min), max: Some(max) }) => {
                let v = value.as_f64().unwrap_or(*min);
                (json!(v), json!(if max - v >= v - min { max } else { min }))
            }
            _ => return,
        };
        let a = match (mode, color) {
            ("beat", false) => json!({"mode": "beat", "curve": "sine", "beats": 4, "from": from, "to": to}),
            ("beat", true) => json!({"mode": "beat", "curve": "randomColor", "beats": 1, "from": from, "to": to}),
            (_, false) => json!({"mode": "audio", "band": "bass", "each": "level", "from": from, "to": to}),
            (_, true) => json!({"mode": "audio", "band": "bass", "each": "randomColor", "from": from, "to": to}),
        };
        self.follow(id, name, &a);
    }

    fn follow(&self, id: &str, name: &str, to: &Value) {
        if let Err(e) = self.set_follow(id, name, to) {
            eprintln!("{} {}: {}", id, name, e);
        }
    }

    /// A command to the beat; its settings are kept.
    pub fn beat(&self, c: BeatCommand) {
        if let Some(b) = self.beat.command(c) {
            self.state.change(|s| s.beat = Some(b));
        }
    }

    /// Sets a control of the scene `id` (live wherever it runs). An event fires once and is not kept.
    pub fn set_param(&self, id: &str, name: &str, v: Value) {
        let event = self.param_defs(id).iter().any(|p| p.name == name && p.kind == ParamKind::Event);
        if !event {
            self.state.change(|s| s.set_value(id, name, v.clone()));
        }
        for s in self.sources.running(id) {
            s.set_param(name, self.for_content(v.clone()));
        }
    }

    /// Where the fader of each colour of `id` is (hue.rs), as it is now: {name: 0..1}.
    pub fn hues(&self, id: &str) -> Values {
        let defs = self.own_params(id);
        if !defs.iter().any(|p| p.kind == ParamKind::Color) {
            return Values::new();
        }
        let (values, follows) = (self.state.values(id), self.follow_values(id));
        let set = self.hues.lock();
        let pos = |p: &Param| {
            let now = super::hue::color_of(follows.get(&p.name).or(values.get(&p.name)).unwrap_or(&p.default))?;
            Some((p.name.clone(), json!(super::hue::pos(now, set.get(&(id.to_string(), p.name.clone()))))))
        };
        defs.iter().filter(|p| p.kind == ParamKind::Color).filter_map(pos).collect()
    }

    /// Moves the fader of the colour `name` to `pos` (0..1).
    pub fn set_hue(&self, id: &str, name: &str, pos: f64) {
        let Some(p) = self.own_params(id).into_iter().find(|p| p.name == name && p.kind == ParamKind::Color) else { return };
        let Some(now) = super::hue::color_of(self.state.values(id).get(name).unwrap_or(&p.default)) else { return };
        let key = (id.to_string(), name.to_string());
        let set = {
            let mut hues = self.hues.lock();
            let set = super::hue::moved(now, hues.get(&key), pos);
            hues.insert(key, set);
            set
        };
        self.set_param(id, name, set.value());
    }

    /// Sets all controls of `id` to `values`, the ones missing there to their defaults.
    fn set_all(&self, id: &str, values: Values) {
        let defs = self.param_defs(id);
        let running = self.sources.running(id);
        for p in defs.iter().filter(|p| p.kind != ParamKind::Event) {
            let v = values.get(&p.name).cloned().unwrap_or_else(|| p.default.clone());
            for s in &running {
                s.set_param(&p.name, self.for_content(v.clone()));
            }
        }
        self.state.change(|s| s.set_values(id, values));
    }

    /// Back to the defaults, nothing animated.
    pub fn reset(&self, id: &str) {
        self.set_follows(id, Values::new());
        self.set_all(id, Values::new());
    }

    /// Stores the current values, and what they follow, in slot `k` (1..=14).
    pub fn store_preset(&self, id: &str, k: usize) {
        if !(1..=PRESETS).contains(&k) {
            return;
        }
        let values = self.state.values(id);
        let snap: Values = self.param_defs(id).iter().filter(|p| p.kind != ParamKind::Event).map(|p| (p.name.clone(), values.get(&p.name).cloned().unwrap_or_else(|| p.default.clone()))).collect();
        self.state.change(|s| s.store_preset(id, k, snap));
    }

    /// Recalls slot `k` (an empty slot does nothing).
    pub fn recall_preset(&self, id: &str, k: usize) {
        if let Some((values, follows)) = self.state.read(|s| s.preset(id, k)) {
            self.set_follows(id, follows);
            self.set_all(id, values);
        }
    }

    /// New values for the floats (with a range), colours (alpha kept) and points (with a range).
    pub fn randomize(&self, id: &str) {
        let mut values = self.state.values(id);
        let rnd = || {
            let mut r = self.rng.lock();
            *r ^= *r << 13;
            *r ^= *r >> 7;
            *r ^= *r << 17;
            (*r >> 11) as f64 / (1u64 << 53) as f64
        };
        for p in self.own_params(id) {
            let v = match &p.kind {
                ParamKind::Float { min: Some(a), max: Some(b) } => json!(a + (b - a) * rnd()),
                ParamKind::Color => {
                    let cur = values.get(&p.name).unwrap_or(&p.default);
                    let alpha = cur.get(3).and_then(|a| a.as_f64()).unwrap_or(1.0);
                    json!([rnd(), rnd(), rnd(), alpha])
                }
                ParamKind::Point { min: Some(a), max: Some(b) } => json!([a[0] + (b[0] - a[0]) * rnd(), a[1] + (b[1] - a[1]) * rnd()]),
                _ => continue,
            };
            values.insert(p.name.clone(), v);
        }
        self.set_all(id, values);
    }
}

/// How old an answer about a file may be.
const LOOK: std::time::Duration = std::time::Duration::from_millis(500);

/// What was found in the file system, by key, looked at again after LOOK (the page asks many times a second).
struct Cached<T>(Mutex<HashMap<String, (std::time::Instant, T)>>);

impl<T> Default for Cached<T> {
    fn default() -> Self {
        Cached(Default::default())
    }
}

impl<T: Clone> Cached<T> {
    fn get(&self, key: &str, look: impl FnOnce() -> T) -> T {
        if let Some((_, v)) = self.0.lock().get(key).filter(|(t, _)| t.elapsed() < LOOK) {
            return v.clone();
        }
        // (not under the lock: a slow disk holds up this caller only)
        let v = look();
        self.0.lock().insert(key.to_string(), (std::time::Instant::now(), v.clone()));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::show::tests::show_in_memory;
    use super::super::sources::Ask;
    use laterna_core::show_config::Group;

    /// Controls of an ISF patch: a value set reaches a running copy and a new one, is saved; presets, reset,
    /// randomize within the ranges.
    #[test]
    fn controls_values_presets() {
        let _gl = laterna_base_gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("cn-params-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("sh/glow")).unwrap();
        std::fs::write(root.join("sh/glow/glow.fs"), r#"/*{"ISFVSN": "2", "INPUTS": [
            {"NAME": "level", "TYPE": "float", "DEFAULT": 0.0, "MIN": 0.0, "MAX": 1.0},
            {"NAME": "tint", "TYPE": "color", "DEFAULT": [0, 0, 1, 0.5]},
            {"NAME": "on", "TYPE": "bool", "DEFAULT": true}]}*/
void main() { gl_FragColor = vec4(level, tint.b, 0.0, 1.0); }"#).unwrap();
        let groups = vec![Group { name: "sh".into(), folder: root.join("sh"), restart: None }];
        let (show, store) = show_in_memory(&root, groups);
        let controls = &show.controls;
        let e = show.catalog.scenes()[0].clone();
        assert_eq!(controls.param_defs("sh/glow").iter().map(|p| p.name.as_str()).collect::<Vec<_>>()[..1], [AUDIO], "first, for every patch");
        assert_eq!(controls.own_params("sh/glow").len(), 3, "read from the file before it runs");

        let gl = laterna_base_gl::OffscreenGlContext::new(8, 8).unwrap();
        let red = |s: &SourceThread| {
            let t = std::time::Instant::now();
            loop {
                std::thread::sleep(std::time::Duration::from_millis(30));
                if let Some(tex) = s.acquire(&gl.gl, 0) {
                    let g = &gl.gl;
                    let mut px = [0u8; 4];
                    unsafe {
                        let mut fbo = 0;
                        (g.GenFramebuffers)(1, &mut fbo);
                        (g.BindFramebuffer)(laterna_base_gl::FRAMEBUFFER, fbo);
                        (g.FramebufferTexture2D)(laterna_base_gl::FRAMEBUFFER, laterna_base_gl::COLOR_ATTACHMENT0, laterna_base_gl::TEXTURE_2D, tex, 0);
                        (g.ReadPixels)(4, 4, 1, 1, laterna_base_gl::RGBA, laterna_base_gl::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
                        (g.BindFramebuffer)(laterna_base_gl::FRAMEBUFFER, 0);
                        (g.DeleteFramebuffers)(1, &fbo);
                    }
                    s.release(&gl.gl, 0);
                    if px[0] > 0 || t.elapsed().as_secs() > 5 {
                        return px[0];
                    }
                } else if t.elapsed().as_secs() > 5 {
                    return 0;
                }
            }
        };
        let a = show.sources.source(Ask { scene: &e, size: (8, 8), scale: Default::default(), fresh: false, held: false }, gl.share_group(), Default::default(), String::new()).unwrap();
        controls.set_param("sh/glow", "level", json!(1.0));
        assert_eq!(red(&a), 255, "live on the running copy");
        let b = show.sources.source(Ask { scene: &e, size: (8, 8), scale: Default::default(), fresh: true, held: false }, gl.share_group(), Default::default(), String::new()).unwrap();
        assert_eq!(red(&b), 255, "a new copy starts with it");
        drop((a, b));

        controls.store_preset("sh/glow", 3);
        assert_eq!(show.state.presets("sh/glow"), std::array::from_fn(|k| k == 2));
        controls.reset("sh/glow");
        assert!(show.state.values("sh/glow").is_empty());
        controls.recall_preset("sh/glow", 3);
        assert_eq!(show.state.values("sh/glow")["level"], json!(1.0));
        assert_eq!(show.state.values("sh/glow")["on"], json!(true), "a preset holds every value");

        // a value that follows the beat: on a running copy and a new one, kept by presets, fixed again with null
        let up = json!({"mode": "audio", "band": "all", "from": 0.5, "to": 1.0});
        controls.set_follow("sh/glow", "level", &up).unwrap();
        assert!(controls.set_follow("sh/glow", "level", &json!({"mode": "nope"})).is_err());
        let c = show.sources.source(Ask { scene: &e, size: (8, 8), scale: Default::default(), fresh: true, held: false }, gl.share_group(), Default::default(), String::new()).unwrap();
        assert!((127..=128).contains(&red(&c)), "silence: where it starts");
        assert_eq!(controls.follow_values("sh/glow")["level"], json!(0.5));
        drop(c);
        controls.store_preset("sh/glow", 4);
        controls.recall_preset("sh/glow", 3);
        assert!(show.state.follows("sh/glow").is_empty(), "stored before it was animated");
        controls.recall_preset("sh/glow", 4);
        assert_eq!(show.state.follows("sh/glow")["level"], up);
        controls.beat(BeatCommand::Settings(json!({"attack": 0.5})));
        show.state.set_layout(laterna_core::show_state::Layout::parse(&json!({"order": [], "restart": {}, "cap": {}, "vis": {}})).unwrap());
        assert_eq!(show.state.to_json()["beat"]["attack"], json!(0.5));
        assert_eq!(show.state.follows("sh/glow")["level"], up, "a layout from the page keeps it");
        controls.set_follow("sh/glow", "level", &Value::Null).unwrap();
        assert!(show.state.follows("sh/glow").is_empty());
        // the button over the fader: fixed, beat, sound, fixed; each as it was last
        let next = |n: &str| {
            controls.next_anim("sh/glow", n);
            show.state.follows("sh/glow").get(n).cloned().unwrap_or(Value::Null)
        };
        assert_eq!(next("level")["curve"], "sine", "never followed the beat: a first choice");
        let beat = json!({"mode": "beat", "curve": "up", "beats": 2, "from": 0.2, "to": 0.4});
        controls.set_follow("sh/glow", "level", &beat).unwrap();
        assert_eq!(next("level"), up, "the sound as it was set");
        assert_eq!(next("level"), Value::Null);
        assert_eq!(next("level"), beat);
        next("level");
        next("level");
        assert_eq!(next("tint")["curve"], "randomColor");
        let a = next("tint");
        assert_eq!((&a["mode"], &a["band"], &a["each"]), (&json!("audio"), &json!("bass"), &json!("randomColor")));
        assert_eq!(next("tint"), Value::Null);
        show.state.change(|s| s.follows_off = std::collections::BTreeMap::from([("sh/glow".to_string(), std::collections::BTreeMap::from([("level".to_string(), up.clone())]))]));
        assert_eq!(next("level")["mode"], "beat");
        assert_eq!(next("level"), up, "kept by an earlier version");
        next("level");
        // a colour's fader: blue is two thirds around, the top is white, the bottom black
        assert!((controls.hues("sh/glow")["tint"].as_f64().unwrap() - (0.1 + 0.8 * 2.0 / 3.0)).abs() < 1e-9);
        controls.set_hue("sh/glow", "tint", 1.0);
        assert_eq!(show.state.values("sh/glow")["tint"], json!([1.0, 1.0, 1.0, 0.5]));
        controls.set_hue("sh/glow", "tint", 0.0);
        assert_eq!(show.state.values("sh/glow")["tint"], json!([0.0, 0.0, 0.0, 0.5]));
        controls.set_hue("sh/glow", "tint", 0.97);
        assert_eq!(controls.hues("sh/glow")["tint"], json!(0.97), "where it was put");

        controls.randomize("sh/glow");
        let v = show.state.values("sh/glow");
        let level = v["level"].as_f64().unwrap();
        assert!((0.0..=1.0).contains(&level));
        assert_eq!(v["tint"][3], json!(0.5), "alpha kept");
        assert_eq!(v["on"], json!(true), "bools stay");

        // kept in the state (the store writes it); a layout from the page keeps them
        show.state.set_layout(laterna_core::show_state::Layout::parse(&json!({"order": [], "restart": {}, "cap": {}, "vis": {}})).unwrap());
        controls.set_param("sh/glow", "level", json!(0.25));
        assert_eq!(store.saved().params["sh/glow"]["level"], json!(0.25));
        assert!(store.saved().presets["sh/glow"].contains_key("3"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
