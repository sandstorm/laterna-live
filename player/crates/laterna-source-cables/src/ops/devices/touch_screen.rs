//! Ops.Devices.TouchScreen

use crate::engine::{Builder, Op, Value};
use crate::ops::html::NoLogic;

pub fn touch_screen(b: &mut Builder) -> Box<dyn Op> {
    b.in_bool("Disable Scaling", true);
    b.in_bool("Disable Scroll", true);
    b.in_bool("HDPI Coordinates", false);
    b.in_bool("Active", true);
    let touched = b.out_number("Touched");
    b.e.ports[touched].value = Value::Bool(false); // op.outNumber("Touched", false)
    b.out_number("Fingers");
    for f in ["Finger 1", "Finger 2"] {
        b.out_number(&format!("{} X", f));
        b.out_number(&format!("{} Y", f));
        b.out_number(&format!("{} Force", f));
    }
    b.in_string("Area", "Canvas");
    b.out_array("Events");
    b.in_bool("Normalize Coordinates", false);
    b.in_bool("Flip Y", false);
    b.out_trigger("Touch Start");
    b.out_trigger("Touch End");
    Box::new(NoLogic)
}
