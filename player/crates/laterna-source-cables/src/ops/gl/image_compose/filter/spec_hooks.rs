//! Uniform setters and define hooks shared by the specs in this folder.

use crate::cgl::{Shader, UniformValue};
use crate::ops::gl::image_compose::effect::Ctx;

pub(super) fn f1(s: &mut Shader, name: &str, v: f64) {
    s.set_uniform(name, UniformValue::F1(v as f32));
}

pub(super) fn mask_source_defines(c: &Ctx, s: &mut Shader, tex: &str, source: &str, inv: &str) {
    s.toggle_define("HAS_MASK", c.linked(tex));
    let m = c.str(source);
    for (d, v) in [("MASK_SRC_R", "R"), ("MASK_SRC_G", "G"), ("MASK_SRC_B", "B"), ("MASK_SRC_A", "A"), ("MASK_SRC_LUM", "Lum")] {
        s.toggle_define(d, m == v);
    }
    s.toggle_define("MASK_INV", c.bool(inv));
}
