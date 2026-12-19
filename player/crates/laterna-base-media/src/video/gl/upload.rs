//! A picture in memory uploaded plane by plane into textures that are kept between frames (allocated again only when
//! a plane's size or format changes). 16-bit samples go up as pairs of bytes; the shader puts them together.

use std::ffi::c_void;

use laterna_base_gl::{self as gl, GLenum, GLint, GLuint};

use super::Drawer;
use crate::video::picture::{Layout, MemoryPicture};

const UNPACK_ROW_LENGTH: GLenum = 0x0CF2;
const R8: GLenum = 0x8229;
const RG8: GLenum = 0x822B;
const RED: GLenum = 0x1903;
const RG: GLenum = 0x8227;

/// a plane texture kept between frames (reallocated when the size or format changes)
#[derive(Default)]
pub(super) struct PlaneTexture {
    pub(super) tex: GLuint,
    /// width, height, internal format
    shape: (usize, usize, GLenum),
}

/// Internal format and format for a texel of `bytes` bytes
fn formats(bytes: usize) -> Result<(GLenum, GLenum), String> {
    match bytes {
        1 => Ok((R8, RED)),
        2 => Ok((RG8, RG)),
        4 => Ok((gl::RGBA8, gl::RGBA)),
        n => Err(format!("video: {n} bytes a texel")),
    }
}

/// Nearest texels (the shader interpolates chroma itself), clamped at the edges
const PARAMETERS: [(GLenum, GLint); 4] = [
    (gl::TEXTURE_MIN_FILTER, gl::NEAREST),
    (gl::TEXTURE_MAG_FILTER, gl::NEAREST),
    (gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE),
    (gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE),
];

impl Drawer {
    /// Uploads the picture's planes into the kept textures, bound to units 0..
    pub(super) fn upload(&mut self, m: &MemoryPicture) -> Result<Layout, String> {
        let g = self.gl;
        let l = m.layout;
        unsafe {
            (g.PixelStorei)(gl::UNPACK_ALIGNMENT, 1);
            for i in 0..l.planes() {
                let (w, h) = l.plane_size(i, m.width, m.height);
                // bytes a texel: 16-bit samples go up as pairs of bytes
                let texel = l.components(i) * l.bytes as usize;
                let (internal_format, format) = formats(texel)?;
                let plane = m.plane(i);
                if plane.stride % texel != 0 || plane.data.len() < plane.stride * (h - 1) + w * texel {
                    return Err("video: a plane smaller than the picture".into());
                }
                let pixels = plane.data.as_ptr() as *const c_void;
                let t = &mut self.planes[i];
                (g.ActiveTexture)(gl::TEXTURE0 + i as GLenum);
                if t.tex == 0 {
                    (g.GenTextures)(1, &mut t.tex);
                }
                (g.BindTexture)(gl::TEXTURE_2D, t.tex);
                (g.PixelStorei)(UNPACK_ROW_LENGTH, (plane.stride / texel) as GLint);
                let (wi, hi) = (w as i32, h as i32);
                if t.shape != (w, h, internal_format) {
                    let internal = internal_format as GLint;
                    (g.TexImage2D)(gl::TEXTURE_2D, 0, internal, wi, hi, 0, format, gl::UNSIGNED_BYTE, pixels);
                    for (parameter, value) in PARAMETERS {
                        (g.TexParameteri)(gl::TEXTURE_2D, parameter, value);
                    }
                    t.shape = (w, h, internal_format);
                } else {
                    (g.TexSubImage2D)(gl::TEXTURE_2D, 0, 0, 0, wi, hi, format, gl::UNSIGNED_BYTE, pixels);
                }
            }
            (g.PixelStorei)(UNPACK_ROW_LENGTH, 0);
        }
        Ok(l)
    }
}
