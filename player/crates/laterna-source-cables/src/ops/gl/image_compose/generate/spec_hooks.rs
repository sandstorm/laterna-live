//! Uniform setters and define hooks shared by the specs in this folder.

use crate::cgl::{Shader, UniformValue};
use crate::ops::gl::image_compose::effect::Ctx;

pub(super) fn aspect_pre(c: &Ctx, s: &mut Shader) -> bool {
    s.set_uniform("aspect", UniformValue::F1(c.aspect));
    true
}

pub(super) fn f2(c: &Ctx, s: &mut Shader, name: &str, a: &str, b: &str) {
    s.set_uniform(name, UniformValue::F2([c.num(a) as f32, c.num(b) as f32]));
}
