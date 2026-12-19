use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::set_f;

pub static GABOR_NOISE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.GaborNoise",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.GaborNoise/att_noise.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Str("Channels", "R"), P::Float("Phase", 0.0), P::Float("Scale", 10.0), P::Float("X", 0.0), P::Float("Y", 0.0),
        P::OutTrigger("Next"),
    ],
    uniforms: &[U::F("amount", "Amount"), U::F("scale", "Scale"), U::Computed("phase"), U::Computed("offset"), U::Tex("tex", 0)],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        let ch = c.str("Channels");
        for n in ["R", "G", "B", "RGB"] {
            s.toggle_define(&format!("CHAN_{n}"), ch == n);
        }
    },
    pre: |c, s| {
        set_f(s, "phase", c.num("Phase") % 10.0);
        s.set_uniform("offset", UniformValue::F2([c.num("X") as f32, c.num("Y") as f32]));
        true
    },
};
