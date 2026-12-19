//! Ops.Gl.Phong.PointLight_v5, DirectionalLight_v5, SpotLight_v5, AmbientLight_v4 and ResetLights.
//!
//! Shadows are not rendered: the "Cast Shadow" ports and their settings exist with the cables
//! defaults, but a light with Cast Shadow on behaves like one with it off (no shadow pass, the
//! "Shadow Map" / "Cubemap" outputs stay empty).

mod ambient_light;
mod cgl_light;
mod directional_light;
mod point_light;
mod reset_lights;
mod spot_light;

use crate::ops::Registry;
use ambient_light::ambient_light_v4;
use directional_light::directional_light_v5;
use point_light::point_light_v5;
use reset_lights::reset_lights;
use spot_light::spot_light_v5;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Phong.AmbientLight_v4", ambient_light_v4);
    r.insert("Ops.Gl.Phong.DirectionalLight_v5", directional_light_v5);
    r.insert("Ops.Gl.Phong.PointLight_v5", point_light_v5);
    r.insert("Ops.Gl.Phong.ResetLights", reset_lights);
    r.insert("Ops.Gl.Phong.SpotLight_v5", spot_light_v5);
}
