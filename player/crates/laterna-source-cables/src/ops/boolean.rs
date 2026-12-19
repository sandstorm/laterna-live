//! Ops.Boolean.*: boolean logic, toggles and edge triggers.

use crate::engine::{Builder, Dir, Engine, Kind, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::math::arithmetic::MapNumber;
use crate::ops::multiport::{Multi, multi_op, truthy};

// Ops.Boolean.MonoFlop ---------------------------------------------------------------------------------

struct MonoFlop {
    trigger: PortId,
    duration: PortId,
    value_true: PortId,
    value_false: PortId,
    reset: PortId,
    activated: PortId,
    ended: PortId,
    result: PortId,
    /// due time of the pending setTimeout
    due: Option<f64>,
}

pub fn mono_flop(b: &mut Builder) -> Box<dyn Op> {
    let trigger = b.in_trigger("Trigger");
    let duration = b.in_float("Duration", 1.0);
    let value_true = b.in_float("Value True", 1.0);
    let value_false = b.in_float("Value False", 0.0);
    let reset = b.in_trigger("Reset");
    let activated = b.out_trigger("Activated");
    let ended = b.out_trigger("Ended");
    let result = b.out_number("Result");
    b.e.set(result, Value::Bool(false));
    b.before_frame();
    Box::new(MonoFlop { trigger, duration, value_true, value_false, reset, activated, ended, result, due: None })
}

impl Op for MonoFlop {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.reset {
            let v = e.get(self.value_false).clone();
            e.set(self.result, v);
            self.due = None;
        } else if p == self.trigger {
            // result.get() == valueFalse.get() (false == 0 in JS)
            if e.get(self.result).num() == e.num(self.value_false) {
                e.trigger(self.activated);
            }
            let v = e.get(self.value_true).clone();
            e.set(self.result, v);
            self.due = Some(e.timeout_due(e.num(self.duration)));
        }
    }
    fn before_frame(&mut self, e: &mut Engine, now: f64) {
        if let Some(due) = self.due.filter(|d| *d <= now) {
            self.due = None;
            let prev = e.timer_now.replace(due);
            let v = e.get(self.value_false).clone();
            e.set(self.result, v);
            e.trigger(self.ended);
            e.timer_now = prev;
        }
    }
}

/// Ops.Boolean.BoolToNumber_v2
pub fn bool_to_number_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[B("Use Value 1", false), F("Value 0", 0.0), F("Value 1", 1.0), ON("Out Value", 0.0)], false, |c, ev| {
        if let Ev::Change(_) = ev {
            let v = if c.b(0) { c.v(2) } else { c.v(1) };
            c.setv(3, v);
        }
    })
}

/// Ops.Boolean.BoolToString
pub fn bool_to_string(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[B("Boolean", false), S("False", "false"), S("True", "true"), OS("String")], true, |c, ev| match ev {
        Ev::Init => c.setv(3, Value::Str("false".into())),
        Ev::Change(_) => {
            let v = if c.b(0) { c.v(2) } else { c.v(1) };
            c.setv(3, v);
        }
        _ => {}
    })
}

/// Ops.Boolean.BoolByTrigger
pub fn bool_by_trigger(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("True"), T("false"), ON("Result", 0.0)], false, |c, ev| match ev {
        Ev::Trigger(0) => c.setv(2, Value::Bool(true)),
        Ev::Trigger(1) => c.setv(2, Value::Bool(false)),
        _ => {}
    })
}

/// Ops.Boolean.OrNumber
pub fn or_number(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Number", 0.0), F("Or", 1.0), ON("Result", 0.0)], true, |c, ev| {
        if matches!(ev, Ev::Init | Ev::Change(_)) {
            let n = c.n(0);
            let v = if n == 0.0 || n.is_nan() { c.v(1) } else { c.v(0) };
            c.setv(2, v);
        }
    })
}

/// Ops.Boolean.ToggleBoolValue (legacy; input changeAlways): out = !(in == 1)
pub fn toggle_bool_value(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[B("in bool", false), ON("out bool", 0.0)], true, |c, ev| match ev {
        Ev::Init => {
            let p = c.port(0);
            c.e.ports[p].change_always = true;
        }
        Ev::Change(0) => {
            let v = c.n(0) == 1.0;
            c.set_bool(1, !v);
        }
        _ => {}
    })
}

/// Ops.Boolean.TriggerBoolean (legacy)
pub fn trigger_boolean(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("True"), T("false"), ON("Result", 0.0)], false, |c, ev| match ev {
        Ev::Trigger(0) => c.setv(2, Value::Bool(true)),
        Ev::Trigger(1) => c.setv(2, Value::Bool(false)),
        _ => {}
    })
}

/// Ops.Boolean.BoolToNumber
pub fn bool_to_number(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[B("bool", false), ON("number", 0.0)], false, |c, ev| {
        if ev == Ev::Change(0) {
            let v = c.b(0);
            c.set(1, if v { 1.0 } else { 0.0 });
        }
    })
}

/// Ops.Boolean.IfFalseThen_v2
pub fn if_false_then_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Exe"), B("Boolean", false), OT("then"), OT("else")], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let v = c.b(1);
            c.trig(if v { 3 } else { 2 });
        }
    })
}

/// An inBool port as its onChange handler sees it. cables stores booleans as 0/1 (deSerialize
/// converts true/false), so `false` arriving on a port that holds 0 is no change; native ports
/// keep Bool and Num apart, so ops with side effects in onChange compare the numeric value.
pub(crate) struct BoolIn {
    pub(crate) port: PortId,
    pub(crate) last: f64,
}

impl BoolIn {
    pub(crate) fn new(b: &mut Builder, name: &str, v: bool) -> BoolIn {
        BoolIn { port: b.in_bool(name, v), last: v as i32 as f64 }
    }
    /// true when the port value really changed since the last call
    pub(crate) fn changed(&mut self, e: &Engine) -> bool {
        let v = e.num(self.port);
        if v == self.last {
            return false;
        }
        self.last = v;
        true
    }
}

// Ops.Boolean.ToggleBool -------------------------------------------------------------------------

struct ToggleBool {
    trigger: PortId,
    out: PortId,
    default: PortId,
    the_bool: bool,
}

pub fn toggle_bool(b: &mut Builder) -> Box<dyn Op> {
    let trigger = b.in_trigger("trigger");
    b.in_trigger("reset");
    let out = b.out_number("result"); // outBool: p.set(0)
    let default = b.in_bool("Default", false);
    b.e.set(out, Value::Bool(false)); // outBool.set(theBool)
    Box::new(ToggleBool { trigger, out, default, the_bool: false })
}

impl Op for ToggleBool {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.trigger {
            self.the_bool = !self.the_bool;
            e.set(self.out, Value::Bool(self.the_bool));
        } else {
            // theBool = inDefault.get(): the port holds 0/1, which the out port passes on as is
            self.the_bool = e.bool(self.default);
            let v = e.num(self.default);
            e.set(self.out, Value::Num(v));
        }
    }
}

// Ops.Boolean.ToggleBool_v2 ----------------------------------------------------------------------

struct ToggleBoolV2 {
    trigger: PortId,
    default: PortId,
    next: PortId,
    out: PortId,
    the_bool: bool,
}

pub fn toggle_bool_v2(b: &mut Builder) -> Box<dyn Op> {
    let trigger = b.in_trigger("trigger");
    b.in_trigger("reset");
    Box::new(ToggleBoolV2 { trigger, default: b.in_bool("Default", false), next: b.out_trigger("Next"), out: b.out_number("result"), the_bool: false })
}

impl ToggleBoolV2 {
    fn output(&mut self, e: &mut Engine) {
        // outBoolNum: 0/1
        e.set_num(self.out, if self.the_bool { 1.0 } else { 0.0 });
        e.trigger(self.next);
    }
}

impl Op for ToggleBoolV2 {
    fn values_set(&mut self, e: &mut Engine) {
        self.the_bool = e.bool(self.default);
        self.output(e);
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        self.the_bool = if p == self.trigger { !self.the_bool } else { e.bool(self.default) };
        self.output(e);
    }
}

// Ops.Boolean.IfFalseThen ------------------------------------------------------------------------

struct IfFalseThen {
    exe: PortId,
    boolean: BoolIn,
    then: PortId,
    otherwise: PortId,
}

pub fn if_false_then(b: &mut Builder) -> Box<dyn Op> {
    Box::new(IfFalseThen { exe: b.in_trigger("Exe"), boolean: BoolIn::new(b, "Boolean", false), then: b.out_trigger("then"), otherwise: b.out_trigger("else") })
}

impl IfFalseThen {
    fn exec(&mut self, e: &mut Engine) {
        if !e.bool(self.boolean.port) {
            e.trigger(self.then);
        } else {
            e.trigger(self.otherwise);
        }
    }
}

impl Op for IfFalseThen {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        if self.boolean.changed(e) && !e.is_linked(self.exe) {
            self.exec(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.exec(e);
    }
}

// Ops.Boolean.TriggerOnChangeBoolean -------------------------------------------------------------

struct TriggerOnChangeBoolean {
    val: BoolIn,
    out_true: PortId,
    out_false: PortId,
}

pub fn trigger_on_change_boolean(b: &mut Builder) -> Box<dyn Op> {
    Box::new(TriggerOnChangeBoolean { val: BoolIn::new(b, "Value", false), out_true: b.out_trigger("True"), out_false: b.out_trigger("False") })
}

impl Op for TriggerOnChangeBoolean {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        if !self.val.changed(e) {
            return;
        }
        if e.bool(self.val.port) {
            e.trigger(self.out_true);
        } else {
            e.trigger(self.out_false);
        }
    }
}

// Ops.Boolean.TriggerChangedTrue / TriggerChangedFalse -------------------------------------------

struct TriggerChanged {
    val: PortId,
    next: PortId,
    old: bool,
    /// true: fire on false -> true, false: fire on true -> false
    rising: bool,
}

fn trigger_changed(b: &mut Builder, rising: bool) -> Box<dyn Op> {
    Box::new(TriggerChanged { val: b.in_bool("Value", false), next: b.out_trigger("Next"), old: false, rising })
}

pub fn trigger_changed_true(b: &mut Builder) -> Box<dyn Op> {
    trigger_changed(b, true)
}

pub fn trigger_changed_false(b: &mut Builder) -> Box<dyn Op> {
    trigger_changed(b, false)
}

impl Op for TriggerChanged {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let new = e.bool(self.val);
        // Both JS ops toggle oldVal on every change event that is not the edge they wait for.
        if self.rising {
            if !self.old && new {
                self.old = true;
                e.trigger(self.next);
            } else {
                self.old = false;
            }
        } else if self.old && !new {
            self.old = false;
            e.trigger(self.next);
        } else {
            self.old = true;
        }
    }
}

// Ops.Boolean.IfTrueThen_v2 ----------------------------------------------------------------------

struct IfTrueThenV2 {
    boolean: PortId,
    then: PortId,
    otherwise: PortId,
}

pub fn if_true_then_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    Box::new(IfTrueThenV2 { boolean: b.in_bool("boolean", false), then: b.out_trigger("then"), otherwise: b.out_trigger("else") })
}

impl Op for IfTrueThenV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.bool(self.boolean) {
            e.trigger(self.then);
        } else {
            e.trigger(self.otherwise);
        }
    }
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

/// outBoolNum.set(b): b ? 1 : 0
pub(crate) fn bool_num(b: bool) -> f64 {
    if b { 1.0 } else { 0.0 }
}

// Ops.Boolean.And / Or: no exec in the constructor

struct BoolOp {
    ins: Vec<PortId>,
    out: PortId,
    and: bool,
}

impl Op for BoolOp {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = if self.and { self.ins.iter().all(|&p| e.bool(p)) } else { self.ins.iter().any(|&p| e.bool(p)) };
        e.set_num(self.out, bool_num(v));
    }
}

pub fn bool_and(b: &mut Builder) -> Box<dyn Op> {
    let ins = (1..=2).map(|i| b.in_bool(&format!("bool {i}"), false)).collect();
    Box::new(BoolOp { ins, out: b.out_number("result"), and: true })
}

pub fn bool_or(b: &mut Builder) -> Box<dyn Op> {
    let ins = (1..=10).map(|i| b.in_bool(&format!("bool {i}"), false)).collect();
    Box::new(BoolOp { ins, out: b.out_number("result"), and: false })
}

pub fn not(b: &mut Builder) -> Box<dyn Op> {
    // outBoolNum: booleans as 0/1; the input has changeAlways
    Box::new(MapNumber { input: b.in_bool("Boolean", false), out: b.out_number("Result"), f: |v| if v != 0.0 && !v.is_nan() { 0.0 } else { 1.0 } })
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Boolean.And_v2", and_v2);
    r.insert("Ops.Boolean.And", bool_and);
    r.insert("Ops.Boolean.BoolByTrigger", bool_by_trigger);
    r.insert("Ops.Boolean.BoolToNumber_v2", bool_to_number_v2);
    r.insert("Ops.Boolean.BoolToNumber", bool_to_number);
    r.insert("Ops.Boolean.BoolToString", bool_to_string);
    r.insert("Ops.Boolean.IfFalseThen_v2", if_false_then_v2);
    r.insert("Ops.Boolean.IfFalseThen", if_false_then);
    r.insert("Ops.Boolean.IfTrueThen_v2", if_true_then_v2);
    r.insert("Ops.Boolean.MonoFlop", mono_flop);
    r.insert("Ops.Boolean.Not", not);
    r.insert("Ops.Boolean.Or_v2", or_v2);
    r.insert("Ops.Boolean.Or", bool_or);
    r.insert("Ops.Boolean.OrNumber_v3", or_number_v3);
    r.insert("Ops.Boolean.OrNumber", or_number);
    r.insert("Ops.Boolean.ToggleBool_v2", toggle_bool_v2);
    r.insert("Ops.Boolean.ToggleBool", toggle_bool);
    r.insert("Ops.Boolean.ToggleBoolValue", toggle_bool_value);
    r.insert("Ops.Boolean.TriggerBoolean", trigger_boolean);
    r.insert("Ops.Boolean.TriggerChangedFalse", trigger_changed_false);
    r.insert("Ops.Boolean.TriggerChangedTrue", trigger_changed_true);
    r.insert("Ops.Boolean.TriggerOnChangeBoolean", trigger_on_change_boolean);
}
