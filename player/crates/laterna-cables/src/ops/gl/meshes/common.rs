//! Helpers shared by the mesh ops.

use crate::cgl::{Geometry, Mesh};
use crate::engine::Engine;

pub(crate) fn rebuild_mesh(e: &mut Engine, mesh: &mut Option<Mesh>, g: &Geometry) {
    // cables: `if (!mesh) mesh = createMesh(geom); else mesh.setGeom(geom)`
    let existed = mesh.is_some();
    if let Some(mut m) = mesh.take() {
        m.dispose(&e.cgl.gl);
    }
    if !g.vertices.is_empty() {
        *mesh = Some(if existed { Mesh::with_geom(&e.cgl.gl, g) } else { Mesh::new(&e.cgl.gl, g) });
        e.cgl.state.vao = 0; // Mesh::new leaves no VAO bound
    }
}

pub(crate) const GL3_LINES: u32 = 0x0001;

pub(crate) fn rebuild_mesh_allow_empty(e: &mut Engine, mesh: &mut Option<Mesh>, g: &Geometry) {
    // cables: `if (!mesh) mesh = new CGL.Mesh(..); else mesh.setGeom(geom)`
    let existed = mesh.is_some();
    if let Some(mut m) = mesh.take() {
        m.dispose(&e.cgl.gl);
    }
    *mesh = Some(if existed { Mesh::with_geom(&e.cgl.gl, g) } else { Mesh::new(&e.cgl.gl, g) });
    e.cgl.state.vao = 0;
}
