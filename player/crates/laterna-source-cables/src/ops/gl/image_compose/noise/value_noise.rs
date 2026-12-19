use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};
use super::spec_hooks::aspect;

pub static VALUE_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.ValueNoise_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Noise.ValueNoise_v2/att_valuenoise3d.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Scale", 25.0), P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("z", "Z"), U::F("x", "X"), U::F("y", "Y"), U::F("scale", "Scale"), U::Computed("aspect"), U::F("amount", "Amount")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: aspect,
};
