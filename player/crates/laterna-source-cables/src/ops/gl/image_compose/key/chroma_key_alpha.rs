use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines, no_pre};

pub static CHROMA_KEY_ALPHA: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ChromaKeyAlpha",
    frag: shader!("ops/Ops.Gl.ImageCompose.ChromaKeyAlpha/att_chromakey.frag"),
    ports: &[P::Trigger("Render"), P::Float("WeightMul", 0.6), P::Random("R"), P::Random("G"), P::Random("B"), P::OutTrigger("Next")],
    uniforms: &[U::Tex("tex", 0), U::F3("color", ["R", "G", "B"]), U::F("weightMul", "WeightMul")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};
