use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::aspect;

pub static LAYER_NOISE_V3: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.LayerNoise_v3",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.LayerNoise_v3/att_layernoise.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Str("mode", "exponential"), P::Bool("RGBA", false), P::Float("scale", 7.0), P::Float("layers", 3.0),
        P::Float("factor", 1.0), P::Float("exponent", 2.0), P::Float("scrollX", 0.0), P::Float("scrollY", 0.0), P::Float("scrollZ", 0.0), P::Bool("Tileable", false), P::OutTrigger("trigger"),
    ],
    uniforms: &[U::Computed("attribs"), U::Computed("mode"), U::Bool("rgba", "RGBA"), U::F3("scroll", ["scrollX", "scrollY", "scrollZ"]), U::F("amount", "Amount"), U::Computed("aspect"), U::Tex("tex", 0)],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| s.toggle_define("DO_TILEABLE", c.bool("Tileable")),
    pre: |c, s| {
        s.set_uniform("attribs", UniformValue::F4([c.num("scale") as f32, c.num("layers") as f32, c.num("factor") as f32, c.num("exponent") as f32]));
        let mode = match c.str("mode").as_str() {
            "linear" => 0,
            "exponential" => 1,
            _ => 2,
        };
        s.set_uniform("mode", UniformValue::I1(mode));
        aspect(c, s)
    },
};
