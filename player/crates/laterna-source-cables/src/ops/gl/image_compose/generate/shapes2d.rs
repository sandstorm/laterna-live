use crate::ops::gl::image_compose::effect::{P, Spec, U};
use super::spec_hooks::aspect_pre;

pub static SHAPES2D_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Shapes2d_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Shapes2d_v2/att_shapes.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Str("Shape", "circle"), P::Bool("Mirror X", false),
        P::Bool("Mirror Y", false), P::Float("Offset X", 0.0), P::Float("Offset Y", 0.0), P::Bool("fillShape", true), P::Float("Line thickness", 1.0),
        P::Bool("Invert color", false), P::Float("width", 0.5), P::Float("height", 0.5), P::Float("Rotate", 0.0), P::Random("r"), P::Random("g"),
        P::Random("b"), P::Float("a", 1.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::Bool("mirrorX", "Mirror X"), U::Bool("mirrorY", "Mirror Y"), U::F("xPos", "Offset X"),
        U::F("yPos", "Offset Y"), U::Bool("invertColor", "Invert color"), U::Bool("fillShape", "fillShape"), U::F("width", "width"),
        U::F("height", "height"), U::F("lineThickness", "Line thickness"), U::F("rotate", "Rotate"), U::F("r", "r"), U::F("g", "g"), U::F("b", "b"),
        U::F("a", "a"), U::Computed("aspect"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        let shape = c.str("Shape");
        // JS: toggleDefine("IS_CIRCLE", shapeSelect.get()) - a non-empty string, always on
        s.toggle_define("IS_CIRCLE", !shape.is_empty());
        for (d, n) in [
            ("IS_EQUI_TRIANGLE", "eqi triangle"), ("IS_ISO_TRIANGLE", "iso triangle"), ("IS_BOX", "box"), ("IS_RHOMBUS", "rhombus"),
            ("IS_PENTAGON", "pentagon"), ("IS_HEXAGON", "hexagon"), ("IS_OCTOGON", "octogon"), ("IS_HEXAGRAM", "hexagram"),
        ] {
            s.toggle_define(d, shape == n);
        }
    },
    pre: aspect_pre,
};
