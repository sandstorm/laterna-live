//! Ops.Gl.Shader.MatCapMaterial (old name MatCapMaterialNew) and MatCapMaterial_v3.

mod default_matcap;
mod matcap_material;
mod matcap_material_v3;

use crate::ops::Registry;
use matcap_material::matcap_material;
use matcap_material_v3::matcap_material_v3;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Shader.MatCapMaterial_v3", matcap_material_v3);
    r.insert("Ops.Gl.Shader.MatCapMaterial", matcap_material);
    r.insert("Ops.Gl.Shader.MatCapMaterialNew", matcap_material);
}
