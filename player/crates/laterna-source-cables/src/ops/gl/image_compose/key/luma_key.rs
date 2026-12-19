use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static LUMA_KEY_V3: Spec = Spec {
    name: "lumakey",
    frag: shader!("ops/Ops.Gl.ImageCompose.LumaKey_v3/att_lumakeyV2.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Bool("Invert", false), P::Bool("Black White", false), P::Bool("Remove Alpha", true), P::Bool("Remap", true), P::Float("Threshold low ", 0.5), P::Float("Threshold high", 1.0)],
    uniforms: &[U::Tex("tex", 0), U::F("threshholdLow", "Threshold low "), U::F("threshholdHigh", "Threshold high")],
    textures: &[],
    blend: None,
    defines: |c, s| {
        s.toggle_define("BLACKWHITE", c.bool("Black White"));
        s.toggle_define("INVERT", c.bool("Invert"));
        s.toggle_define("REMOVEALPHA", c.bool("Remove Alpha"));
        s.toggle_define("REMAP", c.bool("Remap"));
    },
    pre: no_pre,
};
