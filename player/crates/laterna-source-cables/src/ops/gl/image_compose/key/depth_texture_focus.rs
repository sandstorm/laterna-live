use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U};

pub static DEPTH_TEXTURE_FOCUS_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.DepthTextureFocus_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.DepthTextureFocus_v2/att_depth_focus.frag"),
    ports: &[P::Trigger("render"), P::Texture("Depth Texture"), P::Float("Focus", 0.5), P::Float("Width", 0.2), P::Bool("Invert", false), P::Float("nearplane", 0.1), P::Float("farplane", 100.0), P::OutTrigger("trigger")],
    // the fragment shader samples `image` (unit 0) and has no aspectRatio uniform
    uniforms: &[U::Tex("depthTexture", 0), U::F("farPlane", "farplane"), U::F("nearPlane", "nearplane"), U::F("focus", "Focus"), U::F("width", "Width"), U::Computed("aspectRatio")],
    textures: &[(0, "Depth Texture")],
    blend: None,
    defines: |c, s| s.toggle_define("INVERT", c.bool("Invert")),
    pre: |c, s| {
        s.set_uniform("aspectRatio", UniformValue::F1(c.src.height as f32 / c.src.width as f32));
        c.texture("Depth Texture")
    },
};
