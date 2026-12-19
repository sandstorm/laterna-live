//! Ops.Ui.*: editor helpers (comments, areas, visualizers) and routing ops; nothing is drawn, inputs pass through.

mod route_array;
mod route_trigger;
mod ui_only;
mod ui_route_object;
mod ui_viz_array_table;
mod ui_viz_bool;
mod ui_viz_graph;
mod ui_viz_logger;
mod ui_viz_number;
mod ui_viz_number_bar;
mod ui_viz_texture;
mod ui_viz_trigger;
mod viz_pass;

use crate::ops::Registry;
use route_array::route_array;
use route_trigger::route_trigger;
use ui_only::{ui_area, ui_comment_v2};
use ui_route_object::ui_route_object;
use ui_viz_array_table::ui_viz_array_table_v2;
use ui_viz_bool::ui_viz_bool;
use ui_viz_graph::ui_viz_graph;
use ui_viz_logger::ui_viz_logger;
use ui_viz_number::ui_viz_number;
use ui_viz_number_bar::ui_viz_number_bar;
use ui_viz_texture::ui_viz_texture;
use ui_viz_trigger::ui_viz_trigger;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Ui.Area", ui_area);
    r.insert("Ops.Ui.Comment_v2", ui_comment_v2);
    r.insert("Ops.Ui.Routing.RouteArray", route_array);
    r.insert("Ops.Ui.Routing.RouteObject", ui_route_object);
    r.insert("Ops.Ui.Routing.RouteTrigger", route_trigger);
    r.insert("Ops.Ui.VizArrayTable_v2", ui_viz_array_table_v2);
    r.insert("Ops.Ui.VizBool", ui_viz_bool);
    r.insert("Ops.Ui.VizGraph", ui_viz_graph);
    r.insert("Ops.Ui.VizLogger", ui_viz_logger);
    r.insert("Ops.Ui.VizNumber", ui_viz_number);
    r.insert("Ops.Ui.VizNumberBar", ui_viz_number_bar);
    r.insert("Ops.Ui.VizTexture", ui_viz_texture);
    r.insert("Ops.Ui.VizTrigger", ui_viz_trigger);
}
