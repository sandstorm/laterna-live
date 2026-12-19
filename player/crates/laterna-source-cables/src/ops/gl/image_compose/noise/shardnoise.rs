use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::{aspect, set_f};

pub static SHARDNOISE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.Shardnoise",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.Shardnoise/att_noise.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Float("sharpness", 0.22), P::Float("Scale", 10.0), P::Bool("Round", false), P::Str("Harmonics", "1"),
        P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::OutTrigger("Next"),
    ],
    uniforms: &[U::F("amount", "Amount"), U::F("scale", "Scale"), U::F("sharpness", "sharpness"), U::Computed("harmonics"), U::Computed("aspect"), U::F3("offset", ["X", "Y", "Z"]), U::Tex("tex", 0)],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("ROUND", c.bool("Round"));
        s.toggle_define("HARMONICS", c.str("Harmonics").parse::<f64>().unwrap_or(0.0) > 1.0);
    },
    pre: |c, s| {
        // uniform starts at 1 and follows parseFloat(Harmonics) on change
        set_f(s, "harmonics", c.str("Harmonics").parse::<f64>().unwrap_or(1.0));
        aspect(c, s)
    },
};
