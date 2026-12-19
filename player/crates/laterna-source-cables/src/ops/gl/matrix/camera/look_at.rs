//! mat4.lookAt as gl-matrix computes it.

use crate::glm::Mat4;
use crate::glm;

pub(super) const EPSILON: f64 = 0.000001;

pub(super) type V3 = [f64; 3];

/// mat4.lookAt (gl-matrix)
pub(crate) fn look_at(eye: V3, center: V3, up: V3) -> Mat4 {
    let [ex, ey, ez] = eye;
    let [ux, uy, uz] = up;
    let [cx, cy, cz] = center;
    if (ex - cx).abs() < EPSILON && (ey - cy).abs() < EPSILON && (ez - cz).abs() < EPSILON {
        return glm::identity();
    }
    let (mut z0, mut z1, mut z2) = (ex - cx, ey - cy, ez - cz);
    let len = 1.0 / (z0 * z0 + z1 * z1 + z2 * z2).sqrt();
    z0 *= len;
    z1 *= len;
    z2 *= len;
    let (mut x0, mut x1, mut x2) = (uy * z2 - uz * z1, uz * z0 - ux * z2, ux * z1 - uy * z0);
    let len = (x0 * x0 + x1 * x1 + x2 * x2).sqrt();
    if len == 0.0 {
        (x0, x1, x2) = (0.0, 0.0, 0.0);
    } else {
        let l = 1.0 / len;
        (x0, x1, x2) = (x0 * l, x1 * l, x2 * l);
    }
    let (mut y0, mut y1, mut y2) = (z1 * x2 - z2 * x1, z2 * x0 - z0 * x2, z0 * x1 - z1 * x0);
    let len = (y0 * y0 + y1 * y1 + y2 * y2).sqrt();
    if len == 0.0 {
        (y0, y1, y2) = (0.0, 0.0, 0.0);
    } else {
        let l = 1.0 / len;
        (y0, y1, y2) = (y0 * l, y1 * l, y2 * l);
    }
    [
        x0, y0, z0, 0.0, x1, y1, z1, 0.0, x2, y2, z2, 0.0,
        -(x0 * ex + x1 * ey + x2 * ez), -(y0 * ex + y1 * ey + y2 * ez), -(z0 * ex + z1 * ey + z2 * ez), 1.0,
    ]
    .map(|v| v as f32)
}
