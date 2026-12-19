use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static SCROLL_TEXTURE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ScrollTexture",
    frag: shader!("ops/Ops.Gl.ImageCompose.ScrollTexture/att_scroll.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Float("amountX", 0.0), P::Float("amountY", 0.0), P::Texture("Mask"), P::Bool("Repeat", true)],
    uniforms: &[U::Tex("tex", 0), U::F("amountX", "amountX"), U::F("amountY", "amountY"), U::Tex("texMask", 1)],
    textures: &[(1, "Mask")],
    blend: None,
    defines: |c, s| {
        s.toggle_define("NO_REPEAT", !c.bool("Repeat"));
        // the op defines MASK, the shader checks HAS_MASK: the mask has no effect in cables
        s.toggle_define("MASK", c.texture("Mask"));
    },
    pre: no_pre,
};
