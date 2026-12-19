//! Ops.Gl.Geometry.* and Ops.Graphics.Geometry.*: geometry objects. Geometry travels between ops as
//! `Value::Obj(Rc<cgl::Geometry>)` (CGL.Geometry); the helpers here read it from ports.

mod geometry_ports;
mod geometry_unindex;
mod scale_geometry;
mod transform_geometry;

pub(crate) use geometry_ports::{array, drop_mesh, geometry, new_mesh};

use crate::ops::Registry;
use geometry_unindex::geometry_unindex;
use scale_geometry::scale_geometry;
use transform_geometry::{transform_geometry_v1, transform_geometry_v2};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Geometry.GeometryUnIndex", geometry_unindex);
    r.insert("Ops.Graphics.Geometry.GeometryUnIndex", geometry_unindex);
    r.insert("Ops.Graphics.Geometry.ScaleGeometry", scale_geometry);
    r.insert("Ops.Graphics.Geometry.TransformGeometry_v2", transform_geometry_v2);
    r.insert("Ops.Graphics.Geometry.TransformGeometry", transform_geometry_v1);
}
