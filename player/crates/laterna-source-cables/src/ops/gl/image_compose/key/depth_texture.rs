use crate::ops::gl::image_compose::effect::{P, SRC, Spec, U};

pub static DEPTH_TEXTURE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.DepthTexture_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.DepthTexture_v2/att_depthtexture.frag"),
    ports: &[P::Trigger("render"), P::Texture("image"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("farplane", 50.0), P::Float("nearplane", 0.1), P::Bool("Invert", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("texDepth", 0), U::Tex("texBase", 1), U::F("amount", "Amount"), U::F("f", "farplane"), U::F("n", "nearplane")],
    textures: &[(0, "image"), (1, SRC)],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| s.toggle_define("INVERT", c.bool("Invert")),
    pre: |c, _| c.texture("image"),
};
