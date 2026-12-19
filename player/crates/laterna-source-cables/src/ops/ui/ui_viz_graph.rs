use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;

/// Ops.Ui.VizGraph: draws its inputs in the editor only
pub fn ui_viz_graph(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("Number 1", 0.0), F("Number 2", 0.0), F("Number 3", 0.0), F("Number 4", 0.0), F("Number 5", 0.0), F("Number 6", 0.0), F("Number 7", 0.0), F("Number 8", 0.0), B("Fill Graph", true), T("Reset")];
    func(b, &ports, false, |_, _| {})
}
