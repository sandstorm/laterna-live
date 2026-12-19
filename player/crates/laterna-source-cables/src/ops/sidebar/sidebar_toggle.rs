use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Sidebar.Toggle_v3: Value follows Input (Toggled fires on every change); no sidebar UI
pub fn sidebar_toggle_v3(b: &mut Builder) -> Box<dyn Op> {
    let ports = [O("link"), S("Text", "Toggle"), B("Input", true), T("Set Default"), B("Default", true), B("Grey Out", false), B("Visible", true), OO("childs"), ON("Value", 1.0), OT("Toggled")];
    func(b, &ports, false, |c, ev| match ev {
        Ev::Change(2) => {
            let v = c.b(2);
            c.set_bool(8, v);
            c.trig(9);
        }
        Ev::Trigger(3) => {
            let v = c.b(2);
            c.set_bool(4, v);
            c.set_bool(8, v);
            c.trig(9);
        }
        _ => {}
    })
}
