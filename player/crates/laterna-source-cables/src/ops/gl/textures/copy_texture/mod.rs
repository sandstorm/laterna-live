//! Ops.Gl.Textures.CopyTexture*, SwitchTextures_v2 and Ops.Gl.TextureColorPick.

mod copy_texture;
mod copy_texture_v1;
mod switch_textures;
mod texture_color_pick;

use crate::ops::Registry;
use copy_texture::copy_texture_v3;
use copy_texture_v1::copy_texture_v1;
use switch_textures::switch_textures_v2;
use texture_color_pick::texture_color_pick;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.TextureColorPick", texture_color_pick);
    r.insert("Ops.Gl.Textures.CopyTexture_v3", copy_texture_v3);
    r.insert("Ops.Gl.Textures.CopyTexture", copy_texture_v1);
    r.insert("Ops.Gl.Textures.SwitchTextures_v2", switch_textures_v2);
}
