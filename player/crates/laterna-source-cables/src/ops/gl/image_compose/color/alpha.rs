use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static ALPHA: Spec = Spec {
    name: "Alpha",
    frag: shader!("ops/Ops.Gl.ImageCompose.Alpha/att_clearAlpha.frag"),
    ports: &[P::Trigger("Render"), P::Float("Amount", 1.0), P::Str("Method", "Set"), P::Bool("Clamp", true), P::OutTrigger("Next")],
    uniforms: &[U::F("amount", "Amount"), U::Tex("tex", 0)],
    textures: &[],
    blend: None,
    defines: |c, s| {
        let m = c.str("Method");
        s.toggle_define("METH_NORM", m == "Set");
        s.toggle_define("METH_ADD", m == "Add");
        s.toggle_define("METH_SUB", m == "Sub");
        s.toggle_define("METH_MUL", m == "Mul");
        s.toggle_define("DO_CLAMP", c.bool("Clamp"));
    },
    pre: no_pre,
};
