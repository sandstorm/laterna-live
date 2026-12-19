use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use super::bool_in::BoolIn;

/// Ops.Boolean.IfFalseThen_v2
pub fn if_false_then_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Exe"), B("Boolean", false), OT("then"), OT("else")], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let v = c.b(1);
            c.trig(if v { 3 } else { 2 });
        }
    })
}

// Ops.Boolean.IfFalseThen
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
