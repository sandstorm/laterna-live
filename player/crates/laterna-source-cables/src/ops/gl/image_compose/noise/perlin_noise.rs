use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::{harmonics, offset_map_defines};

pub static PERLIN_NOISE_V2: Spec = Spec {
    name: "perlinnoise",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.PerlinNoise_v2/att_perlinnoise3d.frag"),
    ports: &[
        P::Trigger("render"), P::Texture("Mask"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Str("Color", "Mono"),
        P::Float("Scale", 8.0), P::Float("Multiply", 1.0), P::Str("Value", "0-1"), P::Str("Harmonics", "1"),
        P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::OutTrigger("trigger"),
        P::Texture("Offset"), P::Float("Offset Multiply", 1.0), P::Str("Offset X", "None"), P::Str("Offset Y", "None"), P::Str("Offset Z", "R"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("texOffsetZ", 1), U::Tex("texMask", 2), U::F("z", "Z"), U::F("x", "X"), U::F("y", "Y"), U::F("scale", "Scale"),
        U::F("amount", "Amount"), U::F("rangeMul", "Multiply"), U::F("offMul", "Offset Multiply"), U::Computed("aspect"), U::Computed("harmonics"),
    ],
    textures: &[(1, "Offset"), (2, "Mask")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        let m = c.str("Color");
        s.toggle_define("NO_CHANNEL_R", m == "G" || m == "B");
        s.toggle_define("NO_CHANNEL_G", m == "R" || m == "B");
        s.toggle_define("NO_CHANNEL_B", m == "R" || m == "G");
        offset_map_defines(c, s);
        s.toggle_define("RANGE_MIN1", c.str("Value") == "-1-1");
        s.toggle_define("RGB", m == "RGB");
        s.toggle_define("HARMONICS", harmonics(c) > 1.0);
    },
    pre: |c, s| {
        s.set_uniform("aspect", UniformValue::F1(c.aspect));
        s.set_uniform("harmonics", UniformValue::F1(harmonics(c)));
        true
    },
};
