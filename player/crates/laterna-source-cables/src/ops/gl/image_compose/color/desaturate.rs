use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static DESATURATE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Desaturate",
    frag: shader!("ops/Ops.Gl.ImageCompose.Desaturate/att_desaturate.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Float("amount", 1.0), P::Texture("Mask"), P::Bool("Invert Mask", false)],
    uniforms: &[U::Tex("tex", 0), U::Tex("mask", 1), U::F("amount", "amount")],
    textures: &[(1, "Mask")],
    blend: None,
    defines: |c, s| {
        s.toggle_define("INVERTMASK", c.bool("Invert Mask"));
        s.toggle_define("MASK", c.texture("Mask"));
    },
    pre: no_pre,
};
