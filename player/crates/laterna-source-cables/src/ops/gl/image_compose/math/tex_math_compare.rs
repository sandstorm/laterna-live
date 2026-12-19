use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static TEX_MATH_COMPARE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Math.TexMathCompare",
    frag: shader!("ops/Ops.Gl.ImageCompose.Math.TexMathCompare/att_logic.frag"),
    ports: &[P::Trigger("Render"), P::Str("Comparison", ">"), P::Str("Result", "0,1"), P::Float("Number", 1.0), P::Bool("R Active", true), P::Bool("G Active", true), P::Bool("B Active", true), P::Bool("A Active", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("val", "Number")],
    textures: &[],
    blend: None,
    defines: |c, s| {
        s.toggle_define("PASSVALUE", c.str("Result") == "0,pass");
        let comp = c.str("Comparison");
        s.toggle_define("COMP_GR", comp == ">");
        s.toggle_define("COMP_SM", comp == "<");
        s.toggle_define("COMP_EQ", comp == "==");
        s.toggle_define("MOD_CHAN_R", c.bool("R Active"));
        s.toggle_define("MOD_CHAN_G", c.bool("G Active"));
        s.toggle_define("MOD_CHAN_B", c.bool("B Active"));
        s.toggle_define("MOD_CHAN_A", c.bool("A Active"));
    },
    pre: no_pre,
};
