use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U};

pub static WAVEFORM_V3: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Waveform_v3",
    frag: shader!("ops/Ops.Gl.ImageCompose.Waveform_v3/att_wave_v2.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Str("Waveform", "Sine"), P::Float("Amplitude", 0.5),
        P::Float("Frequency", 2.0), P::Float("Line Width", 0.1), P::Float("Line Glow", 0.1), P::Bool("invert color", false),
        P::Bool("Solid fill", false), P::Float("Offset X", 0.0), P::Float("Offset Y", 0.5), P::Float("Rotate", 0.0), P::Float("r", 1.0),
        P::Float("g", 1.0), P::Float("b", 1.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::F("uAmp", "Amplitude"),
        U::F("uFreq", "Frequency"), U::F("uWidth", "Line Width"), U::F("uGlow", "Line Glow"), U::Computed("uWaveSelect"),
        U::Bool("uInvert", "invert color"), U::Bool("uSolid", "Solid fill"), U::F("uOffSetX", "Offset X"), U::F("uOffSetY", "Offset Y"),
        U::F("uRotate", "Rotate"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        let w = c.str("Waveform");
        for d in ["Sine", "Sawtooth", "Triangle", "Square"] {
            s.toggle_define(&d.to_uppercase(), w == d);
        }
        s.toggle_define("INVERT", c.bool("invert color"));
    },
    pre: |_, s| {
        s.set_uniform("uWaveSelect", UniformValue::F1(1.0));
        true
    },
};
