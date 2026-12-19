use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines, no_pre};

pub static VIBRANCE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Vibrance",
    frag: shader!("ops/Ops.Gl.ImageCompose.Vibrance/att_vibrance.frag"),
    ports: &[P::Trigger("Render"), P::OutTrigger("Trigger"), P::Float("amount", 2.0)],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "amount")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};
