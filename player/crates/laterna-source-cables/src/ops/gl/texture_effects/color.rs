//! Ops.Gl.TextureEffects.Color (old blend lib, uniforms declared by the shader)

use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static COLOR_V1: Spec = Spec {
    name: "textureeffect color",
    frag: shader!("legacy/Ops.Gl.TextureEffects.Color/color.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Texture("Mask"), P::Bool("Mask Invert", false), P::Random("r"), P::Random("g"), P::Random("b"), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Tex("mask", 1), U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::F("amount", "Amount")],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("MASK", c.texture("Mask"));
        s.toggle_define("INVERTMASK", c.bool("Mask Invert"));
    },
    pre: no_pre,
};
