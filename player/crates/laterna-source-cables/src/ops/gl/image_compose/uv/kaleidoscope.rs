use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};

pub static KALEIDOSCOPE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Kaleidoscope_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Kaleidoscope_v2/att_kaleidoscope.frag"),
    ports: &[P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Sides", 10.0), P::Float("Angle", 0.0), P::Float("Slide X", 0.0), P::Float("Slide Y", 0.0), P::Float("Center X", 0.5), P::Float("Center Y", 0.5), P::Bool("Aspect Ratio", true), P::OutTrigger("Next")],
    uniforms: &[U::F("sides", "Sides"), U::F("angle", "Angle"), U::F("slidex", "Slide X"), U::F("slidey", "Slide Y"), U::F("centerX", "Center X"), U::F("centerY", "Center Y"), U::F("amount", "Amount"), U::Computed("aspect"), U::Tex("tex", 0)],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("aspect", UniformValue::F1(if c.bool("Aspect Ratio") { c.aspect } else { 1.0 }));
        true
    },
};
