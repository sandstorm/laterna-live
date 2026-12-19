use crate::cgl::Shader;
use crate::engine::{Builder, Op};
use crate::ops::gl::image_compose::effect::{P, Spec, U, effect};
use super::spec_hooks::f1;

pub static ONE_PASS_BLUR: Spec = Spec {
    name: "onepassblur",
    frag: shader!("ops/Ops.Gl.ImageCompose.OnePassBlur/att_blur.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Float("Radius", 3.0), P::Texture("Mask"),
        P::Bool("Mask Invert", false), P::OutTrigger("Next"),
    ],
    uniforms: &[U::Tex("tex", 0), U::Computed("width"), U::F("amount", "Amount"), U::Computed("height"), U::F("radius", "Radius"), U::Tex("texMask", 1)],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("USE_MASK", c.linked("Mask"));
        s.toggle_define("MASK_INVERT", c.bool("Mask Invert"));
    },
    pre: |c, s| {
        f1(s, "width", c.src.width as f64);
        f1(s, "height", c.src.height as f64);
        true
    },
};

/// OnePassBlur has its own vertex shader (the Spec always uses the default one): swap the
/// effect's freshly added shader for one built from att_blur.vert, keeping its uniforms.
pub fn one_pass_blur(b: &mut Builder) -> Box<dyn Op> {
    let op = effect(b, &ONE_PASS_BLUR);
    let id = b.e.cgl.shaders.len() - 1;
    let vert = shader!("ops/Ops.Gl.ImageCompose.OnePassBlur/att_blur.vert");
    let mut s = Shader::new(ONE_PASS_BLUR.name, vert, ONE_PASS_BLUR.frag);
    s.uniforms = std::mem::take(&mut b.e.cgl.shaders[id].uniforms);
    b.e.cgl.shaders[id] = s;
    op
}
