use crate::engine::{Builder, Op};
use super::ui_viz_number::VizNumber;

/// Ops.Ui.Routing.RouteObject: a reroute dot, passes the object (often a texture) through
pub fn ui_route_object(b: &mut Builder) -> Box<dyn Op> {
    Box::new(VizNumber { input: b.in_object("Array In"), out: b.out_object("Array Out") })
}
