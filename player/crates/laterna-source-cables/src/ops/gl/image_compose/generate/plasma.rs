use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::f2;

pub static PLASMA_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Plasma_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Plasma_v2/att_plasma.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Float("Width", 20.0), P::Float("Height", 20.0),
        P::Bool("Aspect", true), P::Float("Mul", 1.0), P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Time", 1.0), P::Bool("Greyscale", true),
        P::Texture("Offset"), P::Float("Offset Multiply", 1.0), P::Str("Offset X", "None"), P::Str("Offset Y", "None"), P::Str("Offset Time", "R"),
        P::Texture("Mask"), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Computed("pos"), U::Computed("size"), U::F("time", "Time"), U::F("mul", "Mul"), U::Computed("aspect"), U::F("offMul", "Offset Multiply"),
        U::Tex("tex", 0), U::Tex("texOffsetZ", 1), U::Tex("texMask", 2), U::F("amount", "Amount"),
    ],
    textures: &[(1, "Offset"), (2, "Mask")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("GREY", c.bool("Greyscale"));
        s.toggle_define("HAS_TEX_OFFSETMAP", c.linked("Offset"));
        s.toggle_define("HAS_TEX_MASK", c.linked("Mask"));
        for (axis, port) in [("X", "Offset X"), ("Y", "Offset Y"), ("Z", "Offset Time")] {
            let v = c.str(port);
            for ch in ["R", "G", "B"] {
                s.toggle_define(&format!("OFFSET_{axis}_{ch}"), v == ch);
            }
        }
        s.toggle_define("FIXASPECT", c.bool("Aspect"));
    },
    pre: |c, s| {
        f2(c, s, "pos", "X", "Y");
        f2(c, s, "size", "Width", "Height");
        let a = if c.bool("Aspect") { c.aspect } else { 1.0 };
        s.set_uniform("aspect", UniformValue::F1(a));
        true
    },
};
