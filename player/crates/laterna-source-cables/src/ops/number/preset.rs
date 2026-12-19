//! Ops.Number.Preset

use std::rc::Rc;
use serde_json::Value as Json;
use crate::engine::{Builder, Dir, Engine, Kind, Op, OpId, PortId, Value};
use super::ordered_json::OJson;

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
