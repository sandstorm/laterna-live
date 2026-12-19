//! Ops.Gl.Textures.* and the texture ops at Ops.Gl.*.

pub(crate) mod array_to_texture;
pub(crate) mod color_texture;
pub(crate) mod copy_texture;
pub(crate) mod gradient_texture;
pub(crate) mod text_texture;
pub(crate) mod texture;
#[cfg(feature = "video")]
pub(crate) mod video_texture;

use crate::ops::Registry;

pub(crate) fn register(r: &mut Registry) {
    array_to_texture::register(r);
    color_texture::register(r);
    copy_texture::register(r);
    gradient_texture::register(r);
    text_texture::register(r);
    texture::register(r);
    #[cfg(feature = "video")]
    video_texture::register(r);
}
