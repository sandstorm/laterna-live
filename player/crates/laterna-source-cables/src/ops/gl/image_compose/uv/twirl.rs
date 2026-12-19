use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};
use super::spec_hooks::f1;

pub static TWIRL_V4: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Twirl_v4",
    frag: shader!("ops/Ops.Gl.ImageCompose.Twirl_v4/att_twirl.frag"),
    ports: &[P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Twist amount", 500.0), P::Float("Radius", 0.5), P::Float("Center X", 0.0), P::Float("Center Y", 0.0), P::OutTrigger("Next")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::Computed("twistAmount"), U::F("radius", "Radius"), U::Computed("aspect"), U::F("centerX", "Center X"), U::F("centerY", "Center Y")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        f1(s, "twistAmount", c.num("Twist amount") * (1.0 / c.src.width as f64));
        f1(s, "aspect", c.aspect as f64);
        true
    },
};

pub static TWIRL_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Twirl_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Twirl_v2/att_twirl.frag"),
    ports: &[P::Trigger("Render"), P::Float("Amount", 0.0), P::Float("Radius", 0.0), P::Float("Center X", 0.5), P::Float("Center Y", 0.5), P::OutTrigger("Next")],
    uniforms: &[U::Tex("tex", 0), U::Computed("amount"), U::F("radius", "Radius"), U::F("centerX", "Center X"), U::F("centerY", "Center Y")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("amount", UniformValue::F1((c.num("Amount") * (1.0 / c.src.width as f64)) as f32));
        true
    },
};
