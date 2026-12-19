//! `ShowState`: what a show keeps between two runs, as one value, and its JSON (`<show>/state.json`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::command::SceneId;
use crate::show::banks;
use crate::show::catalog::Scene;
use crate::show::brightness::Brightness;
use crate::show::config::MeName;
use crate::show::settings::AutoRestart;
use super::beat::BeatSettings;
use super::arrangement::{row_name, Arrangement, MeBanks};
use super::scene::{FrameRateCap, RenderScale, Role};
use super::lenient;
use super::values::{Animations, Values};

/// The format's version, written into every file.
pub const VERSION: u32 = 3;

/// What an ME has on program and preview (None: black).
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct OnAir {
    pub program: Option<SceneId>,
    pub preview: Option<SceneId>,
}

/// What a show keeps between two runs. Its JSON, field by field (the page reads it as "showState"):
///
/// ```json
/// {"version": 3, "order": [id], "roles": {id: "key"}, "autoRestart": {id: bool}, "cap": {id: {"fps", "blend"}},
///  "scale": {id: {"div", "dither"}}, "vis": {ME | "*": {"pvw" | "pgm" | "dskN": {id: bool}}}, "banks": {ME: …},
///  "names": {id: name}, "values": {id: {name: value}}, "presets": {id: {"1".."14": {name: value}}},
///  "animations": {id: {name: animation}}, "lastAnimations": {id: {name: {mode: animation}}},
///  "presetAnimations": {id: {"1".."14": {name: animation} | null}}, "brightness": {ME: 0..1}, "onAir": {ME: {"program", "preview"}},
///  "beat": {…} | null, "selected": id | null}
/// ```
/// A scene not in "roles" is a background. A value or animation that does not parse is left out with a warning
/// (`lenient`). A field this version does not know is kept as it is (`other`), so a newer version's data survives a
/// run of an older one.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ShowState {
    pub(super) version: u32,
    /// the columns' order, by id (the scenes not named follow as the catalog lists them)
    pub(super) order: Vec<String>,
    /// background or key, by id (a scene not named: a background)
    pub(super) roles: BTreeMap<String, Role>,
    /// restart on take, by id (else the group's, else by role)
    pub(super) auto_restart: BTreeMap<String, AutoRestart>,
    pub(super) cap: BTreeMap<String, FrameRateCap>,
    pub(super) scale: BTreeMap<String, RenderScale>,
    /// visible buttons: ME or "*", row ("pvw", "pgm", "dsk1".."dsk8"), id
    pub(super) vis: BTreeMap<String, BTreeMap<String, BTreeMap<String, bool>>>,
    pub(super) banks: BTreeMap<String, MeBanks>,
    /// what the page calls a scene instead of its folder's name, by id (strings)
    pub(super) names: BTreeMap<String, String>,
    /// control values set, by id
    pub(super) values: BTreeMap<String, Values>,
    /// by id, by slot "1".."14": every control value
    pub(super) presets: BTreeMap<String, BTreeMap<String, Values>>,
    /// what moves the values, by id: {name: animation}
    pub(super) animations: BTreeMap<String, Animations>,
    /// what moved a value last, by id and name: {mode: animation}
    pub(super) last_animations: BTreeMap<String, BTreeMap<String, Animations>>,
    /// what moved the values when a preset was stored, by id and slot
    pub(super) preset_animations: BTreeMap<String, BTreeMap<String, Option<Animations>>>,
    /// per ME
    pub(super) brightness: BTreeMap<String, Brightness>,
    /// per ME: what was on program and preview
    pub(super) on_air: BTreeMap<String, OnAir>,
    pub(super) beat: Option<BeatSettings>,
    /// the SEL scene
    pub(super) selected: Option<String>,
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
            values: Default::default(),
            presets: Default::default(),
            animations: Default::default(),
            last_animations: Default::default(),
            preset_animations: Default::default(),
            brightness: Default::default(),
            on_air: Default::default(),
            beat: None,
            selected: None,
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
        self.banks = self.banks.into_iter().map(|(me, me_banks)| (me, banks::cleaned(me_banks))).collect();
        self.names = self.names.into_iter().filter_map(|(id, name)| Some((id, banks::clean_name(&name)?))).collect();
        self.beat = self.beat.map(|beat| BeatSettings::default().with(&serde_json::to_value(beat).unwrap_or_default()));
        self
    }

    /// With the page's arrangement; the rest (values, presets, brightness, …) stays.
    pub fn with_arrangement(self, arrangement: Arrangement) -> ShowState {
        let names = arrangement.names.iter().filter_map(|(id, name)| Some((id.clone(), name.as_str().and_then(banks::clean_name)?))).collect();
        let Arrangement { order, auto_restart, cap, scale, vis, banks, .. } = arrangement;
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
    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    pub fn with_selected(self, selected: Option<String>) -> ShowState {
        ShowState { selected, ..self }
    }

    /// With nothing known on the MEs' programs and previews.
    pub fn without_on_air(self) -> ShowState {
        ShowState { on_air: BTreeMap::new(), ..self }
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

    /// An ME's brightness as last set (full if never).
    pub fn brightness(&self, me: &str) -> Brightness {
        self.brightness.get(me).copied().unwrap_or_default()
    }

    /// With an ME's brightness, rounded to 0.001.
    pub fn with_brightness(mut self, me: &str, brightness: Brightness) -> ShowState {
        self.brightness.insert(me.to_string(), brightness.rounded());
        self
    }

    /// What an ME had on program and preview (None: nothing known).
    pub fn on_air(&self, me: &str) -> Option<OnAir> {
        self.on_air.get(me).cloned()
    }

    /// With what an ME has on program and preview.
    pub fn with_on_air(mut self, me: &str, on_air: OnAir) -> ShowState {
        self.on_air.insert(me.to_string(), on_air);
        self
    }

    /// These MEs (old name, new name) keep their banks, buttons, brightness and what was on them.
    pub fn with_mes_renamed(mut self, renamed: &[(MeName, MeName)]) -> ShowState {
        fn moved<T>(by_me: &mut BTreeMap<String, T>, renamed: &[(MeName, MeName)]) {
            let under_new_names: Vec<(String, T)> = renamed.iter().filter_map(|(old, new)| Some((new.0.clone(), by_me.remove(old.as_str())?))).collect();
            by_me.extend(under_new_names);
        }
        moved(&mut self.banks, renamed);
        moved(&mut self.vis, renamed);
        moved(&mut self.brightness, renamed);
        moved(&mut self.on_air, renamed);
        self
    }

    /// The button rule (the page's `visible`): the ME's setting, else "*", else by role (keys on the DSK rows,
    /// backgrounds on PVW / PGM); PGM follows PVW.
    pub fn visible(&self, me: &str, row: &str, scene: &Scene) -> bool {
        let row = if row == "pgm" { "pvw" } else { row };
        let set_for = |me: &str| self.vis.get(me).and_then(|rows| rows.get(row)).and_then(|ids| ids.get(&scene.id)).copied();
        let by_role = row.starts_with("dsk") == (self.role(&scene.id) == Role::Key);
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
            "names": {"g/a": "Opener"}, "values": {"g/a": {"level": 0.5, "tint": [1.0, 0.5, 0.0, 1.0]}}, "presets": {"g/a": {"3": {"level": 1.0}}},
            "animations": {"g/a": {"level": beat}}, "lastAnimations": {"g/a": {"level": {"audio": audio}}},
            "presetAnimations": {"g/a": {"3": null}}, "brightness": {"LED": 0.5}, "onAir": {"LED": {"program": "g/a", "preview": null}},
            "beat": {"input": "x", "channels": "1,2", "attack": 0.5, "release": 0.25}, "selected": "g/a", "future": {"keep": [1, 2]}});
        let s = ShowState::from_json(&v).unwrap();
        assert_eq!(s.other["future"], json!({"keep": [1, 2]}), "an unknown field is kept");
        assert_eq!(s.to_json(), v, "written as read");
        assert_eq!(ShowState::from_json(&s.to_json()).unwrap(), s);
        assert_eq!(s.on_air("LED"), Some(OnAir { program: Some("g/a".into()), preview: None }));
        assert_eq!(s.preset("g/a", 3), Some((Values::from([("level".to_string(), ParamValue::Float(1.0))]), Animations::new())));
        assert_eq!(s.values("g/a")["tint"], ParamValue::Color([1.0, 0.5, 0.0, 1.0]));
        assert_eq!(s.animations("g/a")["level"].mode(), "beat");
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
        assert_eq!((s.brightness("A"), s.brightness("B")), (Brightness::FULL, Brightness::FULL));
        assert_eq!(s.names, BTreeMap::from([("x".to_string(), "Opener".to_string())]));
        assert_eq!(s.beat.as_ref().unwrap().attack, 5.0);
        assert!(ShowState::from_json(&json!({"autoRestart": {"x": 1}})).is_err(), "a wrong type is an error");
    }

    #[test]
    fn the_pages_layout() {
        let s = ShowState::default().with_value("x", "level", ParamValue::Float(1.0)).with_brightness("LED", Brightness::new(0.4217));
        assert!(Arrangement::parse(&json!({"order": [1]})).is_err());
        assert!(Arrangement::parse(&json!({"autoRestart": {}})).is_err(), "order is needed");
        let s = s.with_arrangement(Arrangement::parse(&json!({"order": ["x"], "cap": {"x": {"fps": 0}}, "autoRestart": {"x": true}})).unwrap());
        assert_eq!((s.order.clone(), s.cap.len(), s.auto_restart["x"]), (vec!["x".to_string()], 0, AutoRestart(true)));
        assert_eq!((s.values("x")["level"].clone(), s.brightness("LED")), (ParamValue::Float(1.0), Brightness::new(0.422)), "the rest stays");
    }

    #[test]
    fn mes_renamed_crosswise() {
        let s = ShowState::default().with_on_air("A", OnAir { program: Some("x".into()), preview: None }).with_brightness("B", Brightness::new(0.5));
        let s = s.with_mes_renamed(&[("A".into(), "B".into()), ("B".into(), "A".into())]);
        assert_eq!((s.on_air("A"), s.on_air("B")), (None, Some(OnAir { program: Some("x".into()), preview: None })));
        assert_eq!(s.brightness("A"), Brightness::new(0.5));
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
        let s = s.with_arrangement(Arrangement::parse(&json!({"order": [], "autoRestart": {"bg/a": true}, "vis": {"*": {"pvw": {"bg/a": false}}}})).unwrap());
        assert!(!s.visible("LED", "pgm", &scene("bg/a", 0)), "PGM follows PVW, \"*\" for all");
        assert!(s.visible("LED", "pvw", &scene("bg/b", 0)) && !s.visible("LED", "dsk1", &scene("bg/b", 0)), "a background");
        assert!(!s.visible("LED", "pvw", &scene("bg/k", 0)) && s.visible("LED", "dsk8", &scene("bg/k", 0)), "a key");
        assert!(!s.visible("LED", "dsk1", &scene("bg/lt-x", 0)), "never by name");
        assert!(s.with_role("bg/k", Role::Background).roles.is_empty(), "a background is not stored");
    }
}
