//! Ops.Gl.ImageCompose.*: keying, masks, depth textures and RGBE packing.

mod alpha_mask;
mod chroma_key_alpha;
mod depth_texture;
mod depth_texture_focus;
mod float32_to_rgbe;
mod luma_key;
mod tex_math_modulo;

use crate::ops::Registry;
use crate::ops::gl::image_compose::effect::effect;
use alpha_mask::ALPHA_MASK_V2;
use chroma_key_alpha::CHROMA_KEY_ALPHA;
use depth_texture::DEPTH_TEXTURE_V2;
use depth_texture_focus::DEPTH_TEXTURE_FOCUS_V2;
use float32_to_rgbe::FLOAT32_TO_RGBE;
use luma_key::LUMA_KEY_V3;
use tex_math_modulo::TEX_MATH_MODULO;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.ImageCompose.AlphaMask_v2", |b| effect(b, &ALPHA_MASK_V2));
    r.insert("Ops.Gl.ImageCompose.ChromaKeyAlpha", |b| effect(b, &CHROMA_KEY_ALPHA));
    r.insert("Ops.Gl.ImageCompose.DepthTexture_v2", |b| effect(b, &DEPTH_TEXTURE_V2));
    r.insert("Ops.Gl.ImageCompose.DepthTextureFocus_v2", |b| effect(b, &DEPTH_TEXTURE_FOCUS_V2));
    r.insert("Ops.Gl.ImageCompose.Float32ToRgbeTexture", |b| effect(b, &FLOAT32_TO_RGBE));
    r.insert("Ops.Gl.ImageCompose.LumaKey_v3", |b| effect(b, &LUMA_KEY_V3));
    r.insert("Ops.Gl.ImageCompose.TexMathModulo", |b| effect(b, &TEX_MATH_MODULO));
}
