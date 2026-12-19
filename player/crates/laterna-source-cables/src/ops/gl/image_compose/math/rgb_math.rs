use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static RGB_MATH: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Math.RgbMath",
    frag: shader!("ops/Ops.Gl.ImageCompose.Math.RgbMath/att_rgbmul.frag"),
    ports: &[
        P::Trigger("Render"), P::Str("Operation", "c*x"),
        P::Bool("R Active", true), P::Bool("G Active", true), P::Bool("B Active", true), P::Bool("A Active", false),
        P::Texture("Texture"), P::Float("r", 1.0), P::Float("g", 1.0), P::Float("b", 1.0), P::Float("a", 1.0), P::Float("Multiply Texture", 1.0),
        P::Texture("Mask"), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("texMask", 1), U::Tex("texValues", 2), U::F("mulTex", "Multiply Texture"),
        U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::F("a", "a"),
    ],
    textures: &[(1, "Mask"), (2, "Texture")],
    blend: None,
    defines: |c, s| {
        s.toggle_define("MOD_MASK", c.texture("Mask"));
        let o = c.str("Operation");
        for (def, name) in [
            ("MOD_OP_SUB_CX", "c-x"), ("MOD_OP_SUB_XC", "x-c"), ("MOD_OP_ADD", "c+x"), ("MOD_OP_MUL", "c*x"),
            ("MOD_OP_DIV_XC", "x/c"), ("MOD_OP_DIV_CX", "c/x"), ("MOD_OP_MODULO", "c%x"), ("MOD_OP_DISTANCE", "dist"),
        ] {
            s.toggle_define(def, o == name);
        }
        s.toggle_define("MOD_CHAN_R", c.bool("R Active"));
        s.toggle_define("MOD_CHAN_G", c.bool("G Active"));
        s.toggle_define("MOD_CHAN_B", c.bool("B Active"));
        s.toggle_define("MOD_CHAN_A", c.bool("A Active"));
        s.toggle_define("MOD_USE_VALUETEX", c.linked("Texture"));
    },
    pre: no_pre,
};
