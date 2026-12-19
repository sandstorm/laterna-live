//! Ops.Html.ScrollPosition

use crate::engine::{Builder, Op};
use super::no_logic::NoLogic;

pub fn scroll_position(b: &mut Builder) -> Box<dyn Op> {
    // the canvas page does not scroll: pageXOffset / pageYOffset are 0
    b.out_number("left");
    b.out_number("top");
    Box::new(NoLogic)
}
