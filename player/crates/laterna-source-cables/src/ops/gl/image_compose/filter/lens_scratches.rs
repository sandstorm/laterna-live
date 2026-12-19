use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};
use super::spec_hooks::f1;

pub static LENS_SCRATCHES_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.LensScratches_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.LensScratches_v2/att_lensScratches.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Float("Offset X", 0.0), P::Float("Offset Y", 0.0),
        P::Float("Wavyness", 0.5), P::Float("scale", 10.0), P::Float("Layers", 4.0), P::Float("AA iterations", 4.0), P::Float("Frequency", 0.5),
        P::Float("Frequency step size", 0.5), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("uOffsetX", "Offset X"), U::F("uOffsetY", "Offset Y"), U::F("uWavyness", "Wavyness"), U::F("uScale", "scale"),
        U::Computed("uLayers"), U::F("uAntiAliasIterations", "AA iterations"), U::F("uFrequency", "Frequency"), U::F("uFrequencyStep", "Frequency step size"),
        U::Computed("uResWidth"), U::Computed("uResHeight"), U::Computed("uAspect"), U::F("amount", "Amount"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("uLayers", UniformValue::I1(c.num("Layers") as i32));
        f1(s, "uAspect", c.src.width as f64 / c.src.height as f64);
        f1(s, "uResWidth", c.src.width as f64);
        f1(s, "uResHeight", c.src.height as f64);
        true
    },
};
