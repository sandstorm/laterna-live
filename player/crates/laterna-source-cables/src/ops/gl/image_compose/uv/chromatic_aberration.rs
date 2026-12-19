use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U};

pub static CHROMATIC_ABERRATION_V2: Spec = Spec {
    name: "chromatic",
    frag: shader!("ops/Ops.Gl.ImageCompose.ChromaticAberration_v2/att_chromatic.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Pixel", 5.0), P::Float("Lens Distort", 0.0), P::Bool("Smooth", false), P::Texture("Mask"), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Computed("pixel"), U::Computed("onePixel"), U::Tex("texMask", 1), U::F("amount", "Amount"), U::F("lensDistort", "Lens Distort")],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("SMOOTH", c.bool("Smooth"));
        s.toggle_define("MASK", c.texture("Mask"));
    },
    pre: |c, s| {
        let w = c.src.width as f64;
        s.set_uniform("pixel", UniformValue::F1((c.num("Pixel") * (1.0 / w)) as f32));
        s.set_uniform("onePixel", UniformValue::F1((1.0 / w) as f32));
        true
    },
};

// Ops.Gl.TextureEffects.ChromaticAberration / Ops.Gl.ImageCompose.ChromaticAberration (v1):
// the export's code and shader are identical to the checkout's ImageCompose v1. It differs from
// _v2 only by the old blend library (cgl_blend instead of cgl_blendPixel).
pub static CHROMATIC_ABERRATION_V1: Spec = Spec {
    name: "chromatic",
    frag: shader!("ops/Ops.Gl.ImageCompose.ChromaticAberration/att_chromatic.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Pixel", 5.0), P::Float("Lens Distort", 0.0), P::Bool("Smooth", false), P::Texture("Mask"), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Computed("pixel"), U::Computed("onePixel"), U::Tex("texMask", 1), U::F("amount", "Amount"), U::F("lensDistort", "Lens Distort")],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("SMOOTH", c.bool("Smooth"));
        s.toggle_define("MASK", c.texture("Mask"));
    },
    pre: |c, s| {
        let w = c.src.width as f64;
        s.set_uniform("pixel", UniformValue::F1((c.num("Pixel") * (1.0 / w)) as f32));
        s.set_uniform("onePixel", UniformValue::F1((1.0 / w) as f32));
        true
    },
};
