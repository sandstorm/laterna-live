use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines, no_pre};

pub static GLITCH_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.GlitchNoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.GlitchNoise_v2/att_glitchnoise.frag"),
    ports: &[
        P::Trigger("render"), P::Float("Amount", 1.0), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Seed", 0.0), P::Float("frequency", 1.0),
        P::Float("strength", 8.0), P::Float("Block size small x", 24.0), P::Float("Block size small y", 9.0), P::Float("Block size large x", 8.0),
        P::Float("Block size large y", 4.0), P::Float("Scroll X", 0.0), P::Float("Scroll Y", 0.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::F("time", "Seed"), U::F("frequency", "frequency"), U::F("strength", "strength"),
        U::F("blockSizeA", "Block size small x"), U::F("blockSizeB", "Block size small y"), U::F("blockSizeC", "Block size large x"),
        U::F("blockSizeD", "Block size large y"), U::F("scrollX", "Scroll X"), U::F("scrollY", "Scroll Y"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: no_defines,
    pre: no_pre,
};

// Ops.Gl.TextureEffects.Noise.GlitchNoise / Ops.Gl.ImageCompose.Noise.GlitchNoise (v1): identical
// code and shader. Unlike _v2: Seed defaults to 0.5, no alpha mask port, old blend library.
pub static GLITCH_NOISE_V1: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.GlitchNoise",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.GlitchNoise/att_glitchnoise.frag"),
    ports: &[
        P::Trigger("render"), P::Float("Amount", 1.0), P::Blend("Blend Mode"), P::Float("Seed", 0.5), P::Float("frequency", 1.0),
        P::Float("strength", 8.0), P::Float("Block size small x", 24.0), P::Float("Block size small y", 9.0), P::Float("Block size large x", 8.0),
        P::Float("Block size large y", 4.0), P::Float("Scroll X", 0.0), P::Float("Scroll Y", 0.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::F("time", "Seed"), U::F("frequency", "frequency"), U::F("strength", "strength"),
        U::F("blockSizeA", "Block size small x"), U::F("blockSizeB", "Block size small y"), U::F("blockSizeC", "Block size large x"),
        U::F("blockSizeD", "Block size large y"), U::F("scrollX", "Scroll X"), U::F("scrollY", "Scroll Y"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |_, _| {},
    pre: no_pre,
};
