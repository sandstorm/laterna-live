//! shader.pushTexture and the blend functions, as the point materials set them.

use std::rc::Rc;
use crate::cgl::{ShaderId, UniformValue};
use crate::engine::Engine;
use laterna_base_gl as gl;

/// Binds `textures` to units 0.. in push order and points their sampler uniforms at them
/// (shader.pushTexture).
pub(super) fn push_textures(e: &mut Engine, shader: ShaderId, textures: &[(&str, Option<Rc<crate::texture::Texture>>)]) {
    let mut unit = 0;
    for (name, tex) in textures {
        if let Some(t) = tex {
            e.cgl.shaders[shader].set_uniform(name, UniformValue::Tex(unit));
            e.cgl.set_texture(unit as u32, t.tex);
            unit += 1;
        }
    }
}

pub(super) fn blend_func(e: &Engine, src: gl::GLenum, dst: gl::GLenum) {
    unsafe { (e.cgl.gl.BlendFuncSeparate)(src, dst, src, dst) };
}
