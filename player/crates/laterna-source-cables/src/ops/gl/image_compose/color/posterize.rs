use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};

pub static POSTERIZE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Posterize_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Posterize_v2/att_posterize.frag"),
    ports: &[P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("levels", 2.0), P::OutTrigger("Trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("levels", "levels"), U::Computed("texWidth"), U::Computed("texHeight"), U::F("amount", "Amount")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("texWidth", UniformValue::F1(c.src.width as f32));
        s.set_uniform("texHeight", UniformValue::F1(c.src.height as f32));
        true
    },
};
