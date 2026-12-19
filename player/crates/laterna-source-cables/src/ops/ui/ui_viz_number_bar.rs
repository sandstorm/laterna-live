use crate::engine::{Builder, Op};
use super::viz_pass::VizPass;

pub fn ui_viz_number_bar(b: &mut Builder) -> Box<dyn Op> {
    Box::new(VizPass { input: b.in_float("Number", 0.0), out: b.out_number("Passthrough"), bool_num: false })
}
