use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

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
