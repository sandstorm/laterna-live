use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines, no_pre};

pub static BULGE_PINCH: Spec = Spec {
    name: "bulgepinch",
    frag: shader!("ops/Ops.Gl.ImageCompose.BulgePinch/att_bulgepinch.frag"),
    ports: &[P::Trigger("render"), P::Float("Radius", 0.5), P::Float("Strength", 1.0), P::Float("Center X", 0.5), P::Float("Center Y", 0.5), P::OutTrigger("trigger")],
    uniforms: &[U::F("radius", "Radius"), U::F("strength", "Strength"), U::F("centerX", "Center X"), U::F("centerY", "Center Y"), U::Tex("tex", 0)],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};
