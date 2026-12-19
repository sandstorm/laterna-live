use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};

pub static TEXTURE_DIFFERENCE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.TextureDifference_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.TextureDifference_v2/att_tex_difference.frag"),
    ports: &[P::Trigger("render"), P::Texture("Texture 1"), P::Texture("Texture 2"), P::Float("Threshold", 0.0), P::OutTrigger("Next")],
    uniforms: &[U::Tex("tex", 0), U::Tex("tex1", 1), U::Tex("tex2", 2), U::F("threshold", "Threshold")],
    textures: &[(1, "Texture 1"), (2, "Texture 2")],
    blend: None,
    defines: no_defines,
    pre: |c, _| c.texture("Texture 1") && c.texture("Texture 2"),
};
