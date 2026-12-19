use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};

pub static DENOISE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Denoise",
    frag: shader!("ops/Ops.Gl.ImageCompose.Denoise/att_denoise.frag"),
    ports: &[P::Trigger("render"), P::Float("Exponent", 0.6), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("exponent", "Exponent"), U::Computed("texSize")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("texSize", UniformValue::F2([c.src.width as f32, c.src.height as f32]));
        true
    },
};
