use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static COLOR_BALANCE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ColorBalance_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.ColorBalance_v2/att_colorbalance.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Str("Tone", "Highlights"), P::Float("r", 0.0), P::Float("g", 0.0), P::Float("b", 0.0)],
    uniforms: &[U::Tex("tex", 0), U::F("r", "r"), U::F("g", "g"), U::F("b", "b")],
    textures: &[],
    blend: None,
    // set in tone.onChange only; with the default "Highlights" no define is used by the shader either way
    defines: |c, s| {
        let t = c.str("Tone");
        s.toggle_define("TONE_HIGH", t == "Highlights");
        s.toggle_define("TONE_MID", t == "Midtones");
        s.toggle_define("TONE_LOW", t == "Shadows");
    },
    pre: no_pre,
};
