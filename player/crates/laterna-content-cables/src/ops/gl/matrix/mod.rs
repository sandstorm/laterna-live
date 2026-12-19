//! Ops.Gl.Matrix.* and the matrix ops at Ops.Gl.* / Ops.Graphics.*.

pub(crate) mod camera;
pub(crate) mod transform;

use crate::ops::Registry;

pub(crate) fn register(r: &mut Registry) {
    camera::register(r);
    transform::register(r);
}
