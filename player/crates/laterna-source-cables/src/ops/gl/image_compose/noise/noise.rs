use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::{free_timer, set_f};

pub static NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.Noise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.Noise_v2/att_noise.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Float("Threshold", 0.0), P::Bool("Animated", true), P::Bool("RGB", false),
        P::Bool("Normalize", false), P::Texture("Multiply"), P::OutTrigger("Next"),
    ],
    uniforms: &[U::F("amount", "Amount"), U::Computed("time"), U::F("thresh", "Threshold"), U::Tex("tex", 0), U::Tex("texMul", 1)],
    textures: &[(1, "Multiply")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("HAS_MULMASK", c.texture("Multiply"));
        s.toggle_define("RGB", c.bool("RGB"));
        s.toggle_define("NORMALIZE", c.bool("Normalize"));
    },
    pre: |c, s| {
        // freeTimer.get() / 1000 % 100
        set_f(s, "time", if c.bool("Animated") { free_timer(c) / 1000.0 % 100.0 } else { 0.0 });
        true
    },
};
