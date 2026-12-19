use std::rc::Rc;
use crate::engine::Engine;
use crate::ops::gl::textures::texture::{flip_rows, to_u8};
use crate::texture::{Filter, PixelFormat, Texture, Wrap};

/// The default matcap of MatCapMaterial / _v3: 16x16 grey ramp (CGL.defaultTextureMap).
pub(super) fn default_matcap(e: &mut Engine, wrap: Wrap) -> Rc<Texture> {
    let mut px = vec![0u8; 256 * 4];
    for x in 0..16 {
        for y in 0..16 {
            let c = (y * 16) as f64 * (1f64).min((x as f64 + y as f64 / 3.0) / 8.0);
            let i = (x + y * 16) * 4;
            px[i] = to_u8(c);
            px[i + 1] = to_u8(c);
            px[i + 2] = to_u8(c);
            px[i + 3] = 255;
        }
    }
    let tex = Texture::new(&e.cgl.gl, 16, 16, Filter::Linear, wrap, PixelFormat::Rgba8, Some(&flip_rows(&px, 16 * 4)));
    e.cgl.state.vao = 0;
    tex
}
