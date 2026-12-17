//! Patch variables, strings, patch functions and presets: Ops.Vars.*, Ops.String.String_v2 /
//! OrString, Ops.Cables.Function / CallBack_v2 (formerly Ops.Patch.*), Ops.Number.Preset and
//! Ops.Number.SwitchNumberOnTrigger.
//!
//! The variable ops follow corelibs/vargetset (VarSetOpWrapper / VarGetOpWrapper); the variables
//! themselves live in the engine (`Engine::set_var_value`, `var_on`, "variablesChanged").

use crate::engine::{var_key, Builder, Dir, Engine, Kind, Op, OpId, PortId, Value, VarListener};
use serde_json::Value as Json;
use std::rc::Rc;

/// op.inDropDown("Variable", [], "", true): a hidden string port; without the index port its
/// value stays the Port default 0.0 until the patch sets a name.
fn var_name_port(b: &mut Builder) -> PortId {
    let p = b.in_string("Variable", "");
    b.e.ports[p].value = Value::Num(0.0);
    b.hide(p);
    p
}

/// op.outString(name): starts as ""
fn out_string(b: &mut Builder, name: &str) -> PortId {
    b.e.add_port(b.op, name, Dir::Out, Kind::String, Value::Str("".into()))
}

/// JavaScript `v != 0` (loose) for the names the variable ops test.
fn loose_ne_zero(v: &Value) -> bool {
    match v {
        Value::None => true, // null != 0
        _ => v.num() != 0.0,
    }
}

/// JavaScript parseFloat: the longest numeric prefix after leading whitespace.
pub(crate) fn parse_float(s: &str) -> f64 {
    let t = s.trim_start();
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    if t[i..].starts_with("Infinity") {
        return if b.first() == Some(&b'-') { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    let digits = |i: &mut usize| {
        let s = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - s
    };
    let mut n = digits(&mut i);
    if i < b.len() && b[i] == b'.' {
        let mut j = i + 1;
        let f = digits(&mut j);
        if n + f > 0 {
            i = j;
            n += f;
        }
    }
    if n == 0 {
        return f64::NAN;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        if digits(&mut j) > 0 {
            i = j;
        }
    }
    t[..i].parse().unwrap_or(f64::NAN)
}

#[derive(Clone, Copy, PartialEq)]
enum VarType {
    Number,
    String,
    Array,
    // --- vars2 ---
    Object,
    Texture,
}

// Ops.Vars.VarSetNumber_v2 / VarSetString_v2 (VarSetOpWrapper without trigger port) -------------

struct VarSet {
    ty: VarType,
    val: PortId,
    name: PortId,
    /// this._var: cached until the name changes (or any variable is created)
    var: Option<usize>,
}

fn var_set(b: &mut Builder, ty: VarType) -> Box<dyn Op> {
    let val = match ty {
        VarType::String => b.in_string("Value", "New String"),
        VarType::Array => b.in_array("Value"),
        VarType::Object => b.in_object("Value"),
        VarType::Texture => b.in_texture("Value"),
        _ => b.in_float("Value", 0.0),
    };
    let name = var_name_port(b);
    let create = b.in_trigger("Create new variable");
    b.hide(create);
    let helper = b.in_trigger(""); // inUiTriggerButtons("", ["Rename"])
    b.hide(helper);
    b.on_variables_changed();
    b.change_always(val);
    Box::new(VarSet { ty, val, name, var: None })
}

pub fn var_set_number_v2(b: &mut Builder) -> Box<dyn Op> {
    var_set(b, VarType::Number)
}

pub fn var_set_string_v2(b: &mut Builder) -> Box<dyn Op> {
    var_set(b, VarType::String)
}

impl VarSet {
    /// _updateName
    fn update_name(&mut self, e: &mut Engine) {
        self.var = None;
        let name = e.get(self.name).clone();
        if e.get_var(&var_key(&name)).is_none() && loose_ne_zero(&name) {
            self.set_var_value(e); // "kept because of compatibility anxiety"
        }
    }

    /// _setVarValue
    fn set_var_value(&mut self, e: &mut Engine) {
        let mut v = e.get(self.val).clone();
        let var = match self.var {
            Some(var) => var,
            None => {
                let name = e.get(self.name).clone();
                if !name.truthy() {
                    return;
                }
                if self.ty == VarType::Number {
                    if let Value::Str(s) = &v {
                        v = Value::Num(parse_float(s));
                    }
                }
                let var = e.set_var_value(&var_key(&name), v.clone());
                self.var = Some(var);
                var
            }
        };
        e.var_set(var, v);
    }
}

impl Op for VarSet {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name {
            self.update_name(e);
        } else if p == self.val {
            self.set_var_value(e);
        }
    }
    fn variables_changed(&mut self, e: &mut Engine) {
        self.update_name(e);
    }
    fn init(&mut self, e: &mut Engine) {
        self.update_name(e);
        self.set_var_value(e);
    }
}

// Ops.Vars.VarGetNumber_v2 / VarGetString / VarGetArray_v2 (VarGetOpWrapper) -------------------

struct VarGet {
    op: OpId,
    out: PortId,
    name: PortId,
    var: Option<usize>,
    listener: Option<u64>,
}

fn var_get(b: &mut Builder, ty: VarType) -> Box<dyn Op> {
    let out = match ty {
        VarType::Number => b.out_number("Value"),
        VarType::String => out_string(b, "Value"),
        VarType::Array => b.out_array("Value"),
        VarType::Object => b.out_object("Value"),
        VarType::Texture => b.out_texture("Value"),
    };
    let name = var_name_port(b);
    b.on_variables_changed();
    if ty != VarType::Array {
        // "Assign to port" only rewires links in the editor
        let assign = b.in_trigger("Assign to port");
        b.hide(assign);
    }
    Box::new(VarGet { op: b.op, out, name, var: None, listener: None })
}

pub fn var_get_number_v2(b: &mut Builder) -> Box<dyn Op> {
    var_get(b, VarType::Number)
}

pub fn var_get_string(b: &mut Builder) -> Box<dyn Op> {
    var_get(b, VarType::String)
}

pub fn var_get_array_v2(b: &mut Builder) -> Box<dyn Op> {
    var_get(b, VarType::Array)
}

impl VarGet {
    /// _init: re-subscribe (the listener moves to the end of the variable's list) and output
    fn init_var(&mut self, e: &mut Engine) {
        if let Some(l) = self.listener.take() {
            e.var_off(l);
        }
        self.var = e.get_var(&var_key(e.get(self.name)));
        if let Some(var) = self.var {
            self.listener = Some(e.var_on(var, VarListener::Op(self.op)));
        }
        // _updateTitle
        let v = match self.var {
            Some(var) => e.var_value(var).clone(),
            None => Value::Num(0.0),
        };
        self.set_out(e, v);
    }
    /// _setValueOut: set for numbers/strings, setRef for arrays (the same thing here)
    fn set_out(&mut self, e: &mut Engine, v: Value) {
        e.set(self.out, v);
    }
}

impl Op for VarGet {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name {
            self.init_var(e); // _changeVar
        }
    }
    fn variables_changed(&mut self, e: &mut Engine) {
        self.init_var(e);
    }
    fn init(&mut self, e: &mut Engine) {
        self.init_var(e);
    }
    fn var_changed(&mut self, e: &mut Engine, _listener: u64, v: &Value) {
        self.set_out(e, v.clone());
    }
}

// Ops.Vars.VarSetArray (v1) ----------------------------------------------------------------------

struct VarSetArray {
    name: PortId,
    val: PortId,
}

pub fn var_set_array(b: &mut Builder) -> Box<dyn Op> {
    let name = var_name_port(b);
    let create = b.in_trigger("Create new variable");
    b.hide(create);
    let val = b.in_array("Array");
    b.e.ports[val].value = Value::Num(0.0); // inArray without default keeps the Port default 0.0
    b.change_always(val);
    b.on_variables_changed();
    let op = VarSetArray { name, val };
    // updateVarNamesDropdown() -> updateName() -> update(): runs with the default name 0, so the
    // first VarSetArray creates the variable "0" (the dropdowns filter it out)
    op.update(b.e);
    Box::new(op)
}

impl VarSetArray {
    fn update(&self, e: &mut Engine) {
        let name = var_key(e.get(self.name));
        let v = e.get(self.val).clone();
        e.set_var_value(&name, v);
    }
}

impl Op for VarSetArray {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name || p == self.val {
            self.update(e);
        }
    }
    fn variables_changed(&mut self, e: &mut Engine) {
        self.update(e);
    }
}

// Ops.Vars.VarGetArray (v1) ----------------------------------------------------------------------

struct VarGetArray {
    op: OpId,
    name: PortId,
    out: PortId,
    var: Option<usize>,
    listener: Option<u64>,
}

pub fn var_get_array(b: &mut Builder) -> Box<dyn Op> {
    let name = var_name_port(b);
    let out = b.out_array("Array");
    b.on_variables_changed();
    let mut op = VarGetArray { op: b.op, name, out, var: None, listener: None };
    op.init_var(b.e);
    Box::new(op)
}

impl VarGetArray {
    /// init(): unlike the wrapper it leaves the output alone when the variable is missing
    fn init_var(&mut self, e: &mut Engine) {
        if self.var.is_some() {
            if let Some(l) = self.listener.take() {
                e.var_off(l);
            }
        }
        self.var = e.get_var(&var_key(e.get(self.name)));
        if let Some(var) = self.var {
            self.listener = Some(e.var_on(var, VarListener::Op(self.op)));
            let v = e.var_value(var).clone();
            e.set(self.out, v);
        }
    }
}

impl Op for VarGetArray {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name {
            self.init_var(e);
        }
    }
    fn variables_changed(&mut self, e: &mut Engine) {
        self.init_var(e);
    }
    fn var_changed(&mut self, e: &mut Engine, _listener: u64, v: &Value) {
        e.set(self.out, v.clone());
    }
}

// Ops.String.String_v2 / OrString ----------------------------------------------------------------

struct StringV2 {
    v: PortId,
    out: PortId,
}

pub fn string_v2(b: &mut Builder) -> Box<dyn Op> {
    Box::new(StringV2 { v: b.in_string("value", ""), out: out_string(b, "String") })
}

impl Op for StringV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.v {
            let v = e.get(self.v).clone();
            e.set(self.out, v);
        }
    }
}

struct OrString {
    strs: Vec<PortId>,
    out: PortId,
}

pub fn or_string(b: &mut Builder) -> Box<dyn Op> {
    let strs = (1..=8).map(|i| b.in_string(&format!("String {}", i), "")).collect();
    Box::new(OrString { strs, out: out_string(b, "Result") })
}

impl Op for OrString {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        // str0 || str1 || ... || str7: the first truthy value, else the last one
        let last = *self.strs.last().unwrap();
        let p = self.strs.iter().copied().find(|&p| e.get(p).truthy()).unwrap_or(last);
        let v = e.get(p).clone();
        e.set(self.out, v);
    }
}

// Ops.Cables.Function (Ops.Patch.Function) / Ops.Cables.CallBack_v2 (Ops.Patch.CallBack_v2) -------

struct Function {
    op: OpId,
    name: PortId,
    button: PortId,
    next: PortId,
}

pub fn function(b: &mut Builder) -> Box<dyn Op> {
    // a TYPE_VALUE port with string display; Port default 0.0
    let name = b.e.add_port(b.op, "Function Name", Dir::In, Kind::Value, Value::Num(0.0));
    Box::new(Function { op: b.op, name, button: b.in_trigger("trigger"), next: b.out_trigger("Next") })
}

impl Op for Function {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name {
            // op.patch.config[name] = triggered (old names stay registered)
            let name = var_key(e.get(self.name));
            e.set_function(&name, self.op);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.button {
            e.trigger(self.next);
        }
    }
    fn called(&mut self, e: &mut Engine, _args: &Value) {
        e.trigger(self.next);
    }
}

struct CallBackV2 {
    exe: PortId,
    name: PortId,
    params: [PortId; 3],
    values: [Value; 3],
}

pub fn callback_v2(b: &mut Builder) -> Box<dyn Op> {
    Box::new(CallBackV2 {
        exe: b.in_trigger("exe"),
        name: b.in_string("Callback Name", "myFunction"),
        params: [b.in_string("Parameter 1", ""), b.in_string("Parameter 2", ""), b.in_string("Parameter 3", "")],
        values: [Value::Num(0.0), Value::Num(0.0), Value::Num(0.0)],
    })
}

impl Op for CallBackV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if let Some(i) = self.params.iter().position(|&q| q == p) {
            self.values[i] = e.get(p).clone();
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exe {
            // patch.config[name](values); without such a function cables only logs. Functions the
            // embedding page puts into patch.config do not exist in the player.
            let name = var_key(e.get(self.name));
            let args = Value::Obj(Rc::new(self.values.to_vec()));
            e.call_function(&name, &args);
        }
    }
}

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
    fn parse_float_prefix() {
        assert_eq!(parse_float("  1.5abc"), 1.5);
        assert_eq!(parse_float("-.5e1x"), -5.0);
        assert_eq!(parse_float("3."), 3.0);
        assert_eq!(parse_float("1e"), 1.0);
        assert!(parse_float("abc").is_nan());
        assert!(parse_float("").is_nan());
        assert_eq!(parse_float("-Infinity"), f64::NEG_INFINITY);
    }

    #[test]
    fn ordered_json_keys() {
        let Some(OJson::Obj(m)) = OJson::parse(r#"{"b":1,"a":2,"2":3,"1":4}"#) else { panic!() };
        let keys: Vec<&str> = m.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["1", "2", "b", "a"]);
    }
}

// --- vars2 ---
// Object variables (VarSetObject_v2 / VarGetObject_v2), VarSetArray_v2, texture variables, and the
// JSON object ops. A JSON object travels as `Value::Obj(Rc<serde_json::Value>)`.

pub fn var_set_object_v2(b: &mut Builder) -> Box<dyn Op> {
    var_set(b, VarType::Object)
}
pub fn var_get_object_v2(b: &mut Builder) -> Box<dyn Op> {
    var_get(b, VarType::Object)
}
pub fn var_set_array_v2(b: &mut Builder) -> Box<dyn Op> {
    var_set(b, VarType::Array)
}
pub fn var_set_texture_v2(b: &mut Builder) -> Box<dyn Op> {
    var_set(b, VarType::Texture)
}
pub fn var_get_texture_v2(b: &mut Builder) -> Box<dyn Op> {
    var_get(b, VarType::Texture)
}

fn json_of(v: &Value) -> Option<Rc<Json>> {
    match v {
        Value::Obj(o) => o.clone().downcast::<Json>().ok(),
        _ => None,
    }
}

/// data.get()[key]: None for undefined
fn json_member(d: &Json, key: &str) -> Option<Json> {
    match d {
        Json::Object(m) => m.get(key).cloned(),
        Json::Array(a) => key.parse::<usize>().ok().and_then(|i| a.get(i).cloned()),
        _ => None,
    }
}

/// String(value) as JavaScript would print it
fn json_js_string(v: &Json) -> String {
    match v {
        Json::Null => "null".into(),
        Json::Bool(b) => b.to_string(),
        Json::Number(n) => Value::Num(n.as_f64().unwrap_or(f64::NAN)).as_str(),
        Json::String(s) => s.clone(),
        Json::Array(a) => a
            .iter()
            .map(|x| if x.is_null() { String::new() } else { json_js_string(x) })
            .collect::<Vec<_>>()
            .join(","),
        Json::Object(_) => "[object Object]".into(),
    }
}

// Ops.Json.ParseObject_v2 (needed as a source for the object ops) --------------------------------

struct ParseObject {
    s: PortId,
    out: PortId,
    valid: PortId,
}

pub fn parse_object_v2(b: &mut Builder) -> Box<dyn Op> {
    let s = b.in_string("JSON String", "{}");
    let out = b.out_object("Result");
    let valid = b.out_number("Valid");
    let op = ParseObject { s, out, valid };
    op.parse(b.e);
    Box::new(op)
}

impl ParseObject {
    fn parse(&self, e: &mut Engine) {
        let s = e.get(self.s).clone();
        if !s.truthy() {
            e.set(self.out, Value::None);
            e.set(self.valid, Value::Num(0.0));
            return;
        }
        match serde_json::from_str::<Json>(&s.as_str()) {
            Ok(j) => {
                let v = if j.is_null() { Value::None } else { Value::Obj(Rc::new(j)) };
                e.set(self.out, v);
                e.set(self.valid, Value::Num(1.0));
            }
            Err(_) => e.set(self.valid, Value::Num(0.0)),
        }
    }
}

impl Op for ParseObject {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.s {
            self.parse(e);
        }
    }
}

// Ops.Json.ObjectGetNumber_v2 / ObjectGetObject_v2 / ObjectGetString ------------------------------

#[derive(Clone, Copy, PartialEq)]
enum ObjGet {
    Number,
    Object,
    String,
}

struct ObjectGet {
    kind: ObjGet,
    data: PortId,
    key: PortId,
    result: PortId,
    found: Option<PortId>,
}

fn object_get(b: &mut Builder, kind: ObjGet) -> Box<dyn Op> {
    let data = b.in_object(match kind {
        ObjGet::String => "data",
        ObjGet::Object => "Object",
        ObjGet::Number => "Data",
    });
    let key = b.in_string("Key", "");
    let (result, found) = match kind {
        ObjGet::Number => {
            let r = b.out_number("Result");
            (r, Some(b.out_number("Found")))
        }
        ObjGet::Object => (b.out_object("Result"), None),
        ObjGet::String => (out_string(b, "Result"), None),
    };
    b.change_always(data);
    Box::new(ObjectGet { kind, data, key, result, found })
}

pub fn object_get_number_v2(b: &mut Builder) -> Box<dyn Op> {
    object_get(b, ObjGet::Number)
}
pub fn object_get_object_v2(b: &mut Builder) -> Box<dyn Op> {
    object_get(b, ObjGet::Object)
}
pub fn object_get_string(b: &mut Builder) -> Box<dyn Op> {
    object_get(b, ObjGet::String)
}

impl ObjectGet {
    fn exec(&self, e: &mut Engine) {
        let d = e.get(self.data).clone();
        let key = e.get(self.key).as_str();
        // None: no data; Some(None): key undefined
        let val = if d.truthy() { Some(json_of(&d).and_then(|j| json_member(&j, &key))) } else { None };
        match self.kind {
            ObjGet::Number => {
                let (n, f) = match &val {
                    None => (0.0, 0.0),
                    Some(None) => (f64::NAN, 0.0),
                    Some(Some(v)) => (parse_float(&json_js_string(v)), 1.0),
                };
                e.set(self.result, Value::Num(n));
                if let Some(found) = self.found {
                    e.set(found, Value::Num(f));
                }
            }
            ObjGet::Object => {
                let v = match val {
                    Some(Some(Json::String(s))) => Value::Str(s.as_str().into()),
                    Some(Some(Json::Number(n))) => Value::Num(n.as_f64().unwrap_or(f64::NAN)),
                    Some(Some(Json::Bool(b))) => Value::Bool(b),
                    Some(Some(Json::Null)) | Some(None) | None => Value::None,
                    Some(Some(j)) => Value::Obj(Rc::new(j)),
                };
                e.set(self.result, v);
            }
            ObjGet::String => {
                let v = match val {
                    Some(Some(v)) if !v.is_null() => Value::Str(json_js_string(&v).into()),
                    _ => Value::None,
                };
                e.set(self.result, v);
            }
        }
    }
}

impl Op for ObjectGet {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.data || p == self.key {
            self.exec(e);
        }
    }
}

// Ops.Vars.VarTriggerNumber (VarSetOpWrapper with trigger and next ports) -----------------------

struct VarTriggerNumber {
    trigger: PortId,
    val: PortId,
    next: PortId,
    name: PortId,
    var: Option<usize>,
}

pub fn var_trigger_number(b: &mut Builder) -> Box<dyn Op> {
    let trigger = b.in_trigger("Trigger");
    let val = b.in_float("Value", 0.0);
    let next = b.out_trigger("Next");
    let name = var_name_port(b);
    let create = b.in_trigger("Create new variable");
    b.hide(create);
    let helper = b.in_trigger("");
    b.hide(helper);
    b.on_variables_changed();
    b.change_always(val);
    Box::new(VarTriggerNumber { trigger, val, next, name, var: None })
}

impl VarTriggerNumber {
    /// _updateName: with a trigger port, a missing variable is created as 0
    fn update_name(&mut self, e: &mut Engine) {
        self.var = None;
        let name = e.get(self.name).clone();
        if e.get_var(&var_key(&name)).is_none() && loose_ne_zero(&name) {
            e.set_var_value(&var_key(&name), Value::Num(0.0));
        }
    }
    /// _setVarValue(true), then next
    fn set_var_value(&mut self, e: &mut Engine) {
        let mut v = e.get(self.val).clone();
        let var = match self.var {
            Some(var) => var,
            None => {
                let name = e.get(self.name).clone();
                if !name.truthy() {
                    return;
                }
                if let Value::Str(s) = &v {
                    v = Value::Num(parse_float(s));
                }
                let var = e.set_var_value(&var_key(&name), v.clone());
                self.var = Some(var);
                var
            }
        };
        e.var_set(var, v);
        e.trigger(self.next);
    }
}

impl Op for VarTriggerNumber {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name {
            self.update_name(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.trigger {
            self.set_var_value(e);
        }
    }
    fn variables_changed(&mut self, e: &mut Engine) {
        self.update_name(e);
    }
    fn init(&mut self, e: &mut Engine) {
        self.update_name(e);
    }
}
