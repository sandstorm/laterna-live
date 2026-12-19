use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};
use super::spec_hooks::mask_source_defines;

pub static WOBBLE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Wobble_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Wobble_v2/att_wobble.frag"),
    ports: &[P::Trigger("Render"), P::Float("time", 0.0), P::Float("SpeedX", 4.0), P::Float("SpeedY", 8.0), P::Float("RepeatX", 11.0), P::Float("RepeatY", 11.0), P::Float("Multiply", 0.01), P::Texture("Amount Map"), P::Str("Source Amount Map", "R"), P::Bool("Invert Amount Map", false), P::OutTrigger("Trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("time", "time"), U::F("speedX", "SpeedX"), U::F("speedY", "SpeedY"), U::F("repeatX", "RepeatX"), U::F("repeatY", "RepeatY"), U::F("mul", "Multiply"), U::Tex("texMask", 1)],
    textures: &[(1, "Amount Map")],
    blend: None,
    defines: |c, s| mask_source_defines(c, s, "Amount Map", "Source Amount Map", "Invert Amount Map"),
    pre: no_pre,
};
