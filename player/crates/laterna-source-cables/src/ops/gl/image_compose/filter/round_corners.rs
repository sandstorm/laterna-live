use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};
use super::spec_hooks::f1;

pub static ROUND_CORNERS: Spec = Spec {
    name: "Ops.Gl.ImageCompose.RoundCorners",
    frag: shader!("ops/Ops.Gl.ImageCompose.RoundCorners/att_roundcorners.frag"),
    ports: &[P::Trigger("render"), P::Float("radius", 0.25), P::Float("r", 0.0), P::Float("g", 0.0), P::Float("b", 0.0), P::Float("a", 1.0), P::OutTrigger("next")],
    uniforms: &[U::Tex("tex", 0), U::F("radius", "radius"), U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::F("a", "a"), U::Computed("width"), U::Computed("height")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: |c, s| {
        f1(s, "width", c.src.width as f64);
        f1(s, "height", c.src.height as f64);
        true
    },
};
