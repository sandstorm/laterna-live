use crate::engine::{Builder, Op};
use super::viz_pass::VizPass;

pub fn ui_viz_bool(b: &mut Builder) -> Box<dyn Op> {
    Box::new(VizPass { input: b.in_bool("Boolean", false), out: b.out_number("Bool"), bool_num: true })
}
