//! Vector helpers of the OrbitControls ops (Float32Array maths as gl-matrix does it).

use crate::glm::{DEG2RAD, Mat4};
use super::look_at::{EPSILON, V3};

pub(super) const RAD2DEG: f64 = 180.0 / std::f64::consts::PI;

/// vec3 in a Float32Array
pub(super) fn f32v(v: V3) -> V3 {
    v.map(|x| x as f32 as f64)
}

/// mat4.rotate(out, a, rad, axis) (gl-matrix)
pub(super) fn rotate(a: &Mat4, rad: f64, axis: V3) -> Mat4 {
    let [mut x, mut y, mut z] = axis;
    let len = (x * x + y * y + z * z).sqrt();
    if len < EPSILON {
        return *a;
    }
    let l = 1.0 / len;
    x *= l;
    y *= l;
    z *= l;
    let (s, c) = (rad.sin(), rad.cos());
    let t = 1.0 - c;
    let a: [f64; 16] = a.map(|v| v as f64);
    let b = [
        [x * x * t + c, y * x * t + z * s, z * x * t - y * s],
        [x * y * t - z * s, y * y * t + c, z * y * t + x * s],
        [x * z * t + y * s, y * z * t - x * s, z * z * t + c],
    ];
    let mut o = a;
    for (col, bc) in b.iter().enumerate() {
        for row in 0..4 {
            o[col * 4 + row] = a[row] * bc[0] + a[4 + row] * bc[1] + a[8 + row] * bc[2];
        }
    }
    o.map(|v| v as f32)
}

pub(super) fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// vec3 of the camera on its circle: angle perc * 180 degrees, `r` away from the center
pub(super) fn circle(perc: f64, r: f64) -> V3 {
    let deg = 360.0 * perc / 2.0 * DEG2RAD;
    f32v([deg.cos() * r, deg.sin() * r, 0.0])
}
