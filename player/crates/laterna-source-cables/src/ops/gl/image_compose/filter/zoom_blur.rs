use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::mask_source_defines;

pub static ZOOM_BLUR_V2: Spec = Spec {
    name: "zoomblur",
    frag: shader!("ops/Ops.Gl.ImageCompose.ZoomBlur_v2/att_zoomblur.frag"),
    ports: &[P::Trigger("render"), P::Float("Strength", 0.5), P::Float("Samples", 40.0), P::Float("X", 0.0), P::Float("Y", 0.0), P::Texture("Strength Map"), P::Str("Source Strength Map", "R"), P::Bool("Invert Strength Map", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Tex("texMask", 1), U::F("x", "X"), U::F("y", "Y"), U::F("strength", "Strength")],
    textures: &[(1, "Strength Map")],
    blend: None,
    defines: |c, s| {
        mask_source_defines(c, s, "Strength Map", "Source Strength Map", "Invert Strength Map");
        s.define("NUM_SAMPLES", &format!("{}.0", c.num("Samples")));
    },
    pre: |c, _| c.num("Strength") > 0.0,
};
