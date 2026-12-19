use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::set_f;

pub static HEXAGON_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.HexagonNoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.HexagonNoise_v2/att_hexnoise.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Bool("Loop", false), P::Bool("RGB", false), P::Float("Minimum value", 0.0), P::Float("Maximum value", 1.0),
        P::Float("Scale", 3.0), P::Bool("Orientation", false), P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::Float("Seed", 0.0), P::OutTrigger("Next"),
    ],
    uniforms: &[
        U::F("amount", "Amount"), U::Computed("time"), U::Tex("tex", 0), U::F("scale", "Scale"), U::F("addX", "X"), U::F("addY", "Y"), U::F("addZ", "Z"), U::F("seed2", "Seed"),
        U::F("minIn", "Minimum value"), U::F("maxIn", "Maximum value"), U::Computed("aspect"), U::Computed("_nextAspect"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("FLIP", c.bool("Orientation"));
        s.toggle_define("RGB", c.bool("RGB"));
        s.toggle_define("LOOP", c.bool("Loop"));
    },
    // the JS op sets the aspect uniform after drawing: each pass uses the previous pass's
    // aspect ratio (1 on the first). `_nextAspect` (not in the shader) carries it over.
    pre: |c, s| {
        let prev = match s.uniform_value("_nextAspect") {
            Some(UniformValue::F1(v)) if *v != 0.0 => *v,
            _ => 1.0,
        };
        set_f(s, "time", 1.0);
        s.set_uniform("aspect", UniformValue::F1(prev));
        set_f(s, "_nextAspect", c.aspect as f64);
        true
    },
};
