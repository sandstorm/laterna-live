use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static WAVEFORM_GRADIENT_V4: Spec = Spec {
    name: "Ops.Gl.ImageCompose.WaveformGradient_v4",
    frag: shader!("ops/Ops.Gl.ImageCompose.WaveformGradient_v4/att_waveform_v2.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Str("Mode", "Sine"), P::Float("Frequency", 4.0), P::Float("Pow factor", 6.0), P::Float("Offset", 0.0), P::Float("Rotate", 0.0), P::Float("r", 1.0), P::Float("g", 1.0), P::Float("b", 1.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("uFreq", "Frequency"), U::F("uOffset", "Offset"), U::F("uPow", "Pow factor"), U::F("uRotate", "Rotate"), U::F("amount", "Amount"), U::F("r", "r"), U::F("g", "g"), U::F("b", "b")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        let m = c.str("Mode");
        s.toggle_define("MODE_SAW", m == "Sawtooth");
        s.toggle_define("MODE_SINE", m == "Sine");
        s.toggle_define("MODE_TRI", m == "Triangle");
        s.toggle_define("MODE_SQR", m == "Square");
    },
    pre: no_pre,
};
