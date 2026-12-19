//! Ops.Devices.Mouse.MouseButtons

use crate::engine::{Builder, Op};
use crate::ops::html::{NoLogic, out_bool_num};

pub fn mouse_buttons(b: &mut Builder) -> Box<dyn Op> {
    b.out_trigger("Click Left");
    b.out_trigger("Click Right");
    b.out_trigger("Double Click");
    out_bool_num(b, "Button pressed Left", false);
    out_bool_num(b, "Button pressed Middle", false);
    out_bool_num(b, "Button pressed Right", false);
    for side in ["Left", "Middle", "Right"] {
        b.out_trigger(&format!("Mouse Down {}", side));
    }
    for side in ["Left", "Middle", "Right"] {
        b.out_trigger(&format!("Mouse Up {}", side));
    }
    b.in_string("Area", "Canvas");
    b.in_bool("Active", true);
    Box::new(NoLogic)
}
