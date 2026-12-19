//! Cameras and projections: Camera, LookatCamera, OrbitControls (Ops.Gl.Matrix.* and Ops.Graphics.OrbitControls_v3),
//! Perspective, Orthogonal_v2. The native player has no pointer input, so the orbit controls show their initial
//! view: the matrix math (initial radius / axis, smoothing, rot y limits) is ported 1:1.

mod camera;
mod look_at;
mod lookat_camera;
mod orbit;
mod orbit_controls;
mod orbit_controls_v1;
mod orthogonal;
mod perspective;

pub(crate) use look_at::look_at;

use crate::ops::Registry;
use camera::{camera, camera_v2};
use lookat_camera::lookat_camera;
use orbit_controls::orbit_controls_v3;
use orbit_controls_v1::orbit_controls_v1;
use orthogonal::orthogonal_v2;
use perspective::perspective;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Matrix.Camera_v2", camera_v2);
    r.insert("Ops.Gl.Matrix.Camera", camera);
    r.insert("Ops.Gl.Matrix.LookatCamera", lookat_camera);
    r.insert("Ops.Gl.Matrix.OrbitControls", orbit_controls_v1);
    r.insert("Ops.Gl.Orthogonal_v2", orthogonal_v2);
    r.insert("Ops.Gl.Perspective", perspective);
    r.insert("Ops.Graphics.OrbitControls_v3", orbit_controls_v3);
}
