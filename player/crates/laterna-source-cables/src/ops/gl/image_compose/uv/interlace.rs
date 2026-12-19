use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static INTERLACE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Interlace",
    frag: shader!("ops/Ops.Gl.ImageCompose.Interlace/att_interlace.frag"),
    ports: &[
        P::Trigger("render"), P::Float("amount", 0.5), P::Float("Lumi Scale", 0.9), P::Bool("X or Y", false), P::Float("Line Size", 4.0), P::Float("Displacement", 0.0),
        P::Float("Add", 0.02), P::Float("scroll", 0.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "amount"), U::F("lum", "Lumi Scale"), U::F("lineSize", "Line Size"), U::F("add", "Add"), U::F("displace", "Displacement"), U::F("scroll", "scroll")],
    textures: &[],
    blend: None,
    defines: |c, s| s.toggle_define("DIRECTION", c.bool("X or Y")),
    pre: no_pre,
};
