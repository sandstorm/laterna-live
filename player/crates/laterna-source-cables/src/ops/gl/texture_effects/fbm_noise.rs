use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U};

// Ops.Gl.TextureEffects.Noise.FBMNoise (old op, exports only): FBMNoise_v2 without the alpha mask
pub static FBM_NOISE_V1: Spec = Spec {
    name: "",
    frag: shader!("legacy/Ops.Gl.TextureEffects.Noise.FBMNoise/fbmnoise.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("r", 1.0), P::Float("g", 1.0), P::Float("b", 1.0), P::OutTrigger("trigger"),
        P::Float("scale", 2.0), P::Float("anim", 0.0), P::Float("scrollX", 9.0), P::Float("scrollY", 0.0), P::Float("repeat", 1.0), P::Float("aspect", 1.0),
        P::Bool("Layer 1", true), P::Bool("Layer 2", true), P::Bool("Layer 3", true), P::Bool("Layer 4", true), P::Bool("Tileable", false),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("scale", "scale"), U::F("anim", "anim"), U::F("scrollX", "scrollX"), U::F("scrollY", "scrollY"), U::F("repeat", "repeat"), U::Computed("aspect"),
        U::Bool("layer1", "Layer 1"), U::Bool("layer2", "Layer 2"), U::Bool("layer3", "Layer 3"), U::Bool("layer4", "Layer 4"), U::F3("color", ["r", "g", "b"]), U::F("amount", "Amount"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| s.toggle_define("DO_TILEABLE", c.bool("Tileable")),
    pre: |c, s| {
        s.set_uniform("aspect", UniformValue::F1(c.src.width as f32 / c.src.height as f32));
        true
    },
};
