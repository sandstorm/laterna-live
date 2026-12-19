//! Texture units, and the black and empty textures CGL keeps.

use laterna_base_gl::{self as gl, GLuint};
use super::context::Cgl;

impl Cgl {
    /// cgl.setTexture(slot, tex)
    pub fn set_texture(&self, slot: u32, tex: GLuint) {
        unsafe {
            (self.gl.ActiveTexture)(gl::TEXTURE0 + slot);
            (self.gl.BindTexture)(gl::TEXTURE_2D, tex);
        }
    }

    /// end of cgl.renderStart (after the next-frame callbacks): unbind all texture slots
    pub fn reset_texture_units(&self) {
        unsafe {
            for i in 0..16 {
                (self.gl.ActiveTexture)(gl::TEXTURE0 + i);
                (self.gl.BindTexture)(gl::TEXTURE_2D, 0);
            }
            (self.gl.ActiveTexture)(gl::TEXTURE0);
        }
    }

    /// CGL.Texture.getBlackTexture: 8x8 opaque black, nearest, repeat
    pub fn black_texture(&self) -> std::rc::Rc<crate::texture::Texture> {
        use crate::texture::*;
        self.black_texture
            .get_or_init(|| {
                let px: Vec<u8> = (0..8 * 8).flat_map(|_| [0, 0, 0, 255]).collect();
                Texture::new(&self.gl, 8, 8, Filter::Nearest, Wrap::Repeat, PixelFormat::Rgba8, Some(&px))
            })
            .clone()
    }

    /// CGL.Texture.getEmptyTexture: 8x8 transparent black, nearest, repeat
    pub fn empty_texture(&self) -> std::rc::Rc<crate::texture::Texture> {
        use crate::texture::*;
        self.empty_texture.get_or_init(|| Texture::new(&self.gl, 8, 8, Filter::Nearest, Wrap::Repeat, PixelFormat::Rgba8, Some(&[0u8; 8 * 8 * 4]))).clone()
    }
}
