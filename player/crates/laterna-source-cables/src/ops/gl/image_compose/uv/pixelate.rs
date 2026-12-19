use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static PIXELATE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Pixelate_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Pixelate_v2/att_pixelate.frag"),
    ports: &[P::Trigger("render"), P::Texture("Multiplier"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("width", 100.0), P::Float("height", 100.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Tex("multiplierTex", 1), U::F("amount", "Amount"), U::F("amountX", "width"), U::F("amountY", "height")],
    textures: &[(1, "Multiplier")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| s.toggle_define("PIXELATE_TEXTURE", c.linked("Multiplier")),
    pre: no_pre,
};
