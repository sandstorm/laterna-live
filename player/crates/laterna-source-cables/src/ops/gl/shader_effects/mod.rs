//! Ops.Gl.ShaderEffects.*: shader modules that change the material of the meshes drawn below them.
//!
//! ExplodeDividedMesh (v1) adds its module straight to the current shader (shader.addModule) and keeps it there
//! until another shader comes along; _v2 uses CGL.ShaderModifier (a modified copy while children render).

mod color_area;
mod explode_divided_mesh;
mod fresnel_glow;
mod perlin_area_deform;
mod simple_modifier;
mod transform_texture_coordinates;
mod vertex_displacement_map;

use crate::ops::Registry;
use color_area::color_area_v5;
use explode_divided_mesh::{explode_divided_mesh, explode_divided_mesh_v2};
use fresnel_glow::fresnel_glow;
use perlin_area_deform::perlin_area_deform_v4;
use transform_texture_coordinates::transform_texture_coordinates;
use vertex_displacement_map::{vertex_displacement_map_v4, vertex_displacement_map_v5};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.ShaderEffects.ColorArea_v5", color_area_v5);
    r.insert("Ops.Gl.ShaderEffects.ExplodeDividedMesh_v2", explode_divided_mesh_v2);
    r.insert("Ops.Gl.ShaderEffects.ExplodeDividedMesh", explode_divided_mesh);
    r.insert("Ops.Gl.ShaderEffects.FresnelGlow", fresnel_glow);
    r.insert("Ops.Gl.ShaderEffects.PerlinAreaDeform_v4", perlin_area_deform_v4);
    r.insert("Ops.Gl.ShaderEffects.TransformTextureCoordinates", transform_texture_coordinates);
    r.insert("Ops.Gl.ShaderEffects.VertexDisplacementMap_v4", vertex_displacement_map_v4);
    r.insert("Ops.Gl.ShaderEffects.VertexDisplacementMap_v5", vertex_displacement_map_v5);
}
