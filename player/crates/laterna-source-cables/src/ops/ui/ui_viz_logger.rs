use crate::engine::{Builder, Op};

/// Ops.Ui.VizLogger: an editor-only log view, no outputs
struct VizLogger;

pub fn ui_viz_logger(b: &mut Builder) -> Box<dyn Op> {
    b.in_string("String", "");
    b.in_float("Number", 0.0);
    b.in_object("Object");
    b.in_trigger("Clear");
    Box::new(VizLogger)
}

impl Op for VizLogger {}
