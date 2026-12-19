//! Effect specs (ports / uniforms copied from the JavaScript ops)

use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static INVERT_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Invert_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Invert_v2/att_invert.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Bool("Mask Invert", false), P::Texture("Mask"), P::Bool("Invert R", true), P::Bool("Invert G", true), P::Bool("Invert B", true), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::Tex("texMask", 1)],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("USE_MASK", c.linked("Mask"));
        s.toggle_define("MASK_INVERT", c.bool("Mask Invert"));
        s.define("INVR", if c.bool("Invert R") { "1.0" } else { "0.0" });
        s.define("INVG", if c.bool("Invert G") { "1.0" } else { "0.0" });
        s.define("INVB", if c.bool("Invert B") { "1.0" } else { "0.0" });
    },
    pre: no_pre,
};
