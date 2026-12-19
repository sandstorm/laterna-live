//! Ops.Html.FullscreenMode

use crate::engine::{Builder, Op};
use super::no_logic::NoLogic;
use super::out_ports::out_bool_num;

pub fn fullscreen_mode(b: &mut Builder) -> Box<dyn Op> {
    // Requests need a user gesture in the browser; without one the state stays "not fullscreen".
    b.in_trigger("Request Fullscreen");
    b.in_trigger("Exit Fullscreen");
    b.in_string("Element", "Canvas");
    out_bool_num(b, "Is Fullscreen", false);
    out_bool_num(b, "Supported", true); // document.fullscreenEnabled
    Box::new(NoLogic)
}
