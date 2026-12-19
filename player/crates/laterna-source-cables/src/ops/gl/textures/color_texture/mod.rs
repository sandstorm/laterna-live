//! Ops.Gl.Textures.ColorTexture and NoiseTexture.

mod color_texture;
mod noise_texture;

use crate::ops::Registry;
use color_texture::color_texture;
use noise_texture::noise_texture;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Textures.ColorTexture", color_texture);
    r.insert("Ops.Gl.Textures.NoiseTexture", noise_texture);
}
