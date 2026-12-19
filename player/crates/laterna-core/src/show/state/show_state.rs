//! `ShowState`: what a show keeps between two runs, as one value, and its JSON (`<show>/state.json`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::show::banks;
use crate::show::catalog::Scene;
use crate::show::settings::AutoRestart;
use super::beat::BeatSettings;
use super::layout::{row_name, Layout, MeBanks};
use super::scene::{FrameRateCap, RenderScale, Role};
use super::lenient;
use super::values::{Follows, Values};

/// The format's version, written into every file.
pub const VERSION: u32 = 3;

/// What an ME has on program and preview (scene ids; None: black).
pub type LastOn = (Option<String>, Option<String>);

/// What was on an ME's program and preview.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct OnAir {
    #[serde(default)]
    pub pgm: Option<String>,
    #[serde(default)]
    pub pvw: Option<String>,
}

/// What a show keeps between two runs. Its JSON, field by field (the page reads it as "layout"):
///
/// ```json
/// {"version": 3, "order": [id], "roles": {id: "key"}, "autoRestart": {id: bool}, "cap": {id: {"fps", "blend"}},
///  "scale": {id: {"div", "dither"}}, "vis": {ME | "*": {"pvw" | "pgm" | "keyN": {id: bool}}}, "banks": {ME: …},
///  "names": {id: name}, "params": {id: {name: value}}, "presets": {id: {"1".."14": {name: value}}},
///  "anims": {id: {name: follow}}, "animsOff": {id: {name: {mode: follow}}},
///  "presetAnims": {id: {"1".."14": {name: follow} | null}}, "brightness": {ME: 0..1}, "on": {ME: {"pgm", "pvw"}},
///  "beat": {…} | null, "sel": id | null}
/// ```
/// A scene not in "roles" is a background. A value or follow that does not parse is left out with a warning
/// (`lenient`). A field this version does not know is kept as it is (`other`), so a newer version's data survives a
/// run of an older one.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ShowState {
    pub(super) version: u32,
    /// the columns' order, by id (the scenes not named follow as the catalog lists them)
    pub(super) order: Vec<String>,
    /// background or key, by id (a scene not named: a background)
    pub(super) roles: BTreeMap<String, Role>,
    /// restart on take, by id (else the group's, else by role)
    #[serde(rename = "autoRestart")]
    pub(super) auto_restart: BTreeMap<String, AutoRestart>,
    pub(super) cap: BTreeMap<String, FrameRateCap>,
    pub(super) scale: BTreeMap<String, RenderScale>,
    /// visible buttons: ME or "*", row ("pvw", "pgm", "key1".."key8"), id
    pub(super) vis: BTreeMap<String, BTreeMap<String, BTreeMap<String, bool>>>,
    pub(super) banks: BTreeMap<String, MeBanks>,
    /// what the page calls a scene instead of its folder's name, by id (strings)
    pub(super) names: BTreeMap<String, String>,
    /// control values set, by id
    pub(super) params: BTreeMap<String, Values>,
    /// by id, by slot "1".."14": every control value
    pub(super) presets: BTreeMap<String, BTreeMap<String, Values>>,
    /// what values follow, by id: {name: follow}
    #[serde(rename = "anims")]
    pub(super) follows: BTreeMap<String, Follows>,
    /// what a value followed last, by id and name: {mode: follow}
    #[serde(rename = "animsOff")]
    pub(super) follows_off: BTreeMap<String, BTreeMap<String, Follows>>,
    /// what the values followed when a preset was stored, by id and slot
    #[serde(rename = "presetAnims")]
    pub(super) preset_follows: BTreeMap<String, BTreeMap<String, Option<Follows>>>,
    /// per ME, 0..1
    pub(super) brightness: BTreeMap<String, f64>,
    /// per ME: what was on program and preview
    pub(super) on: BTreeMap<String, OnAir>,
    pub(super) beat: Option<BeatSettings>,
    /// the SEL scene
    pub(super) sel: Option<String>,
    /// fields this version does not know: kept as they are
    #[serde(flatten)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub(super) other: BTreeMap<String, Value>,
}

impl Default for ShowState {
    fn default() -> ShowState {
        ShowState {
            version: VERSION,
            order: vec![],
            roles: Default::default(),
            auto_restart: Default::default(),
            cap: Default::default(),
            scale: Default::default(),
            vis: Default::default(),
            banks: Default::default(),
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

impl ShowState {
    /// From JSON (a file, a test); what is not understood is left out (`lenient`, `cleaned`).
    pub fn from_json(json: &Value) -> Result<ShowState, String> {
        let state = ShowState::deserialize(lenient::without_wrong(json.clone())).map_err(|e| e.to_string())?;
        Ok(state.cleaned())
    }

    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }

    /// Only what makes sense: caps above 0 fps (at most 240), scales of a half or a quarter, row names in "vis",
    /// brightness 0..1, banks and names as the page can show them.
    fn cleaned(mut self) -> ShowState {
        self.version = VERSION;
        self.cap.retain(|_, cap| cap.fps > 0.0);
        for cap in self.cap.values_mut() {
            cap.fps = cap.fps.min(240.0);
        }
        self.scale.retain(|_, scale| scale.div == 2 || scale.div == 4);
        for rows in self.vis.values_mut() {
            rows.retain(|row, _| row_name(row));
        }
        for brightness in self.brightness.values_mut() {
            *brightness = if brightness.is_finite() { brightness.clamp(0.0, 1.0) } else { 1.0 };
        }
        self.banks = self.banks.into_iter().map(|(me, me_banks)| (me, banks::cleaned(me_banks))).collect();
        self.names = self.names.into_iter().filter_map(|(id, name)| Some((id, banks::clean_name(&name)?))).collect();
        self.beat = self.beat.map(|beat| BeatSettings::default().with(&serde_json::to_value(beat).unwrap_or_default()));
        self
    }

    /// With the page's layout; the rest (values, presets, brightness, …) stays.
    pub fn with_layout(self, layout: Layout) -> ShowState {
        let names = layout.names.iter().filter_map(|(id, name)| Some((id.clone(), name.as_str().and_then(banks::clean_name)?))).collect();
        let Layout { order, auto_restart, cap, scale, vis, banks, .. } = layout;
        ShowState { order, auto_restart, cap, scale, vis, banks, names, ..self }.cleaned()
    }

    /// The columns' order, by id (the scenes not named follow as the catalog lists them).
    pub fn order(&self) -> &[String] {
        &self.order
    }

    /// An ME's own banks (None: its scenes one after the other).
    pub fn banks(&self, me: &str) -> Option<&MeBanks> {
        self.banks.get(me)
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

    /// With an ME's brightness, rounded to 0.001.
    pub fn with_brightness(mut self, me: &str, brightness: f64) -> ShowState {
        self.brightness.insert(me.to_string(), (brightness.clamp(0.0, 1.0) * 1000.0).round() / 1000.0);
        self
    }

    /// What an ME had on program and preview (None: nothing known).
    pub fn last_on(&self, me: &str) -> Option<LastOn> {
        self.on.get(me).map(|on| (on.pgm.clone(), on.pvw.clone()))
    }

    /// With what an ME has on program and preview.
    pub fn with_last_on(mut self, me: &str, (pgm, pvw): LastOn) -> ShowState {
        self.on.insert(me.to_string(), OnAir { pgm, pvw });
        self
    }

    /// These MEs (old name, new name) keep their banks, buttons, brightness and what was on them.
    pub fn with_mes_renamed(mut self, renamed: &[(String, String)]) -> ShowState {
        fn moved<T>(by_me: &mut BTreeMap<String, T>, renamed: &[(String, String)]) {
            let under_new_names: Vec<(String, T)> = renamed.iter().filter_map(|(old, new)| Some((new.clone(), by_me.remove(old)?))).collect();
            by_me.extend(under_new_names);
        }
        moved(&mut self.banks, renamed);
        moved(&mut self.vis, renamed);
        moved(&mut self.brightness, renamed);
        moved(&mut self.on, renamed);
        self
    }

    /// The button rule (the page's `visible`): the ME's setting, else "*", else by role (keys on the key rows,
    /// backgrounds on PVW / PGM); PGM follows PVW.
    pub fn visible(&self, me: &str, row: &str, scene: &Scene) -> bool {
        let row = if row == "pgm" { "pvw" } else { row };
        let set_for = |me: &str| self.vis.get(me).and_then(|rows| rows.get(row)).and_then(|ids| ids.get(&scene.id)).copied();
        let by_role = row.starts_with("key") == (self.role(&scene.id) == Role::Key);
        set_for(me).or(set_for("*")).unwrap_or(by_role)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::config::Group;
    use laterna_source::ParamValue;
    use serde_json::json;

    #[test]
    fn round_trip_keeps_everything() {
        let beat = json!({"mode": "beat", "curve": "sine", "beats": 4.0, "from": 0.0, "to": 1.0, "soft": false});
        let audio = json!({"mode": "audio", "band": "bass", "each": "level", "from": 1.0, "to": 0.0, "soft": true});
        let v = json!({"version": 3, "order": ["g/a"], "roles": {"g/a": "key"}, "autoRestart": {"g/a": true}, "cap": {"g/a": {"fps": 2.0, "blend": false}},
            "scale": {"g/a": {"div": 2, "dither": true}}, "vis": {"*": {"pvw": {"g/a": false}}}, "banks": {"LED": {"cols": 8, "slots": [["g/a", null]]}},
            "names": {"g/a": "Opener"}, "params": {"g/a": {"level": 0.5, "tint": [1.0, 0.5, 0.0, 1.0]}}, "presets": {"g/a": {"3": {"level": 1.0}}},
            "anims": {"g/a": {"level": beat}}, "animsOff": {"g/a": {"level": {"audio": audio}}},
            "presetAnims": {"g/a": {"3": null}}, "brightness": {"LED": 0.5}, "on": {"LED": {"pgm": "g/a", "pvw": null}},
            "beat": {"input": "x", "channels": "1,2", "attack": 0.5, "release": 0.25}, "sel": "g/a", "future": {"keep": [1, 2]}});
        let s = ShowState::from_json(&v).unwrap();
        assert_eq!(s.other["future"], json!({"keep": [1, 2]}), "an unknown field is kept");
        assert_eq!(s.to_json(), v, "written as read");
        assert_eq!(ShowState::from_json(&s.to_json()).unwrap(), s);
        assert_eq!(s.last_on("LED"), Some((Some("g/a".into()), None)));
        assert_eq!(s.preset("g/a", 3), Some((Values::from([("level".to_string(), ParamValue::Float(1.0))]), Follows::new())));
        assert_eq!(s.values("g/a")["tint"], ParamValue::Color([1.0, 0.5, 0.0, 1.0]));
        assert_eq!(s.follows("g/a")["level"].mode(), "beat");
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
        assert_eq!(s.names, BTreeMap::from([("x".to_string(), "Opener".to_string())]));
        assert_eq!(s.beat.as_ref().unwrap().attack, 5.0);
        assert!(ShowState::from_json(&json!({"autoRestart": {"x": 1}})).is_err(), "a wrong type is an error");
    }

    #[test]
    fn the_pages_layout() {
        let s = ShowState::default().with_value("x", "level", ParamValue::Float(1.0)).with_brightness("LED", 0.4217);
        assert!(Layout::parse(&json!({"order": [1]})).is_err());
        assert!(Layout::parse(&json!({"autoRestart": {}})).is_err(), "order is needed");
        let s = s.with_layout(Layout::parse(&json!({"order": ["x"], "cap": {"x": {"fps": 0}}, "autoRestart": {"x": true}})).unwrap());
        assert_eq!((s.order.clone(), s.cap.len(), s.auto_restart["x"]), (vec!["x".to_string()], 0, AutoRestart(true)));
        assert_eq!((s.values("x")["level"].clone(), s.brightness("LED")), (ParamValue::Float(1.0), 0.422), "the rest stays");
    }

    #[test]
    fn mes_renamed_crosswise() {
        let s = ShowState::default().with_last_on("A", (Some("x".into()), None)).with_brightness("B", 0.5);
        let s = s.with_mes_renamed(&[("A".into(), "B".into()), ("B".into(), "A".into())]);
        assert_eq!((s.last_on("A"), s.last_on("B")), (None, Some((Some("x".into()), None))));
        assert_eq!(s.brightness("A"), 0.5);
    }

    #[test]
    fn restart_and_visibility() {
        let scene = |id: &str, group| Scene { id: id.into(), name: id.rsplit('/').next().unwrap().into(), group, file: Default::default() };
        let groups = [Group { name: "bg".into(), folder: "bg".into(), auto_restart: None }, Group { name: "lt".into(), folder: "lt".into(), auto_restart: Some(AutoRestart(true)) }];
        let s = ShowState::from_json(&json!({"autoRestart": {"bg/a": true}})).unwrap();
        let f = s.per_frame(AutoRestart(false));
        assert!(f.auto_restart(&scene("bg/a", 0), &groups).0, "set for it");
        assert!(!f.auto_restart(&scene("bg/b", 0), &groups).0);
        assert!(!f.auto_restart(&scene("bg/lt-x", 0), &groups).0, "no name rule: a background");
        let s = s.with_role("bg/k", Role::Key);
        let f = s.per_frame(AutoRestart(false));
        assert!(f.auto_restart(&scene("bg/k", 0), &groups).0, "a key");
        assert!(f.auto_restart(&scene("lt/y", 1), &groups).0, "its group restarts");
        assert!(s.per_frame(AutoRestart(true)).auto_restart(&scene("bg/b", 0), &groups).0, "--auto-restart");
        let s = s.with_layout(Layout::parse(&json!({"order": [], "autoRestart": {"bg/a": true}, "vis": {"*": {"pvw": {"bg/a": false}}}})).unwrap());
        assert!(!s.visible("LED", "pgm", &scene("bg/a", 0)), "PGM follows PVW, \"*\" for all");
        assert!(s.visible("LED", "pvw", &scene("bg/b", 0)) && !s.visible("LED", "key1", &scene("bg/b", 0)), "a background");
        assert!(!s.visible("LED", "pvw", &scene("bg/k", 0)) && s.visible("LED", "key8", &scene("bg/k", 0)), "a key");
        assert!(!s.visible("LED", "key1", &scene("bg/lt-x", 0)), "never by name");
        assert!(s.with_role("bg/k", Role::Background).roles.is_empty(), "a background is not stored");
    }
}
