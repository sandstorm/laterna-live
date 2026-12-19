//! Physically based rendering: Ops.Gl.Pbr.PbrEnvironmentLight (image based lighting from an RGBE
//! equirectangular map: BRDF LUT, diffuse irradiance and pre-filtered specular cubemaps, made once when
//! the inputs change) and the PBR materials.
//!
//! WebGL zero-fills new textures and renderbuffers (depth: 1.0); native GL leaves them undefined. The
//! environment passes draw into fresh targets without clearing (with cables' default blending on), so
//! every face is cleared to (0, 0, 0, 0) / depth 1 before it is drawn.

mod cubemap_framebuffer;
mod pbr_environment_light;
mod pbr_material;

use crate::ops::Registry;
use pbr_environment_light::pbr_environment_light;
use pbr_material::{pbr_material, pbr_material_v2, pbr_material_v3};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Pbr.PbrEnvironmentLight", pbr_environment_light);
    r.insert("Ops.Gl.Pbr.PbrMaterial_v2", pbr_material_v2);
    r.insert("Ops.Gl.Pbr.PbrMaterial_v3", pbr_material_v3);
    r.insert("Ops.Gl.Pbr.PbrMaterial", pbr_material);
}
