use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::{aspect, offset_defines, set_f};

pub static SIMPLEX_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.SimplexNoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.SimplexNoise_v2/att_simplexnoise.frag"),
    ports: &[
        P::Trigger("render"), P::Texture("Mask"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Float("smoothness", 1.0), P::Str("Harmonics", "1"), P::Float("scale", 7.0),
        P::OutTrigger("trigger"), P::Float("x", 0.0), P::Float("y", 0.0), P::Float("time", 0.0), P::Texture("Offset"), P::Float("Offset Multiply", 1.0), P::Str("Offset X", "None"),
        P::Str("Offset Y", "None"), P::Str("Offset Z", "R"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("texOffsetZ", 1), U::Tex("texMask", 2), U::F("amount", "Amount"), U::F("smoothness", "smoothness"), U::F("scale", "scale"), U::F("x", "x"), U::F("y", "y"),
        U::Computed("aspect"), U::F("time", "time"), U::F("offMul", "Offset Multiply"), U::Computed("harmonics"),
    ],
    textures: &[(1, "Offset"), (2, "Mask")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("HAS_TEX_OFFSETMAP", c.texture("Offset"));
        s.toggle_define("HAS_TEX_MASK", c.texture("Mask"));
        offset_defines(c, s);
    },
    pre: |c, s| {
        // the uniform starts at 0 and only follows Harmonics once the port changes from "1"
        let h = c.str("Harmonics");
        set_f(s, "harmonics", if h == "1" { 0.0 } else { h.parse::<f64>().unwrap_or(f64::NAN) });
        aspect(c, s)
    },
};
