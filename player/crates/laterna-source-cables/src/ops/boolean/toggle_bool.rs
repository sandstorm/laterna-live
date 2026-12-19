//! Ops.Boolean.ToggleBool

use crate::engine::{Builder, Engine, Op, PortId, Value};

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

// Ops.Boolean.ToggleBool_v2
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
