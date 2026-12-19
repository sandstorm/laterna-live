use crate::ops::gl::image_compose::effect::{P, Spec, no_defines, no_pre};

pub static FLOAT32_TO_RGBE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Float32ToRgbeTexture",
    frag: shader!("ops/Ops.Gl.ImageCompose.Float32ToRgbeTexture/att_rgbe2fp.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger")],
    uniforms: &[],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};
