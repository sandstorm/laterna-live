//! Uniform setters and define hooks shared by the specs in this folder.

use crate::cgl::{Shader, UniformValue};

pub(super) fn f1(s: &mut Shader, name: &str, v: f64) {
    s.set_uniform(name, UniformValue::F1(v as f32));
}
