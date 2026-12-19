use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::set_f;

pub static PIXEL_NOISE_V3: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.PixelNoise_v3",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.PixelNoise_v3/att_pixelnoise2.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Bool("Loop", false), P::Bool("RGB", false), P::Float("Minimum value", 0.0), P::Float("Maximum value", 1.0),
        P::Float("Num X", 10.0), P::Float("Num Y", 10.0), P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::Float("Seed", 0.0), P::Bool("Centered", false), P::OutTrigger("Next"),
    ],
    uniforms: &[
        U::F("amount", "Amount"), U::Computed("time"), U::Tex("tex", 0), U::F("numX", "Num X"), U::F("numY", "Num Y"), U::F("addX", "X"), U::F("addY", "Y"), U::F("addZ", "Z"), U::F("seed2", "Seed"),
        U::F("minIn", "Minimum value"), U::F("maxIn", "Maximum value"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("LOOP", c.bool("Loop"));
        s.toggle_define("RGB", c.bool("RGB"));
        s.toggle_define("CENTER", c.bool("Centered"));
    },
    pre: |_, s| {
        set_f(s, "time", 1.0);
        true
    },
};
