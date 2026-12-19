use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static ALPHA_MASK_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.AlphaMask_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.AlphaMask_v2/att_alphamask.frag"),
    ports: &[P::Trigger("render"), P::Float("Amount", 1.0), P::Str("Method", "Override"), P::Bool("Invert", false), P::Texture("image"), P::OutTrigger("trigger"), P::Str("method", "luminance")],
    uniforms: &[U::Tex("tex", 0), U::Tex("image", 1), U::F("amount", "Amount")],
    textures: &[(1, "image")],
    blend: None,
    defines: |c, s| {
        let m = c.str("method");
        s.toggle_define("FROM_LUMINANCE", m == "luminance");
        s.toggle_define("FROM_ALPHA", m == "image alpha");
        s.toggle_define("FROM_RED", m == "red");
        s.toggle_define("FROM_GREEN", m == "green");
        // sic: the JavaScript op defines FROM_BLUR for "blue"
        s.toggle_define("FROM_BLUR", m == "blue");
        s.toggle_define("USE_TEXTURE", c.texture("image"));
        s.toggle_define("INVERT", c.bool("Invert"));
        let meth = c.str("Method");
        s.toggle_define("METH_MUL", meth == "Mul");
        s.toggle_define("METH_ADD", meth == "Add");
        s.toggle_define("METH_OVERRIDE", meth == "Override");
    },
    pre: no_pre,
};
