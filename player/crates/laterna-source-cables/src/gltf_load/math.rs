//! Number and matrix helpers with JavaScript / gl-matrix semantics (Math.max, mat4.fromQuat, quat.slerp).

use crate::glm::Mat4;

/// Math.max / Math.min (NaN wins; +0 > -0)
pub(super) fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { b } else { a }
    } else {
        a.max(b)
    }
}

pub(super) fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}

/// vec3.transformMat4 on a plain array (f64)
pub(super) fn transform_mat4(a: [f64; 3], m: &Mat4) -> [f64; 3] {
    let m = m.map(|x| x as f64);
    let (x, y, z) = (a[0], a[1], a[2]);
    let mut w = m[3] * x + m[7] * y + m[11] * z + m[15];
    if w == 0.0 || w.is_nan() {
        w = 1.0;
    }
    [(m[0] * x + m[4] * y + m[8] * z + m[12]) / w, (m[1] * x + m[5] * y + m[9] * z + m[13]) / w, (m[2] * x + m[6] * y + m[10] * z + m[14]) / w]
}

/// mat4.fromQuat
pub fn from_quat(q: [f32; 4]) -> Mat4 {
    let [x, y, z, w] = q.map(|v| v as f64);
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, yx, yy) = (x * x2, y * x2, y * y2);
    let (zx, zy, zz) = (z * x2, z * y2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    [
        1.0 - yy - zz, yx + wz, zx - wy, 0.0,
        yx - wz, 1.0 - xx - zz, zy + wx, 0.0,
        zx + wy, zy - wx, 1.0 - xx - yy, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ]
    .map(|v| v as f32)
}

/// Anim.slerpQuaternion(time, q, x, y, z, w): slerp between the keys around `time` of the x anim
/// (perc not clamped: before the first key it extrapolates)
pub(super) fn slerp_quaternion(time: f64, anims: &[laterna_algo_keyframes::Anim]) -> [f32; 4] {
    if anims.len() < 4 || anims[0].keys().is_empty() {
        return [f32::NAN; 4];
    }
    let i1 = anims[0].key_index(time);
    let mut i2 = i1 + 1;
    if i2 >= anims[0].keys().len() {
        i2 = anims[0].keys().len() - 1;
    }
    let at = |anims: &[laterna_algo_keyframes::Anim], i: usize| [0, 1, 2, 3].map(|k| anims[k].keys().get(i).map_or(f64::NAN, |key| key.value) as f32);
    if i1 == i2 {
        return at(anims, i1);
    }
    let (t1, t2) = (anims[0].keys()[i1].time, anims[0].keys()[i2].time);
    let perc = (time - t1) / (t2 - t1);
    quat_slerp(at(anims, i1), at(anims, i2), perc)
}

/// gl-matrix quat.slerp (Float32Array in and out, math in doubles)
pub(super) fn quat_slerp(a: [f32; 4], b: [f32; 4], t: f64) -> [f32; 4] {
    let a = a.map(|v| v as f64);
    let mut b = b.map(|v| v as f64);
    let mut cosom = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if cosom < 0.0 {
        cosom = -cosom;
        b = b.map(|v| -v);
    }
    let (s0, s1) = if 1.0 - cosom > 0.000001 {
        let omega = cosom.acos();
        let sinom = omega.sin();
        (((1.0 - t) * omega).sin() / sinom, (t * omega).sin() / sinom)
    } else {
        (1.0 - t, t)
    };
    [0, 1, 2, 3].map(|k| (s0 * a[k] + s1 * b[k]) as f32)
}
