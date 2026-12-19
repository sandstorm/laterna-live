//! Geometry objects on ports and the meshes the geometry ops build from them.

use std::rc::Rc;
use crate::cgl::{Geometry, Mesh};
use crate::engine::{Engine, PortId, Value};

/// A CGL.Geometry carried by a port, if any.
pub(crate) fn geometry(e: &Engine, p: PortId) -> Option<Rc<Geometry>> {
    match e.get(p) {
        Value::Obj(o) => o.clone().downcast::<Geometry>().ok(),
        _ => None,
    }
}

pub(crate) fn array(e: &Engine, p: PortId) -> Option<Rc<Vec<f64>>> {
    match e.get(p) {
        Value::Arr(a) => Some(a.clone()),
        _ => None,
    }
}

pub(crate) fn new_mesh(e: &mut Engine, g: &Geometry) -> Mesh {
    let m = Mesh::new(&e.cgl.gl, g);
    e.cgl.state.vao = 0; // Mesh::new leaves no VAO bound
    m
}

pub(crate) fn drop_mesh(e: &mut Engine, mesh: &mut Option<Mesh>) {
    if let Some(mut m) = mesh.take() {
        m.dispose(&e.cgl.gl);
    }
}
