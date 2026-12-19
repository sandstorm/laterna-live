use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines};
use super::spec_hooks::f1;

pub static PATTERN_LOOKUP_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.PatternLookup_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.PatternLookup_v2/att_patternlookup.frag"),
    ports: &[
        P::Trigger("render"), P::Texture("Atlas"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::OutTrigger("trigger"), P::Float("Parts", 5.0), P::Float("Columns", 80.0),
        P::Bool("Invert", false), P::Bool("Flip Atlas Y", false), P::Float("Atlas Inset", 0.02), P::Bool("Crossfade", false),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("atlasTex", 1), U::F("amount", "Amount"), U::F("parts", "Parts"), U::F("columns", "Columns"), U::F("invert", "Invert"),
        U::F("flipY", "Flip Atlas Y"), U::F("inset", "Atlas Inset"), U::Computed("aspect"), U::Computed("cellAspect"), U::F("crossfade", "Crossfade"),
    ],
    textures: &[(1, "Atlas")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        let Some(atlas) = c.e.texture(c.ports["Atlas"]) else { return false };
        f1(s, "aspect", c.src.width as f64 / (c.src.height.max(1)) as f64);
        let parts = c.num("Parts").max(1.0);
        f1(s, "cellAspect", atlas.width as f64 / parts / (atlas.height.max(1)) as f64);
        true
    },
};
