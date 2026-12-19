//! Ops.Number.SwitchNumberOnTrigger

use crate::engine::{Builder, Engine, Op, PortId, Value};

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
