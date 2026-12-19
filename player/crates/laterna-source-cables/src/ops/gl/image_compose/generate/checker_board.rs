use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::aspect_pre;

pub static CHECKER_BOARD_V2: Spec = Spec {
    name: "checkerboard",
    frag: shader!("ops/Ops.Gl.ImageCompose.CheckerBoard_v2/att_checkerboard.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Bool("Square", true),
        P::Float("Num X", 10.0), P::Float("Num Y", 10.0), P::Float("Rotate", 0.0), P::Bool("Centered", true), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::F("numX", "Num X"), U::F("numY", "Num Y"), U::Computed("aspect"), U::F("rotate", "Rotate"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("CENTER", c.bool("Centered"));
        s.toggle_define("SQUARE", c.bool("Square"));
    },
    pre: aspect_pre,
};
