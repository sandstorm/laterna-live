use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static ROTATE_TEXTURE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.RotateTexture_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.RotateTexture_v2/att_rotate.frag"),
    ports: &[P::Trigger("render"), P::Texture("Multiplier"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Rotate", 0.125), P::Bool("Crop", true), P::Bool("Clear", true), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Tex("multiplierTex", 1), U::F("amount", "Amount"), U::F("rotate", "Rotate")],
    textures: &[(1, "Multiplier")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("CLEAR", c.bool("Clear"));
        s.toggle_define("CROP_IMAGE", c.bool("Crop"));
        s.toggle_define("ROTATE_TEXTURE", c.linked("Multiplier"));
    },
    pre: no_pre,
};
