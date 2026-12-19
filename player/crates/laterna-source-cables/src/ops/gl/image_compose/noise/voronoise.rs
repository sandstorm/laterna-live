use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::{aspect, set_f};

pub static VORONOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.Voronoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.Voronoise_v2/att_voronoise.frag"),
    ports: &[
        P::Trigger("Render"), P::OutTrigger("Trigger"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Float("Time", 0.0), P::Float("Movement", 0.0), P::Float("Num", 20.0),
        P::Float("seed", 0.0), P::Str("Fill", "Random"), P::Bool("Draw Isolines", false), P::Bool("Draw Distance", false), P::Float("Draw Center", 0.0),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::Computed("pX"), U::Computed("pY"), U::Computed("fill"), U::F("seed", "seed"), U::F("time", "Time"), U::F("movement", "Movement"),
        U::Computed("aspect"), U::Bool("drawIsoLines", "Draw Isolines"), U::Bool("drawDistance", "Draw Distance"), U::F("centerSize", "Draw Center"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| s.define("NUM", &format!("{}", c.num("Num") + 0.001)),
    pre: |c, s| {
        set_f(s, "pX", 1.0 / c.src.width as f64);
        set_f(s, "pY", 1.0 / c.src.height as f64);
        let fill = match c.str("Fill").as_str() {
            "Random" => 1,
            "Gradient" => 2,
            "Gray" => 3,
            _ => 0,
        };
        s.set_uniform("fill", UniformValue::I1(fill));
        aspect(c, s)
    },
};
