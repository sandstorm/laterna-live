use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static CLAMP_TEXTURE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ClampTexture_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.ClampTexture_v2/att_clampShader.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Str("Mode", "Clamp"),
        P::Bool("R", true), P::Float("R Min", 0.0), P::Float("R Max", 1.0),
        P::Bool("G", true), P::Float("G Min", 0.0), P::Float("G Max", 1.0),
        P::Bool("B", true), P::Float("B Min", 0.0), P::Float("B Max", 1.0),
        P::OutTrigger("trigger"),
    ],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("minR", "R Min"), U::F("maxR", "R Max"), U::F("minG", "G Min"), U::F("maxG", "G Max"), U::F("minB", "B Min"), U::F("maxB", "B Max")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("CLAMP_R", c.bool("R"));
        s.toggle_define("CLAMP_G", c.bool("G"));
        s.toggle_define("CLAMP_B", c.bool("B"));
        let m = c.str("Mode");
        s.toggle_define("CLAMP", m == "Clamp");
        s.toggle_define("REMAP", m == "Remap");
        s.toggle_define("REMAP_SMOOTH", m == "Remap smooth");
    },
    pre: no_pre,
};
