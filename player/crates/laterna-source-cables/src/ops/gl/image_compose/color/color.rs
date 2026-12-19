use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static COLOR_V2: Spec = Spec {
    name: "textureeffect color",
    frag: shader!("ops/Ops.Gl.ImageCompose.Color_v2/att_color.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Texture("Mask"), P::Bool("Mask Invert", false), P::Random("r"), P::Random("g"), P::Random("b"), P::Float("A", 1.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Tex("mask", 1), U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::F("a", "A"), U::F("amount", "Amount")],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("MASK", c.linked("Mask"));
        s.toggle_define("INVERTMASK", c.bool("Mask Invert"));
    },
    pre: no_pre,
};
