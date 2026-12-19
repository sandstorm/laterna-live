use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines, no_pre};

pub static FLIP: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Flip",
    frag: shader!("ops/Ops.Gl.ImageCompose.Flip/att_flip.frag"),
    ports: &[P::Trigger("render"), P::Bool("X", false), P::Bool("Y", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("x", "X"), U::F("y", "Y")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};
