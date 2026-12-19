use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

// Ops.Gl.TextureEffects.Kaleidoscope (v1): Kaleidoscope_v2 without "Aspect Ratio"; inline shader
pub static KALEIDOSCOPE_V1: Spec = Spec {
    name: "",
    frag: shader!("legacy/Ops.Gl.TextureEffects.Kaleidoscope/kaleidoscope.frag"),
    ports: &[P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Sides", 10.0), P::Float("Angle", 0.0), P::Float("Slide X", 0.0), P::Float("Slide Y", 0.0), P::Float("Center X", 0.5), P::Float("Center Y", 0.5), P::OutTrigger("Next")],
    uniforms: &[U::F("sides", "Sides"), U::F("angle", "Angle"), U::F("slidex", "Slide X"), U::F("slidey", "Slide Y"), U::F("centerX", "Center X"), U::F("centerY", "Center Y"), U::F("amount", "Amount"), U::Tex("tex", 0)],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |_, _| {},
    pre: no_pre,
};
