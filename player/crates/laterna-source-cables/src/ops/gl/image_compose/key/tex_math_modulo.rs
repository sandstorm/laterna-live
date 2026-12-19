use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static TEX_MATH_MODULO: Spec = Spec {
    name: "texmodulo",
    frag: shader!("ops/Ops.Gl.ImageCompose.TexMathModulo/att_invert.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Bool("Mask Invert", false), P::Texture("Mask"), P::Float("Amount", 1.0), P::Float("modulo", 1.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("modulo", "modulo"), U::Tex("texMask", 1)],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("USE_MASK", c.linked("Mask"));
        s.toggle_define("MASK_INVERT", c.bool("Mask Invert"));
    },
    pre: no_pre,
};
