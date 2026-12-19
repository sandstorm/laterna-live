use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static COLOR_MAP_RANGE: Spec = Spec {
    name: "colorMaprange",
    frag: shader!("ops/Ops.Gl.ImageCompose.Math.ColorMapRange/att_maprange.frag"),
    ports: &[P::Trigger("render"), P::Float("Old Min", 0.0), P::Float("Old Max", 1.0), P::Float("New Min", 0.0), P::Float("New Max", 1.0), P::Bool("Clamp", true), P::Bool("R", true), P::Bool("G", true), P::Bool("B", true), P::Bool("A", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("min1", "Old Min"), U::F("min2", "New Min"), U::F("max1", "Old Max"), U::F("max2", "New Max")],
    textures: &[],
    blend: None,
    defines: |c, s| {
        s.toggle_define("CH_R", c.bool("R"));
        s.toggle_define("CH_G", c.bool("G"));
        s.toggle_define("CH_B", c.bool("B"));
        s.toggle_define("CH_A", c.bool("A"));
        s.toggle_define("CLAMP", c.bool("Clamp"));
    },
    pre: no_pre,
};
