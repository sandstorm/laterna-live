//! Hue, ClampTexture_v2, ColorMap_v2, Noise.PerlinNoise_v2, Noise.CellularNoise_v2, Blur,
//! FastBlur_v2

use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static HUE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Hue",
    frag: shader!("ops/Ops.Gl.ImageCompose.Hue/att_hue.frag"),
    ports: &[P::Trigger("render"), P::Float("hue", 1.0), P::Texture("Mask"), P::Texture("Offset"), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Tex("texMask", 1), U::Tex("texOffset", 2), U::F("hue", "hue")],
    textures: &[(1, "Mask"), (2, "Offset")],
    blend: None,
    defines: |c, s| {
        // CGL.Shader defines HAS_TEXTURES when the shader has sampler uniforms
        s.define("HAS_TEXTURES", "");
        s.toggle_define("TEX_MASK", c.texture("Mask"));
        s.toggle_define("TEX_OFFSET", c.texture("Offset"));
    },
    pre: no_pre,
};
