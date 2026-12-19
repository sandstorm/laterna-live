use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};
use super::spec_hooks::set_f;

pub static TRIANGLE_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.TriangleNoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.TriangleNoise_v2/att_trianglenoise.frag"),
    ports: &[P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Float("scale", 10.0), P::Float("angle", 0.0), P::Float("Add", 0.0), P::OutTrigger("Next")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("add", "Add"), U::F("scale", "scale"), U::F("angle", "angle"), U::Computed("ratio")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: no_defines,
    pre: |c, s| {
        set_f(s, "ratio", c.aspect as f64);
        true
    },
};
