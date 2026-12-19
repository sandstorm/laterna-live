use crate::ops::gl::image_compose::effect::{P, Spec, no_defines, no_pre};

pub static RGBE_TO_FLOAT32: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Math.RgbeToFloat32Texture",
    frag: shader!("ops/Ops.Gl.ImageCompose.Math.RgbeToFloat32Texture/att_rgbe2fp.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger")],
    uniforms: &[],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};
