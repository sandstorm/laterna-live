//! Ops.Trigger.* (and Ops.Sequence): trigger flow: sequences, repeat, count, gate, once, delays, send/receive.

use crate::engine::{Builder, Dir, Engine, Kind, Op, OpId, PortId, Value};
use crate::ops::Registry;
use crate::ops::array::util::StrArray;
use crate::ops::boolean::BoolIn;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::round_half_up;
use crate::ops::multiport::Multi;
use std::rc::Rc;

// Ops.Trigger.Repeat_v2 --------------------------------------------------------------------------

struct RepeatV2 {
    num: PortId,
    dir: PortId,
    next: PortId,
    idx: PortId,
}

pub fn repeat_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Execute");
    Box::new(RepeatV2 {
        num: b.in_float("Repeats", 5.0),
        dir: b.in_string("Direction", "Forward"),
        next: b.out_trigger("Next"),
        idx: b.out_number("index"),
    })
}

impl Op for RepeatV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let max = e.num(self.num).floor();
        if e.get(self.dir).as_str() == "Forward" {
            let mut i = 0.0;
            while i < max {
                e.set_num(self.idx, i);
                e.trigger(self.next);
                i += 1.0;
            }
        } else {
            let mut i = max - 1.0;
            while i > -1.0 {
                e.set_num(self.idx, i);
                e.trigger(self.next);
                i -= 1.0;
            }
        }
    }
}

// Ops.Trigger.TriggerCounter ---------------------------------------------------------------------

struct TriggerCounter {
    exe: PortId,
    trigger: PortId,
    num: PortId,
    n: f64,
}

pub fn trigger_counter(b: &mut Builder) -> Box<dyn Op> {
    Box::new(TriggerCounter { exe: b.in_trigger("exe"), trigger: { b.in_trigger("reset"); b.out_trigger("trigger") }, num: b.out_number("timesTriggered"), n: 0.0 })
}

impl TriggerCounter {
    fn reset(&mut self, e: &mut Engine) {
        self.n = 0.0;
        e.set_num(self.num, 0.0);
    }
}

impl Op for TriggerCounter {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exe {
            self.n += 1.0;
            e.set_num(self.num, self.n);
            e.trigger(self.trigger);
        } else {
            self.reset(e);
        }
    }
    fn patch_loaded(&mut self, e: &mut Engine) {
        self.reset(e); // op.onLoaded = doReset
    }
}

// Ops.Trigger.GateTrigger ------------------------------------------------------------------------

struct GateTrigger {
    pass: PortId,
    out: PortId,
}

pub fn gate_trigger(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Execute");
    Box::new(GateTrigger { pass: b.in_bool("Pass Through", true), out: b.out_trigger("Trigger out") })
}

impl Op for GateTrigger {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.bool(self.pass) {
            e.trigger(self.out);
        }
    }
}

// Ops.Trigger.TriggerOnce ------------------------------------------------------------------------

struct TriggerOnce {
    exe: PortId,
    next: PortId,
    out: PortId,
    triggered: bool,
}

pub fn trigger_once(b: &mut Builder) -> Box<dyn Op> {
    let exe = b.in_trigger("Exec");
    b.in_trigger("Reset");
    // outBoolNum: booleans are stored as 0/1
    Box::new(TriggerOnce { exe, next: b.out_trigger("Next"), out: b.out_number("Was Triggered"), triggered: false })
}

impl Op for TriggerOnce {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exe {
            if self.triggered {
                return;
            }
            self.triggered = true;
            e.trigger(self.next);
            e.set_num(self.out, 1.0);
        } else {
            self.triggered = false;
            e.set_num(self.out, 0.0);
        }
    }
}

// Ops.Trigger.TriggerSend ------------------------------------------------------------------------

struct TriggerSend {
    var_name: PortId,
    next: PortId,
}

pub fn trigger_send(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger");
    let next = b.out_trigger("Next");
    Box::new(TriggerSend { var_name: b.in_string("Named Trigger", ""), next })
}

impl Op for TriggerSend {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let name = e.get(self.var_name).as_str();
        e.named_trigger_ensure(&name);
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let name = e.get(self.var_name).as_str();
        if !e.fire_named_trigger(&name) {
            return; // "unknown trigger"
        }
        e.trigger(self.next);
    }
}

// Ops.Trigger.TriggerReceive ---------------------------------------------------------------------

struct TriggerReceive {
    op: OpId,
    next: PortId,
    var_name: PortId,
    old_name: Option<String>,
}

pub fn trigger_receive(b: &mut Builder) -> Box<dyn Op> {
    let next = b.out_trigger("Triggered");
    Box::new(TriggerReceive { op: b.op, next, var_name: b.in_string("Named Trigger", ""), old_name: None })
}

impl Op for TriggerReceive {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        // `if (oldName)`: an empty name is falsy
        if let Some(old) = self.old_name.take().filter(|s| !s.is_empty()) {
            e.named_trigger_remove(&old, self.op);
        }
        let name = e.get(self.var_name).as_str();
        e.named_trigger_add(&name, self.op);
        self.old_name = Some(name);
    }
    fn called(&mut self, e: &mut Engine, _args: &Value) {
        e.trigger(self.next);
    }
}

// Ops.Trigger.TriggerButton / Ops.Trigger.TriggerExtender ----------------------------------------

struct PassTrigger {
    next: PortId,
}

pub fn trigger_button(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger");
    Box::new(PassTrigger { next: b.out_trigger("Next") })
}

pub fn trigger_extender(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Execute");
    Box::new(PassTrigger { next: b.out_trigger("Next") })
}

impl Op for PassTrigger {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        e.trigger(self.next);
    }
}

// Ops.Trigger.TriggerString / Ops.Trigger.TriggerNumber ------------------------------------------

/// On trigger: copy `input` to the changeAlways output, then trigger next.
struct TriggerValue {
    input: PortId,
    next: PortId,
    out: PortId,
}

pub fn trigger_string(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger");
    let input = b.in_string("String", "");
    let next = b.out_trigger("Next");
    let out = b.out_string("Result");
    b.change_always(out);
    Box::new(TriggerValue { input, next, out })
}

pub fn trigger_number(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Set");
    let input = b.in_float("Number", 0.0);
    let next = b.out_trigger("Next");
    let out = b.out_number("Out Value");
    b.change_always(out);
    Box::new(TriggerValue { input, next, out })
}

impl Op for TriggerValue {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.get(self.input).clone();
        e.set(self.out, v);
        e.trigger(self.next);
    }
}

// Ops.Trigger.IfEqualsThen (legacy) --------------------------------------------------------------

struct IfEqualsThen {
    a: PortId,
    b: PortId,
    then: PortId,
    otherwise: PortId,
}

pub fn if_equals_then(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    Box::new(IfEqualsThen { a: b.in_float("Value 1", 0.0), b: b.in_float("Value 2", 0.0), then: b.out_trigger("then"), otherwise: b.out_trigger("else") })
}

impl Op for IfEqualsThen {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // loose ==: two strings compare textually, otherwise numerically
        let (a, b) = (e.get(self.a), e.get(self.b));
        let eq = match (a, b) {
            (Value::Str(x), Value::Str(y)) => x == y,
            _ => a.num() == b.num(),
        };
        let out = if eq { self.then } else { self.otherwise };
        e.trigger(out);
    }
}

// Ops.Trigger.TriggerOnChangeString / Ops.Value.TriggerOnChangeNumber (legacy) -------------------

/// inval.onChange: copy to the output, then trigger.
pub(crate) struct TriggerOnChange {
    pub(crate) input: PortId,
    pub(crate) next: PortId,
    pub(crate) out: PortId,
}

pub fn trigger_on_change_string(b: &mut Builder) -> Box<dyn Op> {
    let input = b.in_string("String", "");
    Box::new(TriggerOnChange { input, next: b.out_trigger("Changed"), out: b.out_string("Result") })
}

impl Op for TriggerOnChange {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.get(self.input).clone();
        e.set(self.out, v);
        e.trigger(self.next);
    }
}

// Ops.Trigger.DelayedTrigger ---------------------------------------------------------------------

struct DelayedTrigger {
    exe: PortId,
    delay: PortId,
    next: PortId,
    delaying: PortId,
    /// due time of the pending setTimeout (lastTimeout)
    due: Option<f64>,
}

pub fn delayed_trigger(b: &mut Builder) -> Box<dyn Op> {
    let exe = b.in_trigger("exe");
    let delay = b.in_float("delay", 1.0);
    b.in_trigger("Cancel");
    let next = b.out_trigger("next");
    let delaying = b.out_number("Delaying"); // outBoolNum
    b.before_frame();
    Box::new(DelayedTrigger { exe, delay, next, delaying, due: None })
}

impl Op for DelayedTrigger {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exe {
            e.set_num(self.delaying, 1.0);
            self.due = Some(e.timeout_due(e.num(self.delay)));
        } else {
            self.due = None;
            e.set_num(self.delaying, 0.0);
        }
    }
    fn before_frame(&mut self, e: &mut Engine, now: f64) {
        if let Some(due) = self.due.filter(|d| *d <= now) {
            self.due = None;
            let prev = e.timer_now.replace(due);
            e.set_num(self.delaying, 0.0);
            e.trigger(self.next);
            e.timer_now = prev;
        }
    }
}

// Ops.Trigger.TriggerIfIncreased -----------------------------------------------------------------

struct TriggerIfIncreased {
    value: PortId,
    trigger: PortId,
    last: f64,
}

pub fn trigger_if_increased(b: &mut Builder) -> Box<dyn Op> {
    Box::new(TriggerIfIncreased { value: b.in_float("Value", 0.0), trigger: b.out_trigger("Trigger"), last: -f64::MAX })
}

impl Op for TriggerIfIncreased {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.num(self.value);
        if v > self.last {
            e.trigger(self.trigger);
        }
        self.last = v;
    }
}

// Ops.Trigger.TriggerIfDecreased -----------------------------------------------------------------

struct TriggerIfDecreased {
    value: PortId,
    trigger: PortId,
    last: f64,
}

pub fn trigger_if_decreased(b: &mut Builder) -> Box<dyn Op> {
    Box::new(TriggerIfDecreased { value: b.in_float("Value", 0.0), trigger: b.out_trigger("Trigger"), last: -f64::MAX })
}

impl Op for TriggerIfDecreased {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.num(self.value);
        if v < self.last {
            e.trigger(self.trigger);
        }
        self.last = v;
    }
}

// Ops.Trigger.RouteTrigger -----------------------------------------------------------------------

struct RouteTrigger {
    exe: PortId,
    switch: PortId,
    next: PortId,
    value_out: PortId,
    outs: Vec<PortId>,
    default: PortId,
    highest: PortId,
}

pub fn route_trigger(b: &mut Builder) -> Box<dyn Op> {
    let exe = b.in_trigger("Execute");
    let switch = b.in_float("Switch Value", 0.0);
    let next = b.out_trigger("Next Trigger");
    let value_out = b.out_number("Switched Value");
    let outs = (0..24).map(|j| b.out_trigger(&format!("Trigger {j}"))).collect();
    let default = b.out_trigger("Default Trigger");
    let highest = b.out_number("Highest Index");
    Box::new(RouteTrigger { exe, switch, next, value_out, outs, default, highest })
}

impl RouteTrigger {
    /// countLinks: the highest linked trigger output
    fn count_links(&self, e: &mut Engine) {
        let n = self.outs.iter().enumerate().filter(|(_, p)| e.is_linked(**p)).map(|(i, _)| i).last().unwrap_or(0);
        e.set_num(self.highest, n as f64);
    }
}

impl Op for RouteTrigger {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p != self.exe {
            return;
        }
        let index = (e.num(self.switch) + 0.5).floor(); // Math.round
        if index >= 0.0 && index < self.outs.len() as f64 {
            e.set_num(self.value_out, index);
            e.trigger(self.outs[index as usize]);
        } else {
            e.set_num(self.value_out, -1.0);
            e.trigger(self.default);
        }
        e.trigger(self.next);
    }
    fn link_changed(&mut self, e: &mut Engine, _port: PortId) {
        self.count_links(e);
    }
}

// Ops.Trigger.Interval ---------------------------------------------------------------------------

/// A chain of setTimeouts (Engine::timeout_due): fires before the frame once due; the next timeout is
/// started inside the callback, so it counts from the due time.
struct Interval {
    interval: PortId,
    trigger: PortId,
    active: BoolIn,
    /// due time of the pending timeout (timeOutId != -1), on the browser clock
    due: Option<f64>,
}

pub fn interval(b: &mut Builder) -> Box<dyn Op> {
    // interval.set(1000) runs before interval.onChange is assigned
    let interval = b.in_float("interval", 1000.0);
    let trigger = b.out_trigger("trigger");
    let active = BoolIn::new(b, "Active", true);
    let mut op = Interval { interval, trigger, active, due: None };
    op.exec(b.e); // exec() at the end of the constructor
    b.before_frame();
    Box::new(op)
}

impl Interval {
    fn exec(&mut self, e: &mut Engine) {
        if !e.bool(self.active.port) || self.due.is_some() {
            return;
        }
        self.due = Some(e.timeout_due(e.num(self.interval) / 1000.0));
    }
}

impl Op for Interval {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.active.port {
            if !self.active.changed(e) {
                return;
            }
            self.due = None; // clearTimeout
            self.exec(e);
        } else if p == self.interval {
            self.exec(e);
        }
    }
    fn before_frame(&mut self, e: &mut Engine, now: f64) {
        while let Some(due) = self.due {
            if due > now {
                break;
            }
            self.due = None;
            let prev = e.timer_now.replace(due);
            e.trigger(self.trigger);
            self.exec(e);
            e.timer_now = prev;
        }
    }
}

// Ops.Trigger.TimedSequence ----------------------------------------------------------------------

struct TimedSequence {
    current: PortId,
    overwrite_time: PortId,
    trigger_always: PortId,
    current_key_time: PortId,
    out_current: PortId,
    triggers: Vec<PortId>,
}

pub fn timed_sequence(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    let current = b.in_float("current", 0.0);
    let overwrite_time = b.in_bool("overwriteTime", false);
    // ignoreInSubPatch only matters in the editor (op.patch.gui)
    b.in_bool("ignoreInSubPatch", false);
    let trigger_always = b.out_trigger("triggerAlways");
    // "Names" lists the titles of the linked ops (strings); array ports here carry numbers
    // only and nothing downstream renders them, so it stays empty
    let names = b.out_array("Names");
    b.e.set(names, Value::Arr(Rc::new(vec![])));
    let current_key_time = b.out_number("currentKeyTime");
    let out_current = b.out_number("Current");
    let triggers = (0..32).map(|i| b.out_trigger(&format!("trigger {}", i))).collect();
    Box::new(TimedSequence { current, overwrite_time, trigger_always, current_key_time, out_current, triggers })
}

impl Op for TimedSequence {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let out_index = round_half_up(e.num(self.current) - 0.5);
        if let Some(a) = e.animated.iter().find(|a| a.port == self.current) {
            let time = e.timer.time();
            // anim.getKey(time): the last key at or before `time` (the first one before all keys)
            let time_off = a.anim.keys().iter().take_while(|k| k.time <= time).last().or(a.anim.keys().first()).map(|k| k.time).unwrap_or(0.0);
            e.set_num(self.current_key_time, time - time_off);
            if e.bool(self.overwrite_time) {
                // timer.overwriteTime: seen by ops that read the timer while the triggers run
                // and by animated ports not read yet in this frame (see TimeLineOverwrite)
                e.timer.overwrite(Some(e.num(self.current_key_time)));
            }
        }
        if out_index >= 0.0 && out_index < self.triggers.len() as f64 {
            e.set_num(self.out_current, out_index);
            e.trigger(self.triggers[out_index as usize]);
        }
        e.timer.overwrite(None);
        e.trigger(self.trigger_always);
    }
}

/// Ops.Trigger.TriggerLimiter: passes a trigger at most every n ms (CABLES.now(): the patch clock in ms)
pub fn trigger_limiter(b: &mut Builder) -> Box<dyn Op> {
    let mut last = 0.0;
    func(b, &[T("In Trigger"), F("Milliseconds", 300.0), OT("Out Trigger"), ON("Progress", 0.0)], false, move |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let now = c.e.now * 1000.0;
        let ms = c.n(1);
        let prog = ((now - last) / ms).clamp(0.0, 1.0);
        c.set(3, if prog.is_nan() { 0.0 } else { prog });
        if now >= last + ms {
            last = now;
            c.trig(2);
        }
    })
}

/// Ops.Trigger.TriggerCounterLoop (kept as written, including the branch that does nothing)
pub fn trigger_counter_loop(b: &mut Builder) -> Box<dyn Op> {
    let mut n = f64::NAN;
    let mut init = true;
    func(b, &[T("trigger in"), T("reset"), OT("trigger out"), ON("current count", 0.0), F("Loop min", 0.0), F("Loop max", 4.0)], true, move |c, ev| {
        let (min_raw, lo, hi) = (c.n(4), c.n(4).floor(), c.n(5).floor());
        match ev {
            Ev::Init if init => {
                init = false;
                n = lo;
            }
            Ev::Trigger(0) => {
                if lo < hi {
                    if n < lo || n >= hi {
                        n = min_raw;
                    } else {
                        n += 1.0;
                    }
                } else if lo > hi {
                    if n < hi {
                        n = lo;
                    } else if n > lo {
                    } else if n <= hi {
                        n = lo;
                    } else {
                        n -= 1.0;
                    }
                }
                c.set(3, n);
                c.trig(2);
            }
            Ev::Trigger(1) => {
                n = if lo != hi { lo } else { 0.0 };
                c.set(3, n);
            }
            _ => {}
        }
    })
}

/// Ops.Trigger.TriggerOnChangeArray
pub fn trigger_on_change_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), OT("Changed"), OA("Result")], false, |c, ev| {
        if ev == Ev::Change(0) {
            let v = c.v(0);
            c.setv(2, v);
            c.trig(1);
        }
    })
}

/// Ops.Trigger.SetNumberOnTrigger (legacy; "Out Value" changeAlways)
pub fn set_number_on_trigger(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Set"), F("Number", 0.0), OT("Next"), ON("Out Value", 0.0)], true, |c, ev| match ev {
        Ev::Init => {
            let p = c.port(3);
            c.e.ports[p].change_always = true;
        }
        Ev::Trigger(0) => {
            let v = c.n(1);
            c.set(3, v);
            c.trig(2);
        }
        _ => {}
    })
}

/// Ops.Trigger.SwitchTrigger: passes "Trigger in <Trigger Index>" through
pub fn switch_trigger(b: &mut Builder) -> Box<dyn Op> {
    let names: Vec<&'static str> = (0..16).map(|i| &*Box::leak(format!("Trigger in {}", i).into_boxed_str())).collect();
    // creation order: index, "Trigger out", then the 16 inputs
    let mut ports = vec![F("Trigger Index", 0.0), OT("Trigger out")];
    ports.extend(names.iter().map(|n| T(n)));
    func(b, &ports, false, |c, ev| {
        if let Ev::Trigger(i) = ev {
            // Math.min(Math.max(inIndex.get(), 0), 15) (inInt: an integer)
            let index = c.n(0).max(0.0).min(15.0);
            if (i - 2) as f64 == index {
                c.trig(1);
            }
        }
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
struct RouteTriggerV2 {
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
    Box::new(RouteTriggerV2 { exe, switch, total, names, outs })
}

impl Op for RouteTriggerV2 {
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

// Ops.Trigger.Sequence ---------------------------------------------------------------------------

struct Sequence {
    triggers: Vec<PortId>,
}

pub fn sequence(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    b.in_trigger("Clean up connections");
    let mut triggers = vec![];
    for i in 0..16 {
        triggers.push(b.out_trigger(&format!("trigger {}", i)));
        if i < 15 {
            b.in_trigger(&format!("exe {}", i));
        }
    }
    Box::new(Sequence { triggers })
}

impl Op for Sequence {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if e.ports[p].name == "Clean up connections" {
            return;
        }
        for &t in &self.triggers {
            e.trigger(t);
        }
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Sequence", sequence);
    r.insert("Ops.Trigger.DelayedTrigger", delayed_trigger);
    r.insert("Ops.Trigger.GateTrigger", gate_trigger);
    r.insert("Ops.Trigger.IfEqualsThen", if_equals_then);
    r.insert("Ops.Trigger.Interval", interval);
    r.insert("Ops.Trigger.NumberByTriggerMultiPort_v2", number_by_trigger_multi_port_v2);
    r.insert("Ops.Trigger.Repeat_v2", repeat_v2);
    r.insert("Ops.Trigger.RouteTrigger_v2", route_trigger_v2);
    r.insert("Ops.Trigger.RouteTrigger", route_trigger);
    r.insert("Ops.Trigger.Sequence", sequence);
    r.insert("Ops.Trigger.SequenceMultiPort_v2", sequence_multi_port_v2);
    r.insert("Ops.Trigger.SetNumberOnTrigger", set_number_on_trigger);
    r.insert("Ops.Trigger.SwitchTrigger", switch_trigger);
    r.insert("Ops.Trigger.TimedSequence", timed_sequence);
    r.insert("Ops.Trigger.TriggerButton", trigger_button);
    r.insert("Ops.Trigger.TriggerCounter", trigger_counter);
    r.insert("Ops.Trigger.TriggerCounterLoop", trigger_counter_loop);
    r.insert("Ops.Trigger.TriggerExtender", trigger_extender);
    r.insert("Ops.Trigger.TriggerIfDecreased", trigger_if_decreased);
    r.insert("Ops.Trigger.TriggerIfIncreased", trigger_if_increased);
    r.insert("Ops.Trigger.TriggerLimiter", trigger_limiter);
    r.insert("Ops.Trigger.TriggerNumber", trigger_number);
    r.insert("Ops.Trigger.TriggerOnce", trigger_once);
    r.insert("Ops.Trigger.TriggerOnChangeArray", trigger_on_change_array);
    r.insert("Ops.Trigger.TriggerOnChangeString", trigger_on_change_string);
    r.insert("Ops.Trigger.TriggerReceive", trigger_receive);
    r.insert("Ops.Trigger.TriggerSend", trigger_send);
    r.insert("Ops.Trigger.TriggerString", trigger_string);
}
