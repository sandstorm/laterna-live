//! Ops.Gl.Meshes.* and Ops.Graphics.Meshes.*. Geometry is built exactly like the JavaScript ops (same vertex
//! order and texture coordinates) so shaders that use texCoord or the vertex index see the same input.

pub(crate) mod cables_logo;
pub(crate) mod circle;
pub(crate) mod common;
pub(crate) mod cube;
pub(crate) mod geometry_to_texture;
pub(crate) mod grid;
pub(crate) mod lines;
pub(crate) mod point_cloud;
pub(crate) mod rectangle;
pub(crate) mod sphere;
pub(crate) mod text_mesh;

use crate::ops::Registry;

pub(crate) fn register(r: &mut Registry) {
    cables_logo::register(r);
    circle::register(r);
    cube::register(r);
    geometry_to_texture::register(r);
    grid::register(r);
    lines::register(r);
    point_cloud::register(r);
    rectangle::register(r);
    sphere::register(r);
    text_mesh::register(r);
}
