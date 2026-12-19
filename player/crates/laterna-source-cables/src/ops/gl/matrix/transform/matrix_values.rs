//! Matrices as port values (arrays of 16 numbers) and vec3.transformMat4.

use std::rc::Rc;
use crate::engine::Value;
use crate::glm::Mat4;
use crate::glm;
use crate::ops::func::Cx;

/// vec3.transformMat4 into a Float32Array
pub(crate) fn transform_mat4(v: [f64; 3], m: &Mat4) -> [f64; 3] {
    let m = m.map(|x| x as f64);
    let mut w = m[3] * v[0] + m[7] * v[1] + m[11] * v[2] + m[15];
    if w == 0.0 || w.is_nan() {
        w = 1.0;
    }
    [0, 1, 2].map(|i| ((m[i] * v[0] + m[4 + i] * v[1] + m[8 + i] * v[2] + m[12 + i]) / w) as f32 as f64)
}

/// a matrix from an array port (missing entries are undefined: NaN)
pub(super) fn mat_of(c: &Cx, i: usize) -> Option<Mat4> {
    match c.v(i) {
        Value::Arr(a) => {
            let mut m = [f32::NAN; 16];
            for (k, v) in a.iter().take(16).enumerate() {
                m[k] = *v as f32;
            }
            Some(m)
        }
        _ => None,
    }
}

pub(super) fn mat_value(m: &Mat4) -> Value {
    Value::Arr(Rc::new(m.iter().map(|v| *v as f64).collect()))
}

pub(super) fn identity_value() -> Value {
    mat_value(&glm::identity())
}
