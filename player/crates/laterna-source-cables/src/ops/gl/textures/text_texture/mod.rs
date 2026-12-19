//! Ops.Gl.Textures.TextTexture (v1 ... _v6): text drawn into a texture like canvas 2D fillText. The font
//! is found by family name in the system font folders and rasterized with ab_glyph (see fonts.rs).

mod canvas;
mod line_breaks;
mod text_drawing;
mod text_texture;
mod text_texture_v3;
mod text_texture_v5;
mod text_texture_v6;

pub(crate) use text_drawing::simple_rect;

use crate::ops::Registry;
use text_texture::{text_texture_v1, text_texture_v2};
use text_texture_v3::{text_texture_v3, text_texture_v4};
use text_texture_v5::text_texture_v5;
use text_texture_v6::text_texture_v6;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Textures.TextTexture_v2", text_texture_v2);
    r.insert("Ops.Gl.Textures.TextTexture_v3", text_texture_v3);
    r.insert("Ops.Gl.Textures.TextTexture_v4", text_texture_v4);
    r.insert("Ops.Gl.Textures.TextTexture_v5", text_texture_v5);
    r.insert("Ops.Gl.Textures.TextTexture_v6", text_texture_v6);
    r.insert("Ops.Gl.Textures.TextTexture", text_texture_v1);
}
