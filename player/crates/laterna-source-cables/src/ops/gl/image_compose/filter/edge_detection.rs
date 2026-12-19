use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};

pub static EDGE_DETECTION_V4: Spec = Spec {
    name: "Ops.Gl.ImageCompose.EdgeDetection_v4",
    frag: shader!("ops/Ops.Gl.ImageCompose.EdgeDetection_v4/att_edgedetect.frag"),
    ports: &[P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Strength", 4.0), P::Float("Width", 0.1), P::Float("Mul Color", 0.0), P::OutTrigger("Trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("strength", "Strength"), U::F("width", "Width"), U::Computed("texWidth"), U::Computed("texHeight"), U::F("mulColor", "Mul Color")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("texWidth", UniformValue::F1(c.src.width as f32));
        s.set_uniform("texHeight", UniformValue::F1(c.src.height as f32));
        true
    },
};
