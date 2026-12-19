use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static VIGNETTE_V3: Spec = Spec {
    name: "vignette",
    frag: shader!("ops/Ops.Gl.ImageCompose.Vignette_v3/att_vignette.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::OutTrigger("Trigger"),
        P::Float("Strength", 1.0), P::Float("Radius", 0.3), P::Float("Sharp", 0.25), P::Float("Aspect", 1.0),
        P::Float("r", 0.0), P::Float("g", 0.0), P::Float("b", 0.0), P::Bool("Alpha", false),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::F("lensRadius1", "Radius"), U::F("aspect", "Aspect"),
        U::F("strength", "Strength"), U::F("sharp", "Sharp"), U::F3("vcol", ["r", "g", "b"]),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| s.toggle_define("ALPHA", c.bool("Alpha")),
    pre: no_pre,
};
