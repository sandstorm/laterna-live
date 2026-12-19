use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines, no_pre};

pub static MIX: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Mix",
    frag: shader!("ops/Ops.Gl.ImageCompose.Mix/att_mix.frag"),
    // the JS names its variables crosswise: "Texture 2" goes to tex1, "Texture 1" to tex2
    ports: &[P::Trigger("Render"), P::Texture("Texture 1"), P::Float("Fade", 0.0), P::Texture("Texture 2"), P::OutTrigger("trigger")],
    // JS creates "tex1" twice (units 0 then 1): the last one wins
    uniforms: &[U::Tex("tex1", 1), U::Tex("tex2", 2), U::F("fade", "Fade")],
    textures: &[(1, "Texture 2"), (2, "Texture 1")],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};
