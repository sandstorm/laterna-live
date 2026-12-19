//! Editor-only ops without logic: Ops.Ui.Area, Ops.Ui.Comment_v2.

use crate::engine::{Builder, Op};

struct UiOnly;

impl Op for UiOnly {}

pub fn ui_area(b: &mut Builder) -> Box<dyn Op> {
    b.in_string("Title", "");
    b.in_trigger("Delete");
    Box::new(UiOnly)
}

pub fn ui_comment_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_string("title", "New comment");
    b.in_string("text", "");
    Box::new(UiOnly)
}
