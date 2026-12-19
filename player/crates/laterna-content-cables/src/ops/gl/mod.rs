//! Ops.Gl.* and Ops.Graphics.*: rendering ops on the CGL layer (`crate::cgl`).

pub(crate) mod canvas;
pub(crate) mod framebuffer;
pub(crate) mod geometry;
pub(crate) mod gltf;
pub(crate) mod image_compose;
pub(crate) mod main_loop;
pub(crate) mod matrix;
pub(crate) mod meshes;
pub(crate) mod pbr;
pub(crate) mod phong;
pub(crate) mod render_geometry;
pub(crate) mod render_to_texture;
pub(crate) mod shader;
pub(crate) mod shader_effects;
pub(crate) mod state;
pub(crate) mod texture_effects;
pub(crate) mod textures;

use crate::ops::Registry;

pub(crate) fn register(r: &mut Registry) {
    canvas::register(r);
    geometry::register(r);
    gltf::register(r);
    image_compose::register(r);
    main_loop::register(r);
    matrix::register(r);
    meshes::register(r);
    pbr::register(r);
    phong::register(r);
    render_geometry::register(r);
    render_to_texture::register(r);
    shader::register(r);
    shader_effects::register(r);
    state::register(r);
    texture_effects::register(r);
    textures::register(r);
}
