use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::f1;

pub static DITHER_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Dither_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Dither_v2/att_dither.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("threshold", 0.35), P::Float("strength", 2.0),
        P::Texture("Mask"), P::Str("Mask Src", "R"), P::OutTrigger("Trigger"),
    ],
    uniforms: &[U::Tex("tex", 0), U::Tex("texMask", 1), U::F("amount", "Amount"), U::F("strength", "strength"), U::Computed("width"), U::Computed("height"), U::F("threshold", "threshold")],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("MASK", c.linked("Mask"));
        s.toggle_define("MASK_SRC_R", c.str("Mask Src") == "R");
        s.toggle_define("MASK_SRC_1R", c.str("Mask Src") == "1-R");
    },
    pre: |c, s| {
        f1(s, "width", c.src.width as f64);
        f1(s, "height", c.src.height as f64);
        true
    },
};
