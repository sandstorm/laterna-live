use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};
use super::spec_hooks::f1;

pub static BORDER_V2: Spec = Spec {
    name: "border",
    frag: shader!("ops/Ops.Gl.ImageCompose.Border_v2/att_border.frag"),
    ports: &[
        P::Trigger("render"), P::Float("width", 0.1), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::OutTrigger("trigger"),
        P::Bool("Smooth", false), P::Random("r"), P::Random("g"), P::Random("b"),
        P::Float("Side A", 1.0), P::Float("Side B", 1.0), P::Float("Side C", 1.0), P::Float("Side D", 1.0),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::Computed("aspect"), U::Bool("smoothed", "Smooth"), U::Computed("width"),
        U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::Computed("mulSides"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: no_defines,
    pre: |c, s| {
        f1(s, "aspect", c.src.height as f64 / c.src.width as f64);
        f1(s, "width", c.num("width") / 2.0);
        let m = ["Side A", "Side B", "Side C", "Side D"].map(|p| c.num(p) as f32);
        s.set_uniform("mulSides", UniformValue::F4(m));
        true
    },
};
