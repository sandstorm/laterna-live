use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};
use super::spec_hooks::f1;

pub static MIRROR: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Mirror",
    frag: shader!("ops/Ops.Gl.ImageCompose.Mirror/att_mirror.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Str("axis", "X"), P::Float("width", 0.5), P::Float("offset", 0.0), P::Bool("flip", false)],
    uniforms: &[U::Tex("tex", 0), U::Computed("axis"), U::F("width", "width"), U::F("offset", "offset"), U::F("flip", "flip")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: |c, s| {
        // axis.onChange: only "X"/"Y" change the uniform; anything else keeps the last value
        match c.str("axis").as_str() {
            "X" => f1(s, "axis", 0.0),
            "Y" => f1(s, "axis", 1.0),
            _ => {}
        }
        true
    },
};
