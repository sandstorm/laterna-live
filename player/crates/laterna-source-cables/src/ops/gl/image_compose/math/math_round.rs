use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static MATH_ROUND: Spec = Spec {
    name: "texmodulo",
    frag: shader!("ops/Ops.Gl.ImageCompose.Math.Round/att_snap.frag"),
    ports: &[P::Trigger("render"), P::Float("Amount", 1.0), P::Float("Multiplier", 1.0), P::Str("name", "RGB"), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("mul", "Multiplier")],
    textures: &[],
    blend: None,
    defines: |c, s| {
        let ch = c.str("name");
        s.toggle_define("CHAN_R", ch == "R" || ch == "RGB");
        s.toggle_define("CHAN_G", ch == "G" || ch == "RGB");
        s.toggle_define("CHAN_B", ch == "B" || ch == "RGB");
        s.toggle_define("CHAN_A", ch == "A");
    },
    pre: no_pre,
};
