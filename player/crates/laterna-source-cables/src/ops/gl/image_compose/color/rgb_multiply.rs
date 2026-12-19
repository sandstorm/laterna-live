use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines, no_pre};

pub static RGB_MULTIPLY: Spec = Spec {
    name: "Ops.Gl.ImageCompose.RgbMultiply",
    frag: shader!("ops/Ops.Gl.ImageCompose.RgbMultiply/att_rgbmul.frag"),
    ports: &[P::Trigger("render"), P::Float("r", 1.0), P::Float("g", 1.0), P::Float("b", 1.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("r", "r"), U::F("g", "g"), U::F("b", "b")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};
