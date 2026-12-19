use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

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
