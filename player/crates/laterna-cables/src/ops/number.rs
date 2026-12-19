//! Ops.Number.*: number values, switches, presets and change triggers.

use crate::engine::{Builder, Dir, Engine, Kind, Op, OpId, PortId, Value};
use crate::ops::Registry;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::round_half_up;
use crate::ops::math::arithmetic::MapNumber;
use crate::ops::multiport::{Multi, multi_op, switch_op, switch_update};
use serde_json::Value as Json;
use std::rc::Rc;

// Ops.Number.SwitchNumberOnTrigger ---------------------------------------------------------------

struct SwitchNumberOnTrigger {
    current: PortId,
    old: PortId,
    triggered: PortId,
    exes: Vec<PortId>,
    vals: Vec<PortId>,
    default: PortId,
}

pub fn switch_number_on_trigger(b: &mut Builder) -> Box<dyn Op> {
    let current = b.out_number("Value");
    let old = b.out_number("Last Value");
    let triggered = b.out_trigger("Triggered");
    let (mut exes, mut vals) = (vec![], vec![]);
    for i in 0..8 {
        exes.push(b.in_trigger(&format!("Trigger {}", i)));
        vals.push(b.in_float(&format!("Value {}", i), 0.0));
    }
    // inValueString("Default Value"): ""; the outputs start as that string
    let default = b.in_string("Default Value", "");
    b.e.set(current, Value::Str("".into()));
    b.e.set(old, Value::Str("".into()));
    Box::new(SwitchNumberOnTrigger { current, old, triggered, exes, vals, default })
}

impl Op for SwitchNumberOnTrigger {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.default {
            let cur = e.get(self.current).clone();
            e.set(self.old, cur);
            let v = e.get(self.default).clone();
            e.set(self.current, v);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        let Some(slot) = self.exes.iter().position(|&q| q == p) else { return };
        let cur = e.get(self.current).clone();
        e.set(self.old, cur);
        let v = e.get(self.vals[slot]).clone();
        e.set(self.current, v);
        e.trigger(self.triggered);
    }
}

// Ops.Number.Preset ------------------------------------------------------------------------------

/// A JSON value whose objects keep their keys in JSON.parse order (array-index keys first,
/// ascending, then the rest as written).
enum OJson {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<OJson>),
    Obj(Vec<(String, OJson)>),
}

impl OJson {
    fn parse(s: &str) -> Option<OJson> {
        serde_json::from_str(s).ok()
    }
    fn get(&self, k: &str) -> Option<&OJson> {
        match self {
            OJson::Obj(m) => m.iter().find(|(n, _)| n == k).map(|(_, v)| v),
            _ => None,
        }
    }
    fn value(&self) -> Value {
        match self {
            OJson::Num(n) => Value::Num(*n),
            OJson::Bool(b) => Value::Bool(*b),
            OJson::Str(s) => Value::Str(s.as_str().into()),
            _ => Value::None,
        }
    }
    fn to_json(&self) -> Json {
        match self {
            OJson::Null => Json::Null,
            OJson::Bool(b) => Json::Bool(*b),
            OJson::Num(n) => serde_json::Number::from_f64(*n).map(Json::Number).unwrap_or(Json::Null),
            OJson::Str(s) => Json::String(s.clone()),
            OJson::Arr(a) => Json::Array(a.iter().map(|v| v.to_json()).collect()),
            OJson::Obj(m) => Json::Object(m.iter().map(|(k, v)| (k.clone(), v.to_json())).collect()),
        }
    }
}

impl<'de> serde::Deserialize<'de> for OJson {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<OJson, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = OJson;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("JSON")
            }
            fn visit_unit<E>(self) -> Result<OJson, E> {
                Ok(OJson::Null)
            }
            fn visit_bool<E>(self, b: bool) -> Result<OJson, E> {
                Ok(OJson::Bool(b))
            }
            fn visit_i64<E>(self, n: i64) -> Result<OJson, E> {
                Ok(OJson::Num(n as f64))
            }
            fn visit_u64<E>(self, n: u64) -> Result<OJson, E> {
                Ok(OJson::Num(n as f64))
            }
            fn visit_f64<E>(self, n: f64) -> Result<OJson, E> {
                Ok(OJson::Num(n))
            }
            fn visit_str<E>(self, s: &str) -> Result<OJson, E> {
                Ok(OJson::Str(s.to_string()))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut a: A) -> Result<OJson, A::Error> {
                let mut v = vec![];
                while let Some(x) = a.next_element()? {
                    v.push(x);
                }
                Ok(OJson::Arr(v))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut a: A) -> Result<OJson, A::Error> {
                let mut m: Vec<(String, OJson)> = vec![];
                while let Some((k, v)) = a.next_entry::<String, OJson>()? {
                    match m.iter_mut().find(|(n, _)| *n == k) {
                        Some(e) => e.1 = v, // duplicate key: last value, first position
                        None => m.push((k, v)),
                    }
                }
                let index = |k: &str| k.parse::<u32>().ok().filter(|i| i.to_string() == k && *i != u32::MAX);
                m.sort_by_key(|(k, _)| index(k).map(|i| (0, i)).unwrap_or((1, 0)));
                Ok(OJson::Obj(m))
            }
        }
        d.deserialize_any(V)
    }
}

struct PresetSet {
    /// the parsed preset object ({name, values})
    json: OJson,
}

impl PresetSet {
    fn name(&self) -> Value {
        self.json.get("name").map(|n| n.value()).unwrap_or(Value::None)
    }
    fn values(&self) -> &[(String, OJson)] {
        match self.json.get("values") {
            Some(OJson::Obj(m)) => m,
            _ => &[],
        }
    }
}

/// JavaScript `a == b` for preset names / dropdown values.
fn loose_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::None, Value::None) => true,
        (Value::None, _) | (_, Value::None) => false,
        _ => a.num() == b.num(),
    }
}

struct Preset {
    op: OpId,
    data_port: PortId,
    sets_port: PortId,
    interp_index: PortId,
    interp: PortId,
    preset_a: PortId,
    preset_b: PortId,
    fade: PortId,
    names_index: PortId,
    names: PortId,
    mv: PortId,
    out_num: PortId,
    dbg_data: PortId,
    dbg_sets: PortId,
    /// data: [{varname, title, type}]
    data: Vec<OJson>,
    presets: Vec<PresetSet>,
    /// valuePorts: the number ports created from `data`, with their variable names
    value_ports: Vec<(PortId, String)>,
    interpolate: u8,
    /// presetNames.uiAttribs.values
    names_values: Vec<Value>,
    /// setsPort.onChange is cleared after its first run
    sets_listening: bool,
}

const INTERPOLATIONS: [&str; 3] = ["None", "xfade", "a-b"];

pub fn preset(b: &mut Builder) -> Box<dyn Op> {
    let data_port = b.in_string("data", "");
    let sets_port = b.in_string("sets", "");
    // CABLES.shortId(): Math.random().toString(36).substr(2, 9)
    let r = b.random();
    let id = b.in_string("presetid", &base36_fraction(r, 9));
    let interp_index = b.in_float("Interpolation index", 0.0);
    let interp = b.in_string("Interpolation", "None");
    // inFloat("Preset A", "0"): the default stays a string
    let preset_a = b.e.add_port(b.op, "Preset A", Dir::In, Kind::Value, Value::Str("0".into()));
    let preset_b = b.e.add_port(b.op, "Preset B", Dir::In, Kind::Value, Value::Str("1".into()));
    let fade = b.in_float("Fade", 0.0);
    let names_index = b.in_float("Preset index", 0.0);
    let names = b.in_string("Preset", "");
    b.e.ports[names].value = Value::Num(0.0); // no default: Port default 0.0
    let create = b.in_trigger("Create new");
    let update = b.in_trigger("Update");
    let mv = b.in_trigger("move");
    let delete = b.in_trigger("Delete");
    let rename = b.in_trigger("Rename");
    let add = b.e.add_port(b.op, "Create Variable", Dir::Out, Kind::Value, Value::Num(0.0));
    let out_num = b.out_number("Num Presets");
    let _current = b.out_number("current Preset");
    let dbg_data = b.out_array("dbg_data");
    let dbg_sets = b.out_array("dbg_sets");
    let _ = add;
    b.change_always(preset_a);
    b.change_always(preset_b);
    for p in [data_port, id, sets_port, create, update, delete, rename, interp, names] {
        b.hide(p); // hidePort, and the switch/dropdown value ports are always hidden
    }
    let mut op = Preset {
        op: b.op,
        data_port,
        sets_port,
        interp_index,
        interp,
        preset_a,
        preset_b,
        fade,
        names_index,
        names,
        mv,
        out_num,
        dbg_data,
        dbg_sets,
        data: vec![],
        presets: vec![],
        value_ports: vec![],
        interpolate: 0,
        names_values: vec![],
        sets_listening: true,
    };
    // updateInterpolation(); updateDropdown(); updatePreset(); updateButtons();
    // (savePresets writes "[]" into data/sets before their onChange handlers exist)
    b.e.ports[data_port].value = Value::Str("[]".into());
    b.e.ports[sets_port].value = Value::Str("[]".into());
    op.update_interpolation(b.e);
    op.update_dropdown(b.e);
    op.update_preset(b.e);
    Box::new(op)
}

/// The digits after "0." of `x.toString(36)`, at most `n` of them.
fn base36_fraction(mut x: f64, n: usize) -> String {
    let mut s = String::new();
    while x > 0.0 && s.len() < n {
        x *= 36.0;
        let d = x.floor();
        s.push(std::char::from_digit(d as u32, 36).unwrap_or('0'));
        x -= d;
    }
    s
}

impl Preset {
    /// port.set(v) on one of this op's own ports while it runs (the engine can't call back into it)
    fn set_own(&mut self, e: &mut Engine, p: PortId, v: Value) {
        let port = &e.ports[p];
        if v.differs(&port.value) || port.change_always || port.kind == Kind::Array {
            e.ports[p].value = v;
            self.on_change(e, p);
        }
    }

    fn on_change(&mut self, e: &mut Engine, p: PortId) {
        if p == self.data_port {
            let parsed = match OJson::parse(&e.get(p).as_str()) {
                Some(OJson::Arr(a)) => a,
                _ => return, // JSON.parse throws: the port crashes
            };
            self.data = parsed;
            self.create_value_ports(e);
        } else if p == self.sets_port {
            if !self.sets_listening {
                return;
            }
            self.presets = match OJson::parse(&e.get(p).as_str()) {
                Some(OJson::Arr(a)) => a.into_iter().map(|json| PresetSet { json }).collect(),
                _ => return,
            };
            e.set_num(self.out_num, self.presets.len() as f64);
            self.update_dropdown(e);
            self.sets_listening = false;
        } else if p == self.interp {
            self.update_interpolation(e);
            self.sync_index(e, self.interp, self.interp_index, &INTERPOLATIONS.map(|s| Value::Str(s.into())));
        } else if p == self.interp_index {
            self.switch_index(e, self.interp_index, self.interp, &INTERPOLATIONS.map(|s| Value::Str(s.into())));
        } else if p == self.preset_a || p == self.preset_b || p == self.fade {
            self.update_fade(e);
        } else if p == self.names {
            self.update_preset(e);
            let values = self.names_values.clone();
            self.sync_index(e, self.names, self.names_index, &values);
        } else if p == self.names_index {
            let values = self.names_values.clone();
            self.switch_index(e, self.names_index, self.names, &values);
        } else if let Some((_, name)) = self.value_ports.iter().find(|(q, _)| *q == p) {
            let name = name.clone();
            let v = e.get(p).clone();
            e.set_var_value(&name, v);
        }
    }

    /// SwitchPort: the value port's "change" event moves the (unlinked) index port along
    fn sync_index(&mut self, e: &mut Engine, value: PortId, index: PortId, values: &[Value]) {
        if e.is_linked(index) {
            return;
        }
        let v = e.get(value).clone();
        if let Some(i) = values.iter().position(|x| !x.differs(&v)) {
            e.ports[index].value = Value::Num(i as f64);
        }
    }

    /// SwitchPort: indexPort.set(i) selects values[clamp(floor(i))]
    fn switch_index(&mut self, e: &mut Engine, index: PortId, value: PortId, values: &[Value]) {
        if values.is_empty() {
            return;
        }
        let i = e.num(index).floor().min(values.len() as f64 - 1.0).max(0.0);
        let i = if i.is_nan() { 0 } else { i as usize };
        e.ports[index].value = Value::Num(i as f64);
        self.set_own(e, value, values[i].clone());
    }

    /// dataPort.onChange: a number port per data entry of TYPE_VALUE, bound to its variable
    fn create_value_ports(&mut self, e: &mut Engine) {
        for i in 0..self.data.len() {
            let Some(OJson::Str(varname)) = self.data[i].get("varname") else { continue };
            let varname = varname.clone();
            let is_value = matches!(self.data[i].get("type"), Some(t @ (OJson::Num(_) | OJson::Str(_) | OJson::Bool(_))) if t.value().num() == 0.0);
            if !is_value || e.find_port(self.op, &varname).is_some() {
                continue;
            }
            let val = e.get_var(&varname).map(|v| e.var_value(v).clone());
            let p = e.add_port(self.op, &varname, Dir::In, Kind::Value, Value::Num(0.0));
            if let Some(v) = &val {
                e.ports[p].value = v.clone(); // setInitialValue, before the onChange exists
            }
            self.value_ports.push((p, varname));
            self.set_own(e, p, val.unwrap_or(Value::None)); // port.set(undefined) stores null
            self.on_change(e, p); // forceChange
        }
        self.set_debug_output(e);
    }

    fn update_interpolation(&mut self, e: &mut Engine) {
        match e.get(self.interp) {
            Value::Str(s) if &**s == "None" => self.interpolate = 0,
            Value::Str(s) if &**s == "xfade" => self.interpolate = 1,
            Value::Str(s) if &**s == "a-b" => self.interpolate = 2,
            _ => {}
        }
        if self.interpolate != 0 {
            self.update_fade(e);
        } else {
            self.update_preset(e);
        }
    }

    fn update_fade(&mut self, e: &mut Engine) {
        if self.interpolate == 0 {
            return;
        }
        let len = self.presets.len() as f64;
        let (fade, mut ia, mut ib);
        if self.interpolate == 2 {
            let pr = e.num(self.preset_a);
            ia = pr.floor();
            ib = pr.ceil();
            fade = pr % 1.0;
            if ia >= len {
                ia = len - 1.0;
            }
            if ib >= len {
                ib = len - 1.0;
            }
        } else {
            fade = e.num(self.fade);
            ia = e.num(self.preset_a).floor();
            ib = e.num(self.preset_b).floor();
        }
        let idx = |i: f64| if i >= 0.0 && i < len { Some(i as usize) } else { None };
        let (Some(a), Some(b)) = (idx(ia), idx(ib)) else { return }; // "preset not found"
        let changes: Vec<(String, f64)> = self.presets[a]
            .values()
            .iter()
            .map(|(k, av)| {
                let av = json_num(Some(av));
                let bv = json_num(self.presets[b].values().iter().find(|(n, _)| n == k).map(|(_, v)| v));
                (k.clone(), av + (bv - av) * fade)
            })
            .collect();
        for (k, v) in changes {
            e.set_var_value(&k, Value::Num(v));
        }
    }

    fn save_presets(&mut self, e: &mut Engine) {
        // dataPort/setsPort get JSON.stringify(data/presets): hidden ports whose onChange only
        // re-parses what this op already holds, so they are left as loaded
        e.set_num(self.out_num, self.presets.len() as f64);
        self.set_debug_output(e);
    }

    fn update_dropdown(&mut self, e: &mut Engine) {
        self.names_values = self.presets.iter().map(|p| p.name()).collect();
        self.save_presets(e);
    }

    fn update_preset(&mut self, e: &mut Engine) {
        let name = e.get(self.names).clone();
        let Some(i) = self.presets.iter().position(|p| loose_eq(&p.name(), &name)) else { return };
        let values: Vec<(String, Value)> = self.presets[i].values().iter().map(|(k, v)| (k.clone(), v.value())).collect();
        for (k, v) in values {
            if let Some(p) = e.find_port(self.op, &k) {
                self.set_own(e, p, v);
                if self.interpolate == 0 {
                    self.on_change(e, p); // forceChange
                }
            }
        }
        if self.interpolate != 0 {
            self.update_fade(e);
        }
    }

    fn set_debug_output(&mut self, e: &mut Engine) {
        let data = Json::Array(self.data.iter().map(|d| d.to_json()).collect());
        let sets = Json::Array(self.presets.iter().map(|p| p.json.to_json()).collect());
        e.set(self.dbg_data, Value::Obj(Rc::new(data)));
        e.set(self.dbg_sets, Value::Obj(Rc::new(sets)));
    }
}

/// a JSON preset value in JavaScript arithmetic (undefined -> NaN, null -> 0)
fn json_num(v: Option<&OJson>) -> f64 {
    match v {
        None => f64::NAN,
        Some(OJson::Null) => 0.0,
        Some(v) => v.value().num(),
    }
}

impl Op for Preset {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        self.on_change(e, p);
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.mv {
            // move.onTriggered(which): a linked trigger passes no button, so nothing moves
            self.update_dropdown(e);
            self.update_preset(e);
        }
    }
    fn init(&mut self, e: &mut Engine) {
        // "it happened again": presets without data entries get them from the first preset
        if !self.presets.is_empty() && self.data.is_empty() {
            self.data = self.presets[0]
                .values()
                .iter()
                .map(|(k, _)| OJson::Obj(vec![("varname".into(), OJson::Str(k.clone())), ("type".into(), OJson::Num(0.0)), ("title".into(), OJson::Str(k.clone()))]))
                .collect();
            // saveData() -> dataPort.set(JSON.stringify(data)) -> dataPort.onChange
            e.ports[self.data_port].value = Value::Str(Json::Array(self.data.iter().map(|d| d.to_json()).collect()).to_string().into());
            self.create_value_ports(e);
            self.save_presets(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_json_keys() {
        let Some(OJson::Obj(m)) = OJson::parse(r#"{"b":1,"a":2,"2":3,"1":4}"#) else { panic!() };
        let keys: Vec<&str> = m.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["1", "2", "b", "a"]);
    }
}

// Ops.Number.RouteNumber -------------------------------------------------------------------------

struct RouteNumber {
    index: PortId,
    value: PortId,
    default: PortId,
    only_one: PortId,
    outs: Vec<PortId>,
    last: Option<usize>,
}

pub fn route_number(b: &mut Builder) -> Box<dyn Op> {
    let mut op = RouteNumber {
        index: b.in_float("Index", 0.0),
        value: b.in_float("Value", 1.0),
        default: b.in_float("Default Value", 0.0),
        only_one: b.in_bool("Set inactive to default", false),
        outs: vec![],
        last: None,
    };
    op.outs = (0..10).map(|i| b.out_number(&format!("Index {i} Value"))).collect();
    op.set_defaults(b.e);
    Box::new(op)
}

impl RouteNumber {
    fn set_defaults(&mut self, e: &mut Engine) {
        let d = e.num(self.default);
        for &o in &self.outs {
            e.set_num(o, d);
        }
        self.update(e);
    }
    fn update(&mut self, e: &mut Engine) {
        // Math.round, clamp 0..9 (NaN stays NaN in JS and indexes nothing)
        let i = round_half_up(e.num(self.index)).max(0.0).min(9.0);
        if i.is_nan() {
            return;
        }
        let i = i as usize;
        if e.bool(self.only_one) {
            if let Some(l) = self.last.filter(|&l| l != i) {
                let d = e.num(self.default);
                e.set_num(self.outs[l], d);
            }
        }
        let v = e.num(self.value);
        e.set_num(self.outs[i], v);
        self.last = Some(i);
    }
}

impl Op for RouteNumber {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.index || p == self.value {
            self.update(e);
        } else if p == self.default {
            self.set_defaults(e);
        } else if p == self.only_one && e.bool(self.only_one) {
            self.set_defaults(e);
            self.update(e);
        }
    }
}

// Ops.Number.TriggerOnChangeNumber_v2 ------------------------------------------------------------

struct TriggerOnChangeNumberV2 {
    value: PortId,
    next: PortId,
    number: PortId,
}

pub fn trigger_on_change_number_v2(b: &mut Builder) -> Box<dyn Op> {
    Box::new(TriggerOnChangeNumberV2 { value: b.in_float("Value", 0.0), next: b.out_trigger("Next"), number: b.out_number("Number") })
}

impl Op for TriggerOnChangeNumberV2 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.num(self.value);
        e.set_num(self.number, v);
        e.trigger(self.next);
    }
    /// op.init (after every op's onLoaded): triggers once when the value port is linked
    fn init(&mut self, e: &mut Engine) {
        if e.is_linked(self.value) {
            e.trigger(self.next);
        }
    }
}

pub(crate) struct Number {
    pub(crate) v: PortId,
    pub(crate) out: PortId,
}

pub fn number(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Number { v: b.in_float("value", 0.0), out: b.out_number("result") })
}

impl Op for Number {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.num(self.v);
        e.set_num(self.out, v);
    }
}

pub fn integer(b: &mut Builder) -> Box<dyn Op> {
    Box::new(MapNumber { input: b.in_float("Integer", 0.0), out: b.out_number("Number out"), f: f64::floor })
}

// Ops.Number.SwitchNumber -------------------------------------------------------------------------

struct SwitchNumber {
    idx: PortId,
    result: PortId,
    values: Vec<PortId>,
}

pub fn switch_number(b: &mut Builder) -> Box<dyn Op> {
    let idx = b.in_float("Index", 0.0);
    let result = b.out_number("Result");
    let values = (0..16).map(|i| b.in_float(&format!("Value {i}"), 0.0)).collect();
    Box::new(SwitchNumber { idx, result, values })
}

impl Op for SwitchNumber {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        // valuePorts[i]: only integer indices name a port
        let i = e.num(self.idx);
        if i >= 0.0 && i.fract() == 0.0 && (i as usize) < self.values.len() {
            let v = e.get(self.values[i as usize]).clone();
            e.set(self.result, v);
        }
    }
}

// Ops.Number.PreviousNumberStore -----------------------------------------------------------------

struct PreviousNumberStore {
    val: PortId,
    current: PortId,
    previous: PortId,
    old: f64,
}

pub fn previous_number_store(b: &mut Builder) -> Box<dyn Op> {
    let val = b.in_float("Value", 0.0);
    let current = b.out_number("Current Value");
    let previous = b.out_number("Previous Value");
    Box::new(PreviousNumberStore { val, current, previous, old: 0.0 })
}

impl Op for PreviousNumberStore {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        e.set_num(self.previous, self.old);
        self.old = e.num(self.val);
        e.set_num(self.current, self.old);
    }
}

/// Ops.Number.DelayedNumber: a value change becomes visible `Delay` s later (free timer), through a CABLES.Anim
/// with absolute easing; Update outputs the anim's value now
pub fn delayed_number(b: &mut Builder) -> Box<dyn Op> {
    let mut keys: Vec<(f64, f64)> = vec![];
    // Anim.getValue with absolute easing
    fn get(keys: &[(f64, f64)], t: f64) -> f64 {
        let Some(last) = keys.last() else { return 0.0 };
        if t > last.0 {
            return last.1;
        }
        if t < keys[0].0 {
            return keys[0].1;
        }
        keys.iter().rev().find(|k| t >= k.0).map_or(keys[0].1, |k| k.1)
    }
    fn set(keys: &mut Vec<(f64, f64)>, t: f64, v: f64) {
        if keys.last().is_none_or(|l| t <= l.0) {
            if let Some(k) = keys.iter_mut().find(|k| k.0 == t) {
                k.1 = v;
                return;
            }
        }
        keys.push((t, v));
        keys.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    func(b, &[T("Update"), F("Value", 0.0), F("Delay", 0.5), ON("Result", 0.0), B("Clear on Change", false)], false, move |c, ev| match ev {
        Ev::Trigger(0) => {
            let v = get(&keys, c.e.free_timer());
            c.set(3, if v.is_nan() { 0.0 } else { v }); // || 0
        }
        Ev::Change(1) => {
            let t = c.e.free_timer();
            if c.b(4) {
                // anim.clear(t): keep the current value as the only key (time 0: no key)
                let v = if t != 0.0 { get(&keys, t) } else { 0.0 };
                keys.clear();
                if t != 0.0 {
                    set(&mut keys, t, v);
                }
            }
            let (d, v) = (c.n(2), c.n(1));
            set(&mut keys, t + d, v);
            let last_key = keys.iter().rposition(|k| k.0 < t).unwrap_or(0);
            if last_key > 2 {
                keys.drain(0..last_key);
            }
        }
        _ => {}
    })
}

/// Ops.Number.SumMultiPort_v2 (the sum goes to "Num Values"; "Number" is never set)
pub fn sum_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "Numbers", Dir::In, Kind::Value, 2);
    let result = b.out_number("Number");
    let num = b.out_number("Num Values");
    multi_op(m, vec![], vec![result, num], |o, e| {
        let sum: f64 = o.multi.ports().iter().map(|p| e.num(*p)).sum();
        e.set_num(o.outs[1], sum);
    })
}

/// Ops.Number.SwitchNumberMultiPort_v2
pub fn switch_number_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let (m, index, result, num) = switch_op(b, "Numbers", Kind::Value, "Number");
    multi_op(m, vec![index], vec![result, num], switch_update)
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Number.DelayedNumber", delayed_number);
    r.insert("Ops.Number.Integer", integer);
    r.insert("Ops.Number.Number", number);
    r.insert("Ops.Number.Preset", preset);
    r.insert("Ops.Number.PreviousNumberStore", previous_number_store);
    r.insert("Ops.Number.RouteNumber", route_number);
    r.insert("Ops.Number.SumMultiPort_v2", sum_multi_port_v2);
    r.insert("Ops.Number.SwitchNumber", switch_number);
    r.insert("Ops.Number.SwitchNumberMultiPort_v2", switch_number_multi_port_v2);
    r.insert("Ops.Number.SwitchNumberOnTrigger", switch_number_on_trigger);
    r.insert("Ops.Number.TriggerOnChangeNumber_v2", trigger_on_change_number_v2);
}
