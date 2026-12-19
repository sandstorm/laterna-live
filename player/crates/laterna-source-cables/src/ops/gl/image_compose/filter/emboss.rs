use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::f1;

pub static EMBOSS: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Emboss",
    frag: shader!("ops/Ops.Gl.ImageCompose.Emboss/att_emboss.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Float("Strength", 4.0), P::Bool("Clear", true)],
    uniforms: &[U::Tex("tex", 0), U::F("strength", "Strength"), U::Computed("texSizeX"), U::Computed("texSizeY")],
    textures: &[],
    blend: None,
    defines: |c, s| s.toggle_define("CLEAR", c.bool("Clear")),
    pre: |c, s| {
        f1(s, "texSizeX", 1.0 / c.src.width as f64);
        f1(s, "texSizeY", 1.0 / c.src.height as f64);
        true
    },
};
