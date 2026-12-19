use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static NORMALIZE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Math.Normalize",
    frag: shader!("ops/Ops.Gl.ImageCompose.Math.Normalize/att_rgbmul.frag"),
    ports: &[P::Trigger("Render"), P::Float("Fade", 1.0), P::Float("Size", 1.0), P::Bool("Safe", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("fade", "Fade"), U::F("mul", "Size")],
    textures: &[],
    blend: None,
    defines: |c, s| s.toggle_define("SAFE", c.bool("Safe")),
    pre: no_pre,
};
