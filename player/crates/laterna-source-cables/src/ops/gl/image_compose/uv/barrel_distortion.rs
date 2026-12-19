use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};

pub static BARREL_DISTORTION_V3: Spec = Spec {
    name: "Ops.Gl.ImageCompose.BarrelDistortion_v3",
    frag: shader!("ops/Ops.Gl.ImageCompose.BarrelDistortion_v3/att_barreldistort.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Intensity", 10.0), P::OutTrigger("Trigger")],
    uniforms: &[U::Tex("tex", 0), U::Computed("intensity"), U::F("amount", "Amount")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("intensity", UniformValue::F1((c.num("Intensity") * (1.0 / c.src.width as f64)) as f32));
        true
    },
};
