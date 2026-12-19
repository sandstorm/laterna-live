use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static STRIPES_V4: Spec = Spec {
    name: "textureeffect stripes",
    frag: shader!("ops/Ops.Gl.ImageCompose.Stripes_v4/att_stripes_v3.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Float("Num", 5.0), P::Float("Width", 0.5),
        P::Float("Rotate", 0.0), P::Float("Offset", 0.0), P::Bool("Gradients", false), P::Bool("Circular", false), P::Bool("Invert", false),
        P::Random("r"), P::Random("g"), P::Random("b"), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::F("rotate", "Rotate"), U::F("num", "Num"), U::F("width", "Width"), U::F("offset", "Offset"),
        U::F("r", "r"), U::F("g", "g"), U::F("b", "b"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("STRIPES_SMOOTHED", c.bool("Gradients"));
        s.toggle_define("CIRCULAR", c.bool("Circular"));
        s.toggle_define("INVERT", c.bool("Invert"));
    },
    pre: no_pre,
};
