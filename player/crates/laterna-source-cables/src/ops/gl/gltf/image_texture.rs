use crate::engine::Engine;
use crate::ops::gl::textures::texture::{decode, upload};
use crate::texture::{Filter, Texture, Wrap};

/// An encoded image as an RGBA8 texture (see `decode`). Returns (texture, w, h).
pub fn image_texture(e: &mut Engine, bytes: &[u8], filter: Filter, wrap: Wrap, flip: bool, premultiply: bool) -> Result<(std::rc::Rc<Texture>, usize, usize), String> {
    let img = laterna_base_gl::without_turn(|| decode(bytes, flip, premultiply))?;
    Ok((upload(e, &img, filter, wrap), img.width as usize, img.height as usize))
}
