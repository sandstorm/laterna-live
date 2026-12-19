//! Ops.Gl.Shader.PointMaterial (v1 ... _v6).

mod point_material;
mod point_material_v2;
mod point_material_v4;
mod point_material_v6;
mod shader_state;

use crate::ops::Registry;
use point_material::point_material_v1;
use point_material_v2::point_material_v2;
use point_material_v4::{point_material_v3, point_material_v4};
use point_material_v6::point_material_v6;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Shader.PointMaterial_v2", point_material_v2);
    r.insert("Ops.Gl.Shader.PointMaterial_v3", point_material_v3);
    r.insert("Ops.Gl.Shader.PointMaterial_v4", point_material_v4);
    r.insert("Ops.Gl.Shader.PointMaterial_v6", point_material_v6);
    r.insert("Ops.Gl.Shader.PointMaterial", point_material_v1);
}
