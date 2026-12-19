use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};
use super::spec_hooks::f1;

pub static SHARPEN: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Sharpen",
    frag: shader!("ops/Ops.Gl.ImageCompose.Sharpen/att_sharpen.frag"),
    ports: &[P::Trigger("Render"), P::OutTrigger("Trigger"), P::Float("amount", 0.5)],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "amount"), U::Computed("pX"), U::Computed("pY")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: |c, s| {
        f1(s, "pX", 1.0 / c.src.width as f64);
        f1(s, "pY", 1.0 / c.src.height as f64);
        true
    },
};
