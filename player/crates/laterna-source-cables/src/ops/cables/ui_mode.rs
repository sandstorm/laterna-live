use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Cables.UIMode: not in the editor, no overlay, no remote viewer, not standalone
pub fn ui_mode(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[ON("UI", 0.0), ON("Overlay Mode", 0.0), ON("Remote Viewer", 0.0), ON("Is Standalone", 0.0), ON("Canvas Mode", 0.0), ON("Patch Field Visible", 0.0)], true, |c, ev| {
        if ev == Ev::Init {
            c.set_bool(0, false);
            c.set_bool(1, false);
            c.set_bool(2, false);
            c.set_bool(3, false);
            c.setv(4, Value::None);
        }
    })
}
