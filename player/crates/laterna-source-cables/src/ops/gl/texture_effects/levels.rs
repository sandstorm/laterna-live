use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

// Ops.Gl.TextureEffects.Levels (v1): Levels_v2 ports and uniforms, inline shader writing alpha 1
pub static LEVELS_V1: Spec = Spec {
    name: "",
    frag: shader!("legacy/Ops.Gl.TextureEffects.Levels/levels.frag"),
    ports: &[P::Trigger("Render"), P::Float("In Min", 0.0), P::Float("Midpoint", 0.5), P::Float("In Max", 1.0), P::Float("Out Min", 0.0), P::Float("Out Max", 1.0), P::OutTrigger("Next")],
    uniforms: &[U::F("inMin", "In Min"), U::F("midPoint", "Midpoint"), U::F("inMax", "In Max"), U::F("outMin", "Out Min"), U::F("outMax", "Out Max"), U::Tex("tex", 0)],
    textures: &[],
    blend: None,
    defines: |_, _| {},
    pre: no_pre,
};
