use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static SCALE_TEXTURE_V3: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ScaleTexture_v3",
    frag: shader!("ops/Ops.Gl.ImageCompose.ScaleTexture_v3/att_scale.frag"),
    ports: &[
        P::Trigger("render"), P::Texture("Multiplier"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Scale X", 1.5), P::Float("Scale Y", 1.5),
        P::Float("offset X", 0.0), P::Float("offset Y", 0.0), P::Float("center X", 0.5), P::Float("center Y", 0.5), P::Bool("Clear", true), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("multiplierTex", 1), U::F("amount", "Amount"), U::F("uScaleX", "Scale X"), U::F("uScaleY", "Scale Y"),
        U::F("centerX", "center X"), U::F("centerY", "center Y"), U::F("offsetX", "offset X"), U::F("offsetY", "offset Y"),
    ],
    textures: &[(1, "Multiplier")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("MASK_SCALE", c.linked("Multiplier"));
        s.toggle_define("CLEAR", c.bool("Clear"));
    },
    pre: no_pre,
};
