//! Ops.Trigger.RouteTrigger

use std::rc::Rc;
use crate::engine::{Builder, Dir, Engine, Kind, Op, PortId, Value};
use crate::ops::array::util::StrArray;
use crate::ops::multiport::Multi;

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
