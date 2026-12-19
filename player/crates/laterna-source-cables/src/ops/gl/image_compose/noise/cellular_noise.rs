use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::{harmonics, offset_map_defines};

pub static CELLULAR_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.CellularNoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.CellularNoise_v2/att_cellularnoise3d.frag"),
    ports: &[
        P::Trigger("render"), P::Texture("Mask"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0),
        P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::Float("Scale", 5.0), P::Str("Harmonics", "1"), P::Bool("Tileable", false),
        P::OutTrigger("trigger"),
        P::Texture("Offset"), P::Float("Offset Multiply", 1.0), P::Str("Offset X", "None"), P::Str("Offset Y", "None"), P::Str("Offset Z", "R"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("texOffsetZ", 1), U::Tex("texMask", 2), U::F("amount", "Amount"), U::F("z", "Z"), U::F("x", "X"), U::F("y", "Y"),
        U::F("scale", "Scale"), U::F("offMul", "Offset Multiply"), U::Computed("aspect"), U::Computed("harmonics"),
    ],
    textures: &[(1, "Offset"), (2, "Mask")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("DO_TILEABLE", c.bool("Tileable"));
        offset_map_defines(c, s);
    },
    pre: |c, s| {
        s.set_uniform("aspect", UniformValue::F1(c.aspect));
        s.set_uniform("harmonics", UniformValue::F1(harmonics(c)));
        true
    },
};
