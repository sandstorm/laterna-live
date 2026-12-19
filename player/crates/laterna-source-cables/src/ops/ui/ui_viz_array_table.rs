use crate::engine::{Builder, Op};
use super::viz_pass::VizPass;

pub fn ui_viz_array_table_v2(b: &mut Builder) -> Box<dyn Op> {
    let input = b.in_array("Array");
    b.in_float("Stride", 0.0);
    b.in_float("Scroll", 0.0);
    Box::new(VizPass { input, out: b.out_array("Passthrough Array"), bool_num: false })
}
