//! Math.PI and Float32Array stores, for the Ops.Math.* geometry ops.


/// Float32Array store
pub fn r32(x: f64) -> f64 {
    x as f32 as f64
}

pub(super) const PI: f64 = std::f64::consts::PI;

/// vec3.normalize on a Float32Array
pub(super) fn normalize32(v: [f64; 3]) -> [f64; 3] {
    let v = v.map(r32);
    let mut len = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if len > 0.0 {
        len = 1.0 / len.sqrt();
    }
    v.map(|x| r32(x * len))
}
