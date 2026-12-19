use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::f1;

pub static LENS_DIRT_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.LensDirt_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.LensDirt_v2/att_lensDirt.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Float("Offset X", 0.0), P::Float("Offset Y", 0.0),
        P::Float("Zoom", 5.0), P::Float("Iterations", 50.0), P::Float("Seed", 1.0), P::Float("Spot edge", 0.5), P::Float("Gamma", 0.75), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("uOffsetX", "Offset X"), U::F("uOffsetY", "Offset Y"), U::F("uZoom", "Zoom"), U::Computed("uRandomSeed"),
        U::F("uSpotEdge", "Spot edge"), U::F("uGamma", "Gamma"), U::Computed("uAspect"), U::F("amount", "Amount"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        let its = c.num("Iterations").max(1.0).min(300.0);
        s.define("ITERATIONS", &format!("{its}"));
    },
    pre: |c, s| {
        s.set_uniform("uRandomSeed", UniformValue::I1(c.num("Seed") as i32));
        f1(s, "uAspect", c.src.width as f64 / c.src.height as f64);
        true
    },
};
