use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U};

pub static PIXEL_DIFFERENCE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.PixelDifference",
    frag: shader!("ops/Ops.Gl.ImageCompose.PixelDifference/att_slope.frag"),
    ports: &[P::Trigger("render"), P::Float("Strength", 4.0), P::Float("Step", 1.0), P::Str("Red", "Horizontal Difference Red"), P::Bool("Red Flip", false), P::Str("Green", "Vertical Difference Green"), P::Bool("Green Flip", false), P::Str("Blue", "Midpoint"), P::Bool("Blue Flip", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("strength", "Strength"), U::F("sstep", "Step"), U::Computed("pixel")],
    textures: &[],
    blend: None,
    defines: |c, s| {
        for (ch, port) in [("R", "Red"), ("G", "Green"), ("B", "Blue")] {
            let m = c.str(port);
            s.toggle_define(&format!("DIR_{ch}_HORIZONTAL"), m.contains("Horizontal"));
            for (def, word) in [("DIFF", "Difference"), ("AVG", "Average"), ("R", "Red"), ("G", "Green"), ("B", "Blue"), ("LUMI", "Luminance"), ("MID", "Midpoint"), ("ZERO", "Zero"), ("ONE", "One")] {
                s.toggle_define(&format!("METH_{ch}_{def}"), m.contains(word));
            }
        }
        s.toggle_define("FLIP_R", c.bool("Red Flip"));
        s.toggle_define("FLIP_G", c.bool("Green Flip"));
        s.toggle_define("FLIP_B", c.bool("Blue Flip"));
    },
    pre: |c, s| {
        s.set_uniform("pixel", UniformValue::F2([1.0 / c.src.width as f32, 1.0 / c.src.height as f32]));
        true
    },
};
