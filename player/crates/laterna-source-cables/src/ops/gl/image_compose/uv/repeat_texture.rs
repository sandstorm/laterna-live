use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static REPEAT_TEXTURE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.RepeatTexture_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.RepeatTexture_v2/att_repeat.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("x", 3.0), P::Float("y", 3.0), P::OutTrigger("trigger"), P::Bool("Clear", true), P::Texture("Multiply")],
    uniforms: &[U::Tex("tex", 0), U::Tex("mulTex", 2), U::F("amount", "Amount"), U::F("amountX", "x"), U::F("amountY", "y")],
    textures: &[(2, "Multiply")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        // updateDefines is not called at construction, only when Clear or Multiply change:
        // with the default Clear=true and no Multiply link CLEAR stays undefined.
        s.toggle_define("CLEAR", c.bool("Clear") && c.linked("Multiply"));
        s.toggle_define("HAS_MASK", c.texture("Multiply"));
    },
    pre: no_pre,
};
