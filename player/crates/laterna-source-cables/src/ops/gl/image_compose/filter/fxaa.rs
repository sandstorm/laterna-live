use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};
use super::spec_hooks::f1;

/// The JS sets span/reduceMul/reduceMin from onChange (span 8, reduceMul 8, reduceMin 128 at
/// construction) and width/height from the viewport (or the width/height ports) on render.
pub static FXAA: Spec = Spec {
    name: "Ops.Gl.ImageCompose.FXAA",
    frag: shader!("ops/Ops.Gl.ImageCompose.FXAA/att_fxaa.frag"),
    ports: &[
        P::Trigger("render"), P::OutTrigger("trigger"), P::Str("span", "8"), P::Float("reduceMin", 128.0), P::Float("reduceMul", 8.0),
        P::Bool("use viewport size", true), P::Float("width", 0.0), P::Float("height", 0.0),
    ],
    uniforms: &[U::Tex("tex", 0), U::Computed("FXAA_SPAN_MAX"), U::Computed("FXAA_REDUCE_MUL"), U::Computed("FXAA_REDUCE_MIN"), U::Computed("width"), U::Computed("height")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: |c, s| {
        let span = c.str("span");
        let span = span.trim().split('.').next().unwrap_or("").parse::<i64>().map(|v| v as f64).unwrap_or(f64::NAN);
        f1(s, "FXAA_SPAN_MAX", span);
        f1(s, "FXAA_REDUCE_MUL", 1.0 / c.num("reduceMul"));
        f1(s, "FXAA_REDUCE_MIN", 1.0 / c.num("reduceMin"));
        let vp = c.e.cgl.viewport;
        let (w, h) = if c.bool("use viewport size") { (vp[2] as f64, vp[3] as f64) } else { (c.num("width"), c.num("height")) };
        f1(s, "width", w);
        f1(s, "height", h);
        true
    },
};
