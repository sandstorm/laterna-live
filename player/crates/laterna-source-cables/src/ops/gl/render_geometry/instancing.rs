//! Instancing helpers of the MeshInstancer ops: instance count, quaternion and normal rotations.

use crate::cgl::{Mesh, attribute_slot};
use crate::engine::Engine;
use crate::glm::Mat4;

/// arr[i] as JavaScript reads it: undefined (NaN in a Float32Array / arithmetic) past the end
pub(super) fn at(a: &[f64], i: usize) -> f64 {
    a.get(i).copied().unwrap_or(f64::NAN)
}

// Instancing
/// mesh.setNumInstances(n): instanceIndex attribute 0..n when the count changes
pub(super) fn set_num_instances(e: &mut Engine, mesh: &mut Mesh, n: f64) {
    let n = if n.is_nan() { 0 } else { n.max(0.0) as i32 };
    if mesh.instances != n {
        mesh.instances = n;
        let idx: Vec<f32> = (0..n).map(|i| i as f32).collect();
        mesh.set_instanced(&e.cgl.gl, attribute_slot("instanceIndex").unwrap(), &idx, 1);
        e.cgl.state.vao = 0;
    }
}

/// quat.normalize + mat4.fromQuat
pub(super) fn from_quat(q: [f64; 4]) -> Mat4 {
    let len = q.iter().map(|v| v * v).sum::<f64>();
    let l = if len > 0.0 { 1.0 / len.sqrt() } else { 0.0 };
    let [x, y, z, w] = q.map(|v| v * l);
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

/// Rotation for the "Normals" rotation type: the rotation taking +x to the normal
pub(super) fn normal_rotation(n: [f64; 3]) -> Mat4 {
    let up = [1.0, 0.0, 0.0];
    // vec3.cross + vec3.normalize into a Float32Array
    let c = [up[1] * n[2] - up[2] * n[1], up[2] * n[0] - up[0] * n[2], up[0] * n[1] - up[1] * n[0]].map(|v| v as f32 as f64);
    let len = c.iter().map(|v| v * v).sum::<f64>();
    let v = if len > 0.0 { c.map(|x| (x / len.sqrt()) as f32 as f64) } else { c };
    let angle = (up[0] * n[0] + up[1] * n[1] + up[2] * n[2]).acos();
    let s = (angle / 2.0).sin();
    let q = [s * v[0], s * v[1], s * v[2], (angle / 2.0).cos()].map(|x| x as f32 as f64);
    from_quat(q)
}
