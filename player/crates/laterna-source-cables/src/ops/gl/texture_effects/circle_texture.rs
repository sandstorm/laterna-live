use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U};

// Ops.Gl.TextureEffects.CircleTexture_v2 (old op, exports only): size is set to 0.25 in the constructor
pub static CIRCLE_TEXTURE_V2: Spec = Spec {
    name: "textureeffect stripes",
    frag: shader!("legacy/Ops.Gl.TextureEffects.CircleTexture_v2/circle.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("size", 0.25), P::Float("Inner", 0.0), P::Float("Stretch", 0.0),
        P::Float("Pos X", 0.0), P::Float("Pos Y", 0.0), P::Str("fallOff", "Linear"), P::Float("fade Out", 0.0), P::Bool("warn overflow", true),
        P::Float("r", 1.0), P::Float("g", 1.0), P::Float("b", 1.0), P::Float("a", 1.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::F("stretch", "Stretch"), U::F("size", "size"), U::F("fadeOut", "fade Out"), U::F("inner", "Inner"),
        U::Computed("aspect"), U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::F("a", "a"), U::F("x", "Pos X"), U::F("y", "Pos Y"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        let f = c.str("fallOff");
        s.toggle_define("FALLOFF_LINEAR", f == "Linear");
        s.toggle_define("FALLOFF_SMOOTHSTEP", f == "SmoothStep");
        s.toggle_define("WARN_OVERFLOW", c.bool("warn overflow"));
    },
    // height / width of the source texture
    pre: |c, s| {
        s.set_uniform("aspect", UniformValue::F1(c.src.height as f32 / c.src.width as f32));
        true
    },
};
