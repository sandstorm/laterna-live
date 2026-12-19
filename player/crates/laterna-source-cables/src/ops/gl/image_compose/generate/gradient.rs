use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static GRADIENT_V2: Spec = Spec {
    name: "gradient",
    frag: shader!("ops/Ops.Gl.ImageCompose.Gradient_v2/att_gradient.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Float("Width", 1.0), P::Str("Type", "X"), P::Float("Pos", 0.5), P::Bool("Smoothstep", true),
        P::Bool("sRGB", false), P::Str("color space", "RGB"), P::Random("r"), P::Random("g"), P::Random("b"), P::Random("r2"), P::Random("g2"), P::Random("b2"), P::Random("r3"),
        P::Random("g3"), P::Random("b3"), P::Trigger("Randomize"), P::OutTrigger("Next"),
    ],
    uniforms: &[
        U::F("amount", "Amount"), U::F("pos", "Pos"), U::F("width", "Width"), U::Tex("tex", 0), U::F3("colA", ["r", "g", "b"]), U::F3("colB", ["r2", "g2", "b2"]),
        U::F3("colC", ["r3", "g3", "b3"]),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        let space = c.str("color space");
        s.toggle_define("SRGB", c.bool("sRGB"));
        s.define("MIXER", if space.contains("Oklab") { "oklab_mix" } else { "mix" });
        s.toggle_define("OKLABGAIN", space.contains("OklabG"));
        s.toggle_define("GRAD_SMOOTHSTEP", c.bool("Smoothstep"));
        let t = c.str("Type");
        s.toggle_define("GRAD_X", t == "X");
        s.toggle_define("GRAD_XY", t == "XY");
        s.toggle_define("GRAD_Y", t == "Y");
        s.toggle_define("GRAD_RADIAL", t == "Radial");
    },
    pre: no_pre,
};
