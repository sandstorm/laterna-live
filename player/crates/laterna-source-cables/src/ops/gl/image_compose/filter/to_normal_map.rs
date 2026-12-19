use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};

pub static TO_NORMAL_MAP_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ToNormalMap_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.ToNormalMap_v2/att_tonormal.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Float("Strength", 4.0), P::Float("Step Multiplier", 1.0)],
    uniforms: &[U::Tex("tex", 0), U::F("strength", "Strength"), U::F("sizeMul", "Step Multiplier"), U::Computed("size")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("size", UniformValue::F2([1.0 / c.src.width as f32, 1.0 / c.src.height as f32]));
        true
    },
};
