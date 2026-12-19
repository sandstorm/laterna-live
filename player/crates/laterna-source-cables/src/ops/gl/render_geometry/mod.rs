//! Ops.Gl.RenderGeometry* and Ops.Gl.MeshInstancer_*: draw geometry objects, once or instanced.

mod instancing;
mod mesh_instancer;
mod mesh_instancer_v2;
mod render_geometry;

use crate::ops::Registry;
use mesh_instancer::mesh_instancer_v4;
use mesh_instancer_v2::mesh_instancer_v2;
use render_geometry::{render_geometry, render_geometry_v2};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.MeshInstancer_v2", mesh_instancer_v2);
    r.insert("Ops.Gl.MeshInstancer_v4", mesh_instancer_v4);
    r.insert("Ops.Gl.RenderGeometry_v2", render_geometry_v2);
    r.insert("Ops.Gl.RenderGeometry", render_geometry);
}
