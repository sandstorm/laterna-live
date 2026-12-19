use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::{free_timer, set_f};

pub static GRAIN: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.Grain",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.Grain/att_noise.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 0.24), P::Bool("Animated", true), P::Bool("Normalize", false), P::Texture("Multiply"), P::OutTrigger("Next"),
        P::Float("Mean", 0.0), P::Float("Variance", 0.5), P::Float("Speed", 5.0),
    ],
    uniforms: &[U::F("amount", "Amount"), U::Computed("time"), U::F("variance", "Variance"), U::F("mean", "Mean"), U::Tex("tex", 0), U::Tex("texMul", 1)],
    textures: &[(1, "Multiply")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("HAS_MULMASK", c.texture("Multiply"));
        s.toggle_define("NORMALIZE", c.bool("Normalize"));
    },
    pre: |c, s| {
        set_f(s, "time", if c.bool("Animated") { free_timer(c) * c.num("Speed") } else { 0.0 });
        true
    },
};
