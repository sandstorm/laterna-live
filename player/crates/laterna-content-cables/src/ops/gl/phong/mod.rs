//! Ops.Gl.Phong.*: lights and the materials that read them. Light ops push their light onto
//! cgl.tempData.lightStack (`Cgl::light_stack`) while their children run; materials read the stack when they are
//! triggered and rebuild their shader when the number of lights changes.

pub(crate) mod lights;
pub(crate) mod materials;

use crate::ops::Registry;

pub(crate) fn register(r: &mut Registry) {
    lights::register(r);
    materials::register(r);
}
