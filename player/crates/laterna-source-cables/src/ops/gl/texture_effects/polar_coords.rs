use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

// Ops.Gl.TextureEffects.PolarCoords (old op, exports only): no blending; "amount" is declared but never set
pub static POLAR_COORDS: Spec = Spec {
    name: "",
    frag: shader!("legacy/Ops.Gl.TextureEffects.PolarCoords/polarcoords.frag"),
    ports: &[P::Trigger("render"), P::Float("Radius Inner", 0.0), P::Float("Radius Outer", 1.0), P::Bool("Crop", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("inner", "Radius Inner"), U::F("outer", "Radius Outer")],
    textures: &[],
    blend: None,
    defines: |c, s| s.toggle_define("CROP_IMAGE", c.bool("Crop")),
    pre: no_pre,
};
