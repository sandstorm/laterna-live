use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::{aspect, set_f};

pub static POLKA_DOT_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.PolkaDotNoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.PolkaDotNoise_v2/att_polkadotnoise.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Bool("Square Look", false), P::Float("Threshold", 0.25), P::Float("Radius Low", 0.0), P::Float("Radius High", 1.0),
        P::Float("Scale", 14.0), P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::OutTrigger("Next"),
    ],
    uniforms: &[
        U::F("amount", "Amount"), U::Computed("time"), U::Tex("tex", 0), U::F("radius_low", "Radius Low"), U::F("radius_high", "Radius High"), U::F("X", "X"), U::F("Y", "Y"), U::F("Z", "Z"),
        U::F("scale", "Scale"), U::Computed("aspect"), U::F("threshhold", "Threshold"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| s.toggle_define("BOX", c.bool("Square Look")),
    pre: |c, s| {
        set_f(s, "time", 1.0);
        aspect(c, s)
    },
};
