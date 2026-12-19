use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static RGB_TRANSFORM_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Math.RgbTransform_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Math.RgbTransform_v2/att_rgbmul.frag"),
    ports: &[
        P::Trigger("Render"),
        P::Bool("Translate", true), P::Float("Pos X", 0.0), P::Float("Pos Y", 0.0), P::Float("Pos Z", 0.0),
        P::Bool("Scale", true), P::Float("Scale X", 1.0), P::Float("Scale Y", 1.0), P::Float("Scale Z", 1.0),
        P::Bool("Rotate", true), P::Float("Rotation X", 1.0), P::Float("Rotation Y", 1.0), P::Float("Rotation Z", 1.0),
        P::Texture("Mask"), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("texMask", 1),
        U::F3("translate", ["Pos X", "Pos Y", "Pos Z"]), U::F3("scale", ["Scale X", "Scale Y", "Scale Z"]), U::F3("rot", ["Rotation X", "Rotation Y", "Rotation Z"]),
    ],
    textures: &[(1, "Mask")],
    blend: None,
    defines: |c, s| {
        s.toggle_define("MOD_MASK", c.texture("Mask"));
        s.toggle_define("DO_TRANS", c.bool("Translate"));
        s.toggle_define("DO_ROT", c.bool("Rotate"));
        s.toggle_define("DO_SCALE", c.bool("Scale"));
    },
    pre: no_pre,
};
