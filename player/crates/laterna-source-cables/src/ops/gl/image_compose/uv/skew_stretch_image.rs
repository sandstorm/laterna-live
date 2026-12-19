use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static SKEW_STRETCH_IMAGE_V2: Spec = Spec {
    name: "skewstrechimage",
    frag: shader!("ops/Ops.Gl.ImageCompose.SkewStretchImage_v2/att_invert.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Bool("Clamp", true), P::OutTrigger("trigger"), P::Float("Stretch Top", 1.0), P::Float("Stretch Bottom", 1.0), P::Float("Stretch Left", 1.0), P::Float("Stretch Right", 1.0)],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("stretchTopX", "Stretch Top"), U::F("stretchBotX", "Stretch Bottom"), U::F("stretchLeft", "Stretch Left"), U::F("stretchRight", "Stretch Right")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| s.toggle_define("CLAMP", c.bool("Clamp")),
    pre: no_pre,
};
