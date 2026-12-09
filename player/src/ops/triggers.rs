//! Trigger-flow ops: repeat, count, gate, once, edge detection, if/else.

use crate::engine::{Builder, Engine, Op, PortId};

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
