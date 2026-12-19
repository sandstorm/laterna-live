use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines, no_pre};

pub static GRID_TEXTURE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.GridTexture_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.GridTexture_v2/att_grid.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Float("Line thickness X", 0.4),
        P::Float("Line thickness Y", 0.4), P::Float("Cells X", 10.0), P::Float("Cells Y", 10.0), P::Float("Rotate", 0.0), P::Float("Offset X", 0.0),
        P::Float("Offset Y", 0.0), P::Bool("Invert color", false), P::Random("Line red"), P::Random("Line green"), P::Random("Line Blue"),
        P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::Bool("invertColor", "Invert color"), U::F("lineThicknessX", "Line thickness X"),
        U::F("lineThicknessY", "Line thickness Y"), U::F("cellsX", "Cells X"), U::F("cellsY", "Cells Y"), U::F("rotate", "Rotate"),
        U::F("offsetX", "Offset X"), U::F("offsetY", "Offset Y"), U::F("lineR", "Line red"), U::F("lineG", "Line green"), U::F("lineB", "Line Blue"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: no_defines,
    pre: no_pre,
};
