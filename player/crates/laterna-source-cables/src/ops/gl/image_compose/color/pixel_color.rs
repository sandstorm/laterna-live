use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};

pub static PIXEL_COLOR: Spec = Spec {
    name: "Ops.Gl.ImageCompose.PixelColor",
    frag: shader!("ops/Ops.Gl.ImageCompose.PixelColor/att_pixelate.frag"),
    ports: &[P::Trigger("render"), P::Texture("Source Texture"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Pos X", 0.0), P::Float("Pos Y", 0.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("srcTex", 1), U::Computed("pixelPos"), U::F("amount", "Amount"), U::Tex("tex", 0)],
    textures: &[(1, "Source Texture")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("pixelPos", UniformValue::F2([c.num("Pos X") as f32, c.num("Pos Y") as f32]));
        true
    },
};
