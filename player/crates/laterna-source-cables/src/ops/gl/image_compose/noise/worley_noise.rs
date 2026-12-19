use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::{aspect, offset_defines, set_f};

pub static WORLEY_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.WorleyNoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.WorleyNoise_v2/att_worleynoise.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::Float("Scale", 6.0),
        P::Str("Harmonics", "1"), P::Bool("Invert", true), P::Float("RangeA", 0.4), P::Float("RangeB", 0.5), P::Bool("Tileable", false), P::OutTrigger("trigger"),
        P::Texture("Amount Map"), P::Str("Source Strength Map", "R"), P::Bool("Invert Strength Map", false),
        P::Texture("Offset"), P::Float("Offset Multiply", 1.0), P::Str("Offset X", "None"), P::Str("Offset Y", "None"), P::Str("Offset Z", "R"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("texOffsetZ", 1), U::Tex("texMask", 2), U::F("z", "Z"), U::F("x", "X"), U::F("y", "Y"), U::F("scale", "Scale"), U::Computed("aspect"), U::Computed("harmonics"),
        U::F("amount", "Amount"), U::F("rangeA", "RangeA"), U::F("rangeB", "RangeB"),
    ],
    textures: &[(1, "Offset"), (2, "Amount Map")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("DO_INVERT", c.bool("Invert"));
        s.toggle_define("DO_TILEABLE", c.bool("Tileable"));
        s.toggle_define("HAS_TEX_OFFSETMAP", c.linked("Offset"));
        s.toggle_define("HAS_TEX_MASK", c.linked("Amount Map"));
        offset_defines(c, s);
        s.toggle_define("HAS_MASK", c.linked("Amount Map"));
        let src = c.str("Source Strength Map");
        for n in ["R", "G", "B", "A", "Lum"] {
            s.toggle_define(&format!("MASK_SRC_{}", n.to_uppercase()), src == n);
        }
        s.toggle_define("MASK_INV", c.bool("Invert Strength Map"));
    },
    pre: |c, s| {
        // new CGL.Uniform(shader, "f", "harmonics", inHarmonics): the string value coerced to a float
        set_f(s, "harmonics", c.str("Harmonics").parse::<f64>().unwrap_or(0.0));
        aspect(c, s)
    },
};
