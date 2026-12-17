//! Ops built on multi-ports (op.inMultiPort2 / outMultiPort2): a variable number of sub-ports
//! "<name>_0" ... whose last one is the editor's "add port" and not part of the port's value.
//!
//! The multi-port's onChange runs when a sub-port changes or a sub-port's links change, and once at
//! load when the file asks for more sub-ports than the minimum (checkNum adds them).

use super::arrays::StrArray;
use crate::engine::{Builder, Dir, Engine, Kind, Op, PortId, Value};
use std::rc::Rc;

/// the sub-ports of a multi-port, the "add port" included
struct Multi {
    subs: Vec<PortId>,
    /// more sub-ports than the minimum were created (checkNum fired onChange at load)
    grew: bool,
}

impl Multi {
    fn new(b: &mut Builder, name: &str, dir: Dir, kind: Kind, min: usize) -> Multi {
        let subs = b.multi_port2(name, dir, kind, min);
        let grew = subs.len() > min;
        Multi { subs, grew }
    }
    /// port.get(): all sub-ports but the add port
    fn ports(&self) -> &[PortId] {
        &self.subs[..self.subs.len().saturating_sub(1)]
    }
    fn index(&self, p: PortId) -> Option<usize> {
        self.subs.iter().position(|s| *s == p)
    }
}

/// JS truthiness of a port value
fn truthy(v: &Value) -> bool {
    match v {
        Value::None => false,
        Value::Num(n) => *n != 0.0 && !n.is_nan(),
        Value::Bool(b) => *b,
        Value::Str(s) => !s.is_empty(),
        _ => true,
    }
}

/// An op whose result is recomputed by `update` when the multi-port (or one of `extra`) changes.
struct MultiOp {
    multi: Multi,
    extra: Vec<PortId>,
    outs: Vec<PortId>,
    update: fn(&MultiOp, &mut Engine),
}

impl Op for MultiOp {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if self.multi.index(p).is_some() || self.extra.contains(&p) {
            (self.update)(self, e);
        }
    }
    fn link_changed(&mut self, e: &mut Engine, p: PortId) {
        if self.multi.index(p).is_some() {
            (self.update)(self, e);
        }
    }
    fn values_set(&mut self, e: &mut Engine) {
        if self.multi.grew {
            (self.update)(self, e);
        }
    }
}

fn multi_op(multi: Multi, extra: Vec<PortId>, outs: Vec<PortId>, update: fn(&MultiOp, &mut Engine)) -> Box<dyn Op> {
    Box::new(MultiOp { multi, extra, outs, update })
}

/// Ops.Boolean.And_v2
pub fn and_v2(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "Booleans", Dir::In, Kind::Value, 2);
    let out = b.out_number("Result");
    multi_op(m, vec![], vec![out], |o, e| {
        let all = o.multi.ports().iter().all(|p| truthy(e.get(*p)));
        e.set_num(o.outs[0], all as i32 as f64);
    })
}

/// Ops.Boolean.Or_v2
pub fn or_v2(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "Booleans", Dir::In, Kind::Value, 6);
    let out = b.out_number("Result");
    multi_op(m, vec![], vec![out], |o, e| {
        let any = o.multi.ports().iter().any(|p| truthy(e.get(*p)));
        e.set(o.outs[0], Value::Bool(any));
    })
}

/// Ops.Boolean.OrNumber_v3: the first truthy number (nothing set when there is none)
pub fn or_number_v3(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "Number ", Dir::In, Kind::Value, 2);
    let out = b.out_number("Result");
    multi_op(m, vec![], vec![out], |o, e| {
        if let Some(p) = o.multi.ports().iter().find(|p| truthy(e.get(**p))) {
            let v = e.get(*p).clone();
            e.set(o.outs[0], v);
        }
    })
}

/// Ops.String.OrString_v2: the first non-empty string
pub fn or_string_v2(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "String ", Dir::In, Kind::String, 2);
    let out = b.out_string("Result");
    multi_op(m, vec![], vec![out], |o, e| {
        if let Some(p) = o.multi.ports().iter().find(|p| truthy(e.get(**p))) {
            let v = e.get(*p).clone();
            e.set(o.outs[0], v);
        }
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

/// Math.ceil(Math.min(n - 1, Math.max(0, index)))
fn switch_index(o: &MultiOp, e: &Engine) -> usize {
    let n = o.multi.ports().len() as f64;
    let i = e.num(o.extra[0]);
    let i = if i.is_nan() { f64::NAN } else { (n - 1.0).min(0f64.max(i)).ceil() };
    if i.is_nan() || i < 0.0 { 0 } else { i as usize }
}

fn switch_op(b: &mut Builder, multi: &str, kind: Kind, out: &str) -> (Multi, PortId, PortId, PortId) {
    let index = b.in_float("Index", 0.0);
    let m = Multi::new(b, multi, Dir::In, kind, 2);
    let result = match kind {
        Kind::String => b.out_string(out),
        Kind::Array => b.out_array(out),
        _ => b.out_number(out),
    };
    let num = b.out_number("Num Values");
    (m, index, result, num)
}

fn switch_update(o: &MultiOp, e: &mut Engine) {
    let i = switch_index(o, e);
    let v = o.multi.ports().get(i).map(|p| e.get(*p).clone()).unwrap_or(Value::None);
    e.set(o.outs[0], v);
    e.set_num(o.outs[1], o.multi.ports().len() as f64);
}

/// Ops.Number.SwitchNumberMultiPort_v2
pub fn switch_number_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let (m, index, result, num) = switch_op(b, "Numbers", Kind::Value, "Number");
    multi_op(m, vec![index], vec![result, num], switch_update)
}

/// Ops.String.SwitchStringMultiPort_v2
pub fn switch_string_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let (m, index, result, num) = switch_op(b, "Strings", Kind::String, "String");
    multi_op(m, vec![index], vec![result, num], switch_update)
}

/// Ops.Array.SwitchArrayMultiPort_v2
pub fn switch_array_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let (m, index, result, num) = switch_op(b, "Arrays", Kind::Array, "Number");
    multi_op(m, vec![index], vec![result, num], switch_update)
}

/// Ops.String.Concat_v3
pub fn concat_v3(b: &mut Builder) -> Box<dyn Op> {
    let sep = b.in_string("Seperator", "None");
    let m = Multi::new(b, "Strings", Dir::In, Kind::String, 3);
    let out = b.out_string("String");
    let num = b.out_number("Num Strings");
    multi_op(m, vec![sep], vec![out, num], |o, e| {
        let sep = match e.get(o.extra[0]).as_str().as_str() {
            "None" => String::new(),
            "LineBreak" => "\n".into(),
            "Space" => " ".into(),
            s => s.to_string(),
        };
        let ports = o.multi.ports();
        let mut s = String::new();
        for (i, p) in ports.iter().enumerate() {
            // str += port.get() || ""
            let v = e.get(*p);
            if truthy(v) {
                s += &match v {
                    Value::Num(n) => super::arrays::js_number_to_string(*n),
                    v => v.as_str(),
                };
            }
            if i != ports.len() - 1 {
                s += &sep;
            }
        }
        e.set(o.outs[0], Value::Str(s.into()));
        e.set_num(o.outs[1], ports.len() as f64);
    })
}

/// Ops.Array.NumbersToArrayMultiPort_v2
pub fn numbers_to_array_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "Numbers", Dir::In, Kind::Value, 2);
    let out = b.out_array("Result");
    let num = b.out_number("Num Values");
    multi_op(m, vec![], vec![out, num], |o, e| {
        // parseFloat(v) || 0
        let arr: Vec<f64> = o
            .multi
            .ports()
            .iter()
            .map(|p| {
                let v = match e.get(*p) {
                    Value::Str(s) => super::vars::parse_float(s),
                    v => v.num(),
                };
                if v.is_nan() { 0.0 } else { v }
            })
            .collect();
        let n = arr.len();
        e.set(o.outs[0], Value::Arr(Rc::new(arr)));
        e.set_num(o.outs[1], n as f64);
    })
}

/// Ops.Array.ArrayMergeMultiPort
pub fn array_merge_multi_port(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "Arrays", Dir::In, Kind::Array, 2);
    let out = b.out_array("Result");
    let groups = b.out_array("Groups");
    let len = b.out_number("Array length");
    multi_op(m, vec![], vec![out, groups, len], |o, e| {
        let (mut arr, mut g) = (vec![], vec![]);
        for (i, p) in o.multi.ports().iter().enumerate() {
            if let Value::Arr(a) = e.get(*p) {
                arr.extend_from_slice(a);
                g.extend(std::iter::repeat(i as f64).take(a.len()));
            }
        }
        let n = arr.len();
        e.set(o.outs[0], Value::Arr(Rc::new(arr)));
        e.set(o.outs[1], Value::Arr(Rc::new(g)));
        e.set_num(o.outs[2], n as f64);
    })
}

// trigger multi-ports ---------------------------------------------------------------------------------

/// Ops.Trigger.SequenceMultiPort_v2: any input triggers every output in order
struct SequenceMulti {
    inputs: Multi,
    outputs: Multi,
}

pub fn sequence_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let inputs = Multi::new(b, "Input", Dir::In, Kind::Trigger, 4);
    let outputs = Multi::new(b, "Output", Dir::Out, Kind::Trigger, 4);
    Box::new(SequenceMulti { inputs, outputs })
}

impl Op for SequenceMulti {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if self.inputs.index(p).is_some() {
            for o in self.outputs.ports().to_vec() {
                e.trigger(o);
            }
        }
    }
}

/// Ops.Trigger.RouteTrigger_v2
struct RouteTrigger {
    exe: PortId,
    switch: PortId,
    total: PortId,
    names: PortId,
    outs: Multi,
}

pub fn route_trigger_v2(b: &mut Builder) -> Box<dyn Op> {
    let exe = b.in_trigger("Execute");
    let switch = b.in_float("Switch Value", 0.0);
    let total = b.out_number("Total Connections");
    let names = b.out_array("Connected Op Names");
    let outs = Multi::new(b, "Trigger", Dir::Out, Kind::Trigger, 3);
    Box::new(RouteTrigger { exe, switch, total, names, outs })
}

impl Op for RouteTrigger {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p != self.exe {
            return;
        }
        let trigs = self.outs.ports().to_vec();
        e.set_num(self.total, trigs.len() as f64);
        let i = e.num(self.switch).floor();
        if i >= 0.0 && (i as usize) < trigs.len() {
            e.trigger(trigs[i as usize]);
        }
    }
    fn link_changed(&mut self, e: &mut Engine, p: PortId) {
        // the linked ops (opIds of their definitions: the player has their names)
        if self.outs.index(p).is_some() {
            let names: Vec<String> = self.outs.ports().iter().filter_map(|s| e.linked_op_name(*s)).collect();
            e.set(self.names, Value::Obj(Rc::new(StrArray(names))));
        }
    }
}

/// Ops.Trigger.NumberByTriggerMultiPort_v2
struct NumberByTrigger {
    inputs: Multi,
    out: PortId,
}

pub fn number_by_trigger_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let inputs = Multi::new(b, "Trigger", Dir::In, Kind::Trigger, 2);
    b.out_trigger("Next");
    let out = b.out_number("Number Triggered");
    Box::new(NumberByTrigger { inputs, out })
}

impl Op for NumberByTrigger {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if let Some(i) = self.inputs.index(p) {
            e.set_num(self.out, i as f64);
        }
    }
}

/// Ops.Math.RandomNumbers_v4: seeded numbers on an output multi-port
pub fn random_numbers_v4(b: &mut Builder) -> Box<dyn Op> {
    let seed = b.in_float("Seed", 1.0);
    let min = b.in_float("Min", 0.0);
    let max = b.in_float("Max", 1.0);
    let m = Multi::new(b, "Random", Dir::Out, Kind::Value, 4);
    let op = MultiOp { multi: m, extra: vec![seed, min, max], outs: vec![], update: |o, e| {
        let (seed, lo, hi) = (e.num(o.extra[0]), e.num(o.extra[1]), e.num(o.extra[2]));
        let s = if seed.is_nan() { 0.0 } else { seed };
        e.random_seed = s.abs() * 571.1 + 1.0;
        for p in o.multi.ports().to_vec() {
            let v = e.seeded_random() * (hi - lo) + lo;
            e.set_num(p, v);
        }
    } };
    (op.update)(&op, b.e);
    Box::new(op)
}

pub fn register(r: &mut std::collections::HashMap<&'static str, crate::engine::Constructor>) {
    let list: &[(&'static str, crate::engine::Constructor)] = &[
        ("Ops.Boolean.And_v2", and_v2),
        ("Ops.Boolean.Or_v2", or_v2),
        ("Ops.Boolean.OrNumber_v3", or_number_v3),
        ("Ops.String.OrString_v2", or_string_v2),
        ("Ops.Number.SumMultiPort_v2", sum_multi_port_v2),
        ("Ops.Number.SwitchNumberMultiPort_v2", switch_number_multi_port_v2),
        ("Ops.String.SwitchStringMultiPort_v2", switch_string_multi_port_v2),
        ("Ops.Array.SwitchArrayMultiPort_v2", switch_array_multi_port_v2),
        ("Ops.String.Concat_v3", concat_v3),
        ("Ops.Array.NumbersToArrayMultiPort_v2", numbers_to_array_multi_port_v2),
        ("Ops.Array.ArrayMergeMultiPort", array_merge_multi_port),
        ("Ops.Trigger.SequenceMultiPort_v2", sequence_multi_port_v2),
        ("Ops.Trigger.RouteTrigger_v2", route_trigger_v2),
        ("Ops.Trigger.NumberByTriggerMultiPort_v2", number_by_trigger_multi_port_v2),
        ("Ops.Math.RandomNumbers_v4", random_numbers_v4),
    ];
    for (n, f) in list {
        r.insert(n, *f);
    }
}
