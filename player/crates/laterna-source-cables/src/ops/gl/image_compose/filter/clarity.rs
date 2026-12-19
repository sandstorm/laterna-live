use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines, no_pre};

pub static CLARITY: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Clarity",
    frag: shader!("ops/Ops.Gl.ImageCompose.Clarity/att_clarity.frag"),
    ports: &[P::Trigger("Render"), P::OutTrigger("Trigger"), P::Float("amount", 0.5)],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "amount")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};
