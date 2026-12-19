//! Ops.Gl.Meshes.TextMesh_*: text as a mesh of glyph quads on a font atlas. The browser draws glyphs with
//! canvas 2D fillText; here the font is found by family name in the system font folders and rasterized with
//! ab_glyph (see fonts.rs). Layout follows the JavaScript ops step by step, so glyph positions and atlas
//! coordinates match; only the anti-aliasing of the glyph edges differs.

mod text_atlas;
mod text_mesh;

pub(crate) use text_atlas::Atlas;

use crate::ops::Registry;
use text_mesh::{text_mesh_v2, text_mesh_v3};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Meshes.TextMesh_v2", text_mesh_v2);
    r.insert("Ops.Gl.Meshes.TextMesh_v3", text_mesh_v3);
}
