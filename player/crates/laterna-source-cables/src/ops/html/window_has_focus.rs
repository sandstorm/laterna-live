//! Ops.Html.WindowHasFocus: the reference page has focus and a visible tab

use crate::engine::{Builder, Op};
use super::no_logic::NoLogic;

pub fn window_has_focus(b: &mut Builder) -> Box<dyn Op> {
    let focus = b.out_number("has focus");
    b.e.set_num(focus, 1.0);
    let visible = b.out_number("Tab Visible");
    b.e.set_num(visible, 1.0);
    Box::new(NoLogic)
}
