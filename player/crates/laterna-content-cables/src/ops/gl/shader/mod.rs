//! Ops.Gl.Shader.*: materials. Uniforms that cables binds to ports (`new CGL.Uniform(shader, "f", "x", port)`)
//! follow the port's change event, so they are updated in `changed`, not read when triggered.

pub(crate) mod basic_material;
pub(crate) mod custom_shader;
pub(crate) mod matcap_material;
pub(crate) mod point_material;
pub(crate) mod wireframe_material;

use crate::ops::Registry;

pub(crate) fn register(r: &mut Registry) {
    basic_material::register(r);
    custom_shader::register(r);
    matcap_material::register(r);
    point_material::register(r);
    wireframe_material::register(r);
}
