//! Image file textures: Ops.Gl.Texture_v3 (current), Ops.Gl.Texture_v2, Ops.Gl.ValidTexture, and the
//! helpers that find, decode and upload image files.
//! Files load synchronously when the File port changes; the browser loads asynchronously,
//! but the conformance protocol waits for loading to finish before the first frame.
//! Live (`Engine::background_loading`), a file set while the patch runs is read and decoded on a thread; the last
//! texture stays until it is there.

mod image_file;
mod texture;
mod texture_data;
mod valid_texture;

pub(crate) use image_file::{decode, resolve_asset, upload};
pub(crate) use texture_data::{filter_of, flip_rows, hdr_format, to_u8, wrap_of};

use crate::ops::Registry;
use texture::{texture_v2, texture_v3};
use valid_texture::valid_texture;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Texture_v2", texture_v2);
    r.insert("Ops.Gl.Texture_v3", texture_v3);
    r.insert("Ops.Gl.ValidTexture", valid_texture);
}
