//! Ops.Gl.Phong.PhongMaterial_* and LambertMaterial*.

mod lambert_material;
mod phong_material;
mod phong_shader;

use crate::ops::Registry;
use lambert_material::{lambert_material, lambert_material_v2};
use phong_material::{phong_material_v6, phong_material_v7};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Phong.LambertMaterial_v2", lambert_material_v2);
    r.insert("Ops.Gl.Phong.LambertMaterial", lambert_material);
    r.insert("Ops.Gl.Phong.PhongMaterial_v6", phong_material_v6);
    r.insert("Ops.Gl.Phong.PhongMaterial_v7", phong_material_v7);
}
