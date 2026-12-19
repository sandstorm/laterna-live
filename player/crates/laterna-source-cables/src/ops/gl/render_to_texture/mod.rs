//! Ops.Gl.RenderToTexture_v3 (with a CGL.Framebuffer2 port) and the old Ops.Gl.Render2Texture.

mod render2texture;
mod render_to_texture;

use crate::ops::Registry;
use render2texture::render2texture;
use render_to_texture::render_to_texture_v3;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Render2Texture", render2texture);
    r.insert("Ops.Gl.RenderToTexture_v3", render_to_texture_v3);
}
