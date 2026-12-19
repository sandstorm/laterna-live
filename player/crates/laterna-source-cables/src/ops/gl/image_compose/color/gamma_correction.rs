use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines, no_pre};

pub static GAMMA_CORRECTION_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.GammaCorrection_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.GammaCorrection_v2/att_gamma.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Multiply texture", 1.0), P::Float("Gamma correction", 2.2), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("multiplyAmount", "Multiply texture"), U::F("gammaAmount", "Gamma correction")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: no_pre,
};
