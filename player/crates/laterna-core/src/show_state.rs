//! What a show keeps between two runs: the operator page's arrangement of the scenes (order, visible buttons,
//! layers, names, roles, restart on take, frame rate caps, render scales), the scenes' control values, presets and
//! what the values follow (the beat, the sound), the beat's input, the MEs' brightness, what was on program and
//! preview, and the SEL scene. One `ShowState` for the show; a `Store` (store.rs) keeps it.
//!
//! The JSON (`<show>/state.json`; the page reads it as "layout" and sends the arrangement, `Layout`), field by field:
//! `{"version": 3, "order": [ids], "roles": {id: "key"}, "restart": {id: bool}, "cap": {id: {"fps", "blend"}},
//! "scale": {id: {"div", "dither"}}, "vis": {ME | "*": {"pvw" | "pgm" | "keyN": {id: bool}}}, "layers": {ME: …},
//! "names": {id: name}, "params": {id: {name: value}}, "presets": {id: {"1".."14": {name: value}}}, "anims": {id:
//! {name: follow}}, "animsOff": {id: {name: {mode: follow}}}, "presetAnims": {id: {"1".."14": {name: follow} |
//! null}}, "brightness": {ME: 0..1}, "on": {ME: {"pgm", "pvw"}}, "beat": {…} | null, "sel": id | null}`. A scene not
//! in "roles" is a background. A field this version does not know is kept as it is (`other`), so a newer version's
//! data survives a run of an older one.
//!
//! Control values and what they follow stay JSON: a value's type is its control's (`laterna_source::Param`), and a
//! follow is checked where it is used (`beat::Follow`).

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::catalog::Scene;
use crate::show_config::{Group, MAX_KEYS};

/// Control values by name.
pub type Values = Map<String, Value>;

/// Preset slots per scene.
pub const PRESETS: usize = 14;

/// The format's version, written into every file.
pub const VERSION: u32 = 3;

/// A value naming a file in the show's folder starts with this: "show:images/x.png" (an image the page uploaded).
pub const SHOW_FILE: &str = "show:";

/// A value as the source takes it: a file of the show's folder ("show:images/x.png") as its full path.
pub fn for_source(root: &std::path::Path, v: Value) -> Value {
    match v.as_str().and_then(|s| s.strip_prefix(SHOW_FILE)) {
        Some(rest) => Value::String(root.join(rest).to_string_lossy().into_owned()),
        None => v,
    }
}

/// What a scene is for: a background (PVW / PGM rows) or a key (the key rows, restarting on take). Stored per scene
/// in `ShowState::roles`; a scene not named there is a background.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    #[default]
    Background,
    Key,
}

impl Role {
    pub fn parse(s: &str) -> Result<Role, String> {
        match s {
            "background" => Ok(Role::Background),
            "key" => Ok(Role::Key),
            _ => Err(format!("role {}: background or key", s)),
        }
    }
}

/// What an ME has on program and preview (scene ids; None: black).
pub type LastOn = (Option<String>, Option<String>);

/// How often a scene renders.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct FrameRateCap {
    /// at most this many frames a second (0: every tick)
    #[serde(default)]
    pub fps: f32,
    /// crossfade between renders (else hold the last one)
    #[serde(default = "yes")]
    pub blend: bool,
}

fn yes() -> bool {
    true
}

/// At what size a scene renders: the ME's size divided by `div` (1, 2, 4), scaled up again, with a fine noise against
/// banding (`dither`) or plain bilinear.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct RenderScale {
    pub div: u8,
    pub dither: bool,
}

impl Default for RenderScale {
    fn default() -> RenderScale {
        RenderScale { div: 1, dither: false }
    }
}

impl RenderScale {
    /// The render size for an output of `w` x `h`.
    pub fn of(self, w: i32, h: i32) -> (i32, i32) {
        let d = self.div.max(1) as i32;
        ((w / d).max(1), (h / d).max(1))
    }
}

/// The beat's input and its smoothing, chosen on the page.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BeatSettings {
    /// a device's name ("": none)
    pub input: String,
    /// "1", "1,2", "3-4" ("": all)
    pub channels: String,
    /// seconds
    pub attack: f64,
    pub release: f64,
}

impl Default for BeatSettings {
    fn default() -> BeatSettings {
        BeatSettings { input: String::new(), channels: String::new(), attack: 0.01, release: 0.25 }
    }
}

impl BeatSettings {
    /// `self` with what `v` says (a message from the page; what does not fit is left as it is).
    pub fn with(&self, v: &Value) -> BeatSettings {
        let text = |k: &str, old: &str| v[k].as_str().unwrap_or(old).to_string();
        let secs = |k: &str, old: f64| v[k].as_f64().filter(|s| s.is_finite()).map_or(old, |s| s.clamp(0.001, 5.0));
        let channels = Some(text("channels", &self.channels)).filter(|c| c.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '-')).unwrap_or_default();
        BeatSettings { input: text("input", &self.input), channels, attack: secs("attack", self.attack), release: secs("release", self.release) }
    }
}

/// What was on an ME's program and preview.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct OnAir {
    #[serde(default)]
    pub pgm: Option<String>,
    #[serde(default)]
    pub pvw: Option<String>,
}

/// An ME's layers (layers.rs): columns per layer, the scenes in them (None: one after the other), their names.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct MeLayers {
    #[serde(default = "first_cols")]
    pub cols: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots: Option<Vec<Vec<Option<String>>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub names: Option<Vec<Value>>,
}

fn first_cols() -> u64 {
    *crate::layers::COLS.start()
}

/// The part the page edits as a whole (setup, ⚙, layers): what it sends as `{"layout": …}`. "order" is required.
#[derive(Clone, Default, PartialEq, Debug, Deserialize)]
pub struct Layout {
    pub order: Vec<String>,
    #[serde(default)]
    pub restart: BTreeMap<String, bool>,
    #[serde(default)]
    pub cap: BTreeMap<String, FrameRateCap>,
    #[serde(default)]
    pub scale: BTreeMap<String, RenderScale>,
    #[serde(default)]
    pub vis: BTreeMap<String, BTreeMap<String, BTreeMap<String, bool>>>,
    #[serde(default)]
    pub layers: BTreeMap<String, MeLayers>,
    #[serde(default)]
    pub names: BTreeMap<String, Value>,
}

impl Layout {
    /// The page's JSON; an error names what is wrong.
    pub fn parse(v: &Value) -> Result<Layout, String> {
        Layout::deserialize(v).map_err(|e| format!("layout {{order, restart, cap, vis}} needed: {}", e))
    }
}

/// See the module's comment.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ShowState {
    version: u32,
    /// the columns' order, by id (the scenes not named follow as the catalog lists them)
    order: Vec<String>,
    /// background or key, by id (a scene not named: a background)
    roles: BTreeMap<String, Role>,
    /// restart on take, by id (else the group's, else by role)
    restart: BTreeMap<String, bool>,
    cap: BTreeMap<String, FrameRateCap>,
    scale: BTreeMap<String, RenderScale>,
    /// visible buttons: ME or "*", row ("pvw", "pgm", "key1".."key8"), id
    vis: BTreeMap<String, BTreeMap<String, BTreeMap<String, bool>>>,
    layers: BTreeMap<String, MeLayers>,
    /// what the page calls a scene instead of its folder's name, by id (strings)
    names: BTreeMap<String, Value>,
    /// control values set, by id
    params: BTreeMap<String, Values>,
    /// by id, by slot "1".."14": every control value
    presets: BTreeMap<String, BTreeMap<String, Values>>,
    /// what values follow, by id: {name: follow}
    #[serde(rename = "anims")]
    follows: BTreeMap<String, Values>,
    /// what a value followed last, by id and name: {mode: follow}
    #[serde(rename = "animsOff")]
    follows_off: BTreeMap<String, BTreeMap<String, Value>>,
    /// what the values followed when a preset was stored, by id and slot
    #[serde(rename = "presetAnims")]
    preset_follows: BTreeMap<String, BTreeMap<String, Option<Values>>>,
    /// per ME, 0..1
    brightness: BTreeMap<String, f64>,
    /// per ME: what was on program and preview
    on: BTreeMap<String, OnAir>,
    beat: Option<BeatSettings>,
    /// the SEL scene
    sel: Option<String>,
    /// fields this version does not know: kept as they are
    #[serde(flatten)]
    other: BTreeMap<String, Value>,
}

impl Default for ShowState {
    fn default() -> ShowState {
        ShowState {
            version: VERSION,
            order: vec![],
            roles: Default::default(),
            restart: Default::default(),
            cap: Default::default(),
            scale: Default::default(),
            vis: Default::default(),
            layers: Default::default(),
            names: Default::default(),
            params: Default::default(),
            presets: Default::default(),
            follows: Default::default(),
            follows_off: Default::default(),
            preset_follows: Default::default(),
            brightness: Default::default(),
            on: Default::default(),
            beat: None,
            sel: None,
            other: Default::default(),
        }
    }
}

/// A row name: "pvw", "pgm", "key1".."key8".
pub fn row_name(k: &str) -> bool {
    k == "pvw" || k == "pgm" || k.strip_prefix("key").and_then(|n| n.parse::<usize>().ok()).is_some_and(|n| (1..=MAX_KEYS).contains(&n))
}

impl ShowState {
    /// From JSON (a file, a test); what is not understood is left out (`cleaned`).
    pub fn from_json(v: &Value) -> Result<ShowState, String> {
        Ok(ShowState::deserialize(v).map_err(|e| e.to_string())?.cleaned())
    }

    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }

    /// Only what makes sense: caps above 0 fps (at most 240), scales of a half or a quarter, row names in "vis",
    /// brightness 0..1, layers and names as the page can show them.
    fn cleaned(mut self) -> ShowState {
        self.version = VERSION;
        self.cap.retain(|_, c| c.fps > 0.0);
        for c in self.cap.values_mut() {
            c.fps = c.fps.min(240.0);
        }
        self.scale.retain(|_, s| s.div == 2 || s.div == 4);
        for rows in self.vis.values_mut() {
            rows.retain(|row, _| row_name(row));
        }
        for b in self.brightness.values_mut() {
            *b = if b.is_finite() { b.clamp(0.0, 1.0) } else { 1.0 };
        }
        self.layers = self.layers.into_iter().map(|(me, l)| (me, crate::layers::cleaned(l))).collect();
        self.names = self.names.into_iter().filter_map(|(id, n)| Some((id, Value::String(crate::layers::clean_name(&n)?)))).collect();
        self.beat = self.beat.map(|b| BeatSettings::default().with(&serde_json::to_value(b).unwrap_or_default()));
        self
    }

    /// With the page's layout; the rest (values, presets, brightness, …) stays.
    pub fn with_layout(self, l: Layout) -> ShowState {
        ShowState { order: l.order, restart: l.restart, cap: l.cap, scale: l.scale, vis: l.vis, layers: l.layers, names: l.names, ..self }.cleaned()
    }

    /// The columns' order, by id (the scenes not named follow as the catalog lists them).
    pub fn order(&self) -> &[String] {
        &self.order
    }

    /// An ME's own layers (None: its scenes one after the other).
    pub fn layers(&self, me: &str) -> Option<&MeLayers> {
        self.layers.get(me)
    }

    /// What the page calls a scene instead of its folder's name.
    pub fn name(&self, id: &str) -> Option<&str> {
        self.names.get(id).and_then(|n| n.as_str())
    }

    /// The beat's input and smoothing, as last chosen (None: never).
    pub fn beat(&self) -> Option<&BeatSettings> {
        self.beat.as_ref()
    }

    pub fn with_beat(self, beat: BeatSettings) -> ShowState {
        ShowState { beat: Some(beat), ..self }
    }

    /// The SEL scene.
    pub fn sel(&self) -> Option<&str> {
        self.sel.as_deref()
    }

    pub fn with_sel(self, sel: Option<String>) -> ShowState {
        ShowState { sel, ..self }
    }

    /// With nothing known on the MEs' programs and previews.
    pub fn without_on_air(self) -> ShowState {
        ShowState { on: BTreeMap::new(), ..self }
    }

    /// What an ME's frame loop reads from the state (`PerFrame`).
    pub fn per_frame(&self, restart_backgrounds: bool) -> PerFrame {
        PerFrame {
            caps: self.cap.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            scales: self.scale.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            restart: self.restart.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            brightness: self.brightness.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            keys: self.roles.iter().filter(|(_, r)| **r == Role::Key).map(|(k, _)| k.clone()).collect(),
            restart_backgrounds,
        }
    }

    /// The scene's role (not set: a background).
    pub fn role(&self, id: &str) -> Role {
        self.roles.get(id).copied().unwrap_or_default()
    }

    pub fn with_role(mut self, id: &str, role: Role) -> ShowState {
        match role {
            Role::Background => drop(self.roles.remove(id)),
            Role::Key => drop(self.roles.insert(id.to_string(), role)),
        }
        self
    }

    /// An ME's brightness 0..1 as last set (1 if never).
    pub fn brightness(&self, me: &str) -> f64 {
        self.brightness.get(me).copied().unwrap_or(1.0)
    }

    pub fn with_brightness(mut self, me: &str, v: f64) -> ShowState {
        self.brightness.insert(me.to_string(), (v.clamp(0.0, 1.0) * 1000.0).round() / 1000.0);
        self
    }

    /// What an ME had on program and preview (None: nothing known).
    pub fn last_on(&self, me: &str) -> Option<LastOn> {
        self.on.get(me).map(|o| (o.pgm.clone(), o.pvw.clone()))
    }

    /// With what an ME has on program and preview.
    pub fn with_last_on(mut self, me: &str, (pgm, pvw): LastOn) -> ShowState {
        self.on.insert(me.to_string(), OnAir { pgm, pvw });
        self
    }

    /// These MEs (old name, new name) keep their layers, buttons, brightness and what was on them.
    pub fn with_mes_renamed(mut self, renamed: &[(String, String)]) -> ShowState {
        fn moved<T>(m: &mut BTreeMap<String, T>, renamed: &[(String, String)]) {
            let out: Vec<(String, T)> = renamed.iter().filter_map(|(old, new)| Some((new.clone(), m.remove(old)?))).collect();
            m.extend(out);
        }
        moved(&mut self.layers, renamed);
        moved(&mut self.vis, renamed);
        moved(&mut self.brightness, renamed);
        moved(&mut self.on, renamed);
        self
    }

    /// The values set for the scene `id` (the rest are at their defaults).
    pub fn values(&self, id: &str) -> Values {
        self.params.get(id).cloned().unwrap_or_default()
    }

    pub fn with_value(mut self, id: &str, name: &str, v: Value) -> ShowState {
        self.params.entry(id.to_string()).or_default().insert(name.to_string(), v);
        self
    }

    /// With all values of `id` (none: all at their defaults).
    pub fn with_values(mut self, id: &str, values: Values) -> ShowState {
        if values.is_empty() {
            self.params.remove(id);
        } else {
            self.params.insert(id.to_string(), values);
        }
        self
    }

    /// Which preset slots of `id` hold something.
    pub fn presets(&self, id: &str) -> [bool; PRESETS] {
        let p = self.presets.get(id);
        std::array::from_fn(|k| p.is_some_and(|p| p.contains_key(&(k + 1).to_string())))
    }

    /// With `values`, and what the values of `id` follow now, in slot `k` (1..=14; another slot: unchanged).
    pub fn with_preset(mut self, id: &str, k: usize, values: Values) -> ShowState {
        if !(1..=PRESETS).contains(&k) {
            return self;
        }
        self.presets.entry(id.to_string()).or_default().insert(k.to_string(), values);
        let follows = self.follows.get(id).cloned();
        self.preset_follows.entry(id.to_string()).or_default().insert(k.to_string(), follows);
        self
    }

    /// Slot `k` of `id`: the values and what they followed (None: empty).
    pub fn preset(&self, id: &str, k: usize) -> Option<(Values, Values)> {
        let values = self.presets.get(id)?.get(&k.to_string())?.clone();
        let follows = self.preset_follows.get(id).and_then(|p| p.get(&k.to_string())).cloned().flatten().unwrap_or_default();
        Some((values, follows))
    }

    /// What the values of `id` follow: {name: follow} (the others are fixed).
    pub fn follows(&self, id: &str) -> Values {
        self.follows.get(id).cloned().unwrap_or_default()
    }

    pub fn with_follows(mut self, id: &str, follows: Values) -> ShowState {
        if follows.is_empty() {
            self.follows.remove(id);
        } else {
            self.follows.insert(id.to_string(), follows);
        }
        self
    }

    /// What `name` of `id` followed last, per mode ({"beat": …, "audio": …}).
    pub fn kept_follows(&self, id: &str, name: &str) -> Values {
        self.follows_off.get(id).and_then(|m| m.get(name)).and_then(|kept| kept.as_object()).cloned().unwrap_or_default()
    }

    /// With `old` (a follow) kept as what `name` of `id` followed last in its mode.
    pub fn with_kept_follow(mut self, id: &str, name: &str, old: Value) -> ShowState {
        let mut kept = self.kept_follows(id, name);
        kept.insert(old["mode"].as_str().unwrap_or_default().to_string(), old);
        self.follows_off.entry(id.to_string()).or_default().insert(name.to_string(), Value::Object(kept));
        self
    }

    /// The button rule (the page's `visible`): the ME's setting, else "*", else by role (keys on the key rows,
    /// backgrounds on PVW / PGM); PGM follows PVW.
    pub fn visible(&self, me: &str, row: &str, e: &Scene) -> bool {
        let row = if row == "pgm" { "pvw" } else { row };
        let get = |m: &str| self.vis.get(m).and_then(|r| r.get(row)).and_then(|ids| ids.get(&e.id)).copied();
        get(me).or(get("*")).unwrap_or(row.starts_with("key") == (self.role(&e.id) == Role::Key))
    }
}

/// What an ME needs from the state in every frame, published as a new `Arc` when it changes (no lock in the frame
/// loop).
#[derive(Clone, Default, PartialEq, Debug)]
pub struct PerFrame {
    caps: HashMap<String, FrameRateCap>,
    scales: HashMap<String, RenderScale>,
    restart: HashMap<String, bool>,
    brightness: HashMap<String, f64>,
    /// the scenes whose role is key
    keys: HashSet<String>,
    /// backgrounds restart on take too (keys do by default)
    restart_backgrounds: bool,
}

impl PerFrame {
    pub fn cap(&self, id: &str) -> FrameRateCap {
        self.caps.get(id).copied().unwrap_or_default()
    }

    pub fn scale(&self, id: &str) -> RenderScale {
        self.scales.get(id).copied().unwrap_or_default()
    }

    pub fn brightness(&self, me: &str) -> f64 {
        self.brightness.get(me).copied().unwrap_or(1.0)
    }

    /// The scene's role is key.
    pub fn is_key(&self, id: &str) -> bool {
        self.keys.contains(id)
    }

    /// The scene waits at its first frame until it goes on air: set per scene, else its group's, else for keys
    /// (and for backgrounds with `restart_backgrounds`).
    pub fn restart(&self, e: &Scene, groups: &[Group]) -> bool {
        if let Some(b) = self.restart.get(&e.id) {
            return *b;
        }
        if let Some(b) = groups.get(e.group).and_then(|g| g.restart) {
            return b;
        }
        self.is_key(&e.id) || self.restart_backgrounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn round_trip_keeps_everything() {
        let v = json!({"version": 3, "order": ["g/a"], "roles": {"g/a": "key"}, "restart": {"g/a": true}, "cap": {"g/a": {"fps": 2.0, "blend": false}},
            "scale": {"g/a": {"div": 2, "dither": true}}, "vis": {"*": {"pvw": {"g/a": false}}}, "layers": {"LED": {"cols": 8, "slots": [["g/a", null]]}},
            "names": {"g/a": "Opener"}, "params": {"g/a": {"level": 0.5}}, "presets": {"g/a": {"3": {"level": 1.0}}},
            "anims": {"g/a": {"level": {"mode": "beat"}}}, "animsOff": {"g/a": {"level": {"audio": {"mode": "audio"}}}},
            "presetAnims": {"g/a": {"3": null}}, "brightness": {"LED": 0.5}, "on": {"LED": {"pgm": "g/a", "pvw": null}},
            "beat": {"input": "x", "channels": "1,2", "attack": 0.5, "release": 0.25}, "sel": "g/a", "future": {"keep": [1, 2]}});
        let s = ShowState::from_json(&v).unwrap();
        assert_eq!(s.other["future"], json!({"keep": [1, 2]}), "an unknown field is kept");
        assert_eq!(s.to_json(), v, "written as read");
        assert_eq!(ShowState::from_json(&s.to_json()).unwrap(), s);
        assert_eq!(s.last_on("LED"), Some((Some("g/a".into()), None)));
        assert_eq!(s.preset("g/a", 3), Some((Values::from_iter([("level".to_string(), json!(1.0))]), Values::new())));
    }

    #[test]
    fn what_makes_no_sense_is_left_out() {
        let s = ShowState::from_json(&json!({"cap": {"x": {"fps": 2}, "y": {"fps": 0}, "z": {"fps": 1000}}, "scale": {"x": {"div": 4, "dither": true}, "y": {"div": 3}},
            "vis": {"A": {"pvw": {"x": true}, "evil": {"y": true}}}, "brightness": {"A": 3.0}, "names": {"x": " Opener ", "y": ""}, "beat": {"attack": 99}})).unwrap();
        assert_eq!(s.cap.keys().collect::<Vec<_>>(), ["x", "z"]);
        assert_eq!(s.cap["x"], FrameRateCap { fps: 2.0, blend: true }, "crossfade by default");
        assert_eq!(s.cap["z"].fps, 240.0);
        assert_eq!(s.scale.keys().collect::<Vec<_>>(), ["x"], "half or quarter only");
        assert_eq!(s.vis["A"].keys().collect::<Vec<_>>(), ["pvw"]);
        assert_eq!((s.brightness("A"), s.brightness("B")), (1.0, 1.0));
        assert_eq!(s.names, BTreeMap::from([("x".to_string(), json!("Opener"))]));
        assert_eq!(s.beat.as_ref().unwrap().attack, 5.0);
        assert!(ShowState::from_json(&json!({"restart": {"x": 1}})).is_err(), "a wrong type is an error");
    }

    #[test]
    fn the_pages_layout() {
        let s = ShowState::default().with_value("x", "level", json!(1)).with_brightness("LED", 0.4217);
        assert!(Layout::parse(&json!({"order": [1]})).is_err());
        assert!(Layout::parse(&json!({"restart": {}})).is_err(), "order is needed");
        let s = s.with_layout(Layout::parse(&json!({"order": ["x"], "cap": {"x": {"fps": 0}}, "restart": {"x": true}})).unwrap());
        assert_eq!((s.order.clone(), s.cap.len(), s.restart["x"]), (vec!["x".to_string()], 0, true));
        assert_eq!((s.values("x")["level"].clone(), s.brightness("LED")), (json!(1), 0.422), "the rest stays");
    }

    #[test]
    fn mes_renamed_crosswise() {
        let s = ShowState::default().with_last_on("A", (Some("x".into()), None)).with_brightness("B", 0.5);
        let s = s.with_mes_renamed(&[("A".into(), "B".into()), ("B".into(), "A".into())]);
        assert_eq!((s.last_on("A"), s.last_on("B")), (None, Some((Some("x".into()), None))));
        assert_eq!(s.brightness("A"), 0.5);
    }

    #[test]
    fn presets_and_follows() {
        let up = json!({"mode": "audio", "band": "all"});
        let s = ShowState::default().with_follows("x", Values::from_iter([("level".to_string(), up.clone())]));
        let s = s.with_preset("x", 4, Values::from_iter([("level".to_string(), json!(0.5))])).with_preset("x", 15, Values::new());
        assert_eq!(s.presets("x"), std::array::from_fn(|k| k == 3));
        assert_eq!(s.preset("x", 4).unwrap().1["level"], up);
        let s = s.with_kept_follow("x", "level", up.clone()).with_kept_follow("x", "level", json!({"mode": "beat", "curve": "sine"}));
        assert_eq!(s.kept_follows("x", "level").keys().collect::<Vec<_>>(), ["audio", "beat"]);
    }

    #[test]
    fn restart_and_visibility() {
        let scene = |id: &str, group| Scene { id: id.into(), name: id.rsplit('/').next().unwrap().into(), group, file: Default::default() };
        let groups = [Group { name: "bg".into(), folder: "bg".into(), restart: None }, Group { name: "lt".into(), folder: "lt".into(), restart: Some(true) }];
        let s = ShowState::from_json(&json!({"restart": {"bg/a": true}})).unwrap();
        let f = s.per_frame(false);
        assert!(f.restart(&scene("bg/a", 0), &groups), "set for it");
        assert!(!f.restart(&scene("bg/b", 0), &groups));
        assert!(!f.restart(&scene("bg/lt-x", 0), &groups), "no name rule: a background");
        let s = s.with_role("bg/k", Role::Key);
        let f = s.per_frame(false);
        assert!(f.restart(&scene("bg/k", 0), &groups), "a key");
        assert!(f.restart(&scene("lt/y", 1), &groups), "its group restarts");
        assert!(s.per_frame(true).restart(&scene("bg/b", 0), &groups), "--restart-at-take");
        let s = s.with_layout(Layout::parse(&json!({"order": [], "restart": {"bg/a": true}, "vis": {"*": {"pvw": {"bg/a": false}}}})).unwrap());
        assert!(!s.visible("LED", "pgm", &scene("bg/a", 0)), "PGM follows PVW, \"*\" for all");
        assert!(s.visible("LED", "pvw", &scene("bg/b", 0)) && !s.visible("LED", "key1", &scene("bg/b", 0)), "a background");
        assert!(!s.visible("LED", "pvw", &scene("bg/k", 0)) && s.visible("LED", "key8", &scene("bg/k", 0)), "a key");
        assert!(!s.visible("LED", "key1", &scene("bg/lt-x", 0)), "never by name");
        assert!(s.with_role("bg/k", Role::Background).roles.is_empty(), "a background is not stored");
    }

    #[test]
    fn a_change_is_a_new_value() {
        let before = ShowState::default().with_value("x", "level", json!(1)).with_sel(Some("x".into()));
        let after = before.clone().with_value("x", "level", json!(2)).with_sel(None).with_brightness("LED", 7.0);
        assert_eq!((before.values("x")["level"].clone(), before.sel(), before.brightness("LED")), (json!(1), Some("x"), 1.0), "the old one is as it was");
        assert_eq!((after.values("x")["level"].clone(), after.sel(), after.brightness("LED")), (json!(2), None, 1.0));
        assert_eq!(after.clone().with_values("x", Values::new()).values("x"), Values::new(), "no values: the defaults");
        assert_eq!(after.with_last_on("A", (None, Some("x".into()))).without_on_air().last_on("A"), None);
    }
}
