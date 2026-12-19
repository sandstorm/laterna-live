//! The GL state `Drawer::draw` changes, read before and put back after, so a caller's state is as it was.

use laterna_base_gl::{self as gl, GLenum, GLint, GLuint, Gl};

const FRAMEBUFFER_BINDING: GLenum = 0x8CA6;
const VIEWPORT: GLenum = 0x0BA2;
const CURRENT_PROGRAM: GLenum = 0x8B8D;
const VERTEX_ARRAY_BINDING: GLenum = 0x85B5;
const ACTIVE_TEXTURE: GLenum = 0x84E0;
const TEXTURE_BINDING_2D: GLenum = 0x8069;

/// The capabilities the conversion turns off
pub(super) const CAPABILITIES: [GLenum; 4] = [gl::BLEND, gl::DEPTH_TEST, gl::SCISSOR_TEST, gl::CULL_FACE];

/// GL state `draw` changes, put back afterwards
pub(super) struct Saved {
    framebuffer: GLint,
    viewport: [GLint; 4],
    program: GLint,
    vertex_array: GLint,
    active_texture: GLint,
    /// `CAPABILITIES` on or off
    enabled: [bool; 4],
    /// the 2D textures of units 0..4
    textures: [GLint; 4],
}

impl Saved {
    pub(super) fn take(g: &Gl) -> Saved {
        let mut saved = Saved {
            framebuffer: 0,
            viewport: [0; 4],
            program: 0,
            vertex_array: 0,
            active_texture: 0,
            enabled: [false; 4],
            textures: [0; 4],
        };
        unsafe {
            (g.GetIntegerv)(FRAMEBUFFER_BINDING, &mut saved.framebuffer);
            (g.GetIntegerv)(VIEWPORT, saved.viewport.as_mut_ptr());
            (g.GetIntegerv)(CURRENT_PROGRAM, &mut saved.program);
            (g.GetIntegerv)(VERTEX_ARRAY_BINDING, &mut saved.vertex_array);
            (g.GetIntegerv)(ACTIVE_TEXTURE, &mut saved.active_texture);
            for (unit, texture) in saved.textures.iter_mut().enumerate() {
                (g.ActiveTexture)(gl::TEXTURE0 + unit as GLenum);
                (g.GetIntegerv)(TEXTURE_BINDING_2D, texture);
            }
            saved.enabled = CAPABILITIES.map(|c| (g.IsEnabled)(c) != 0);
        }
        saved
    }

    /// `rect`: unbind rectangle textures too
    pub(super) fn restore(&self, g: &Gl, rect: bool) {
        unsafe {
            for (unit, &texture) in self.textures.iter().enumerate() {
                (g.ActiveTexture)(gl::TEXTURE0 + unit as GLenum);
                (g.BindTexture)(gl::TEXTURE_2D, texture as GLuint);
                if rect {
                    (g.BindTexture)(laterna_base_gl::external::TEXTURE_RECTANGLE, 0);
                }
            }
            (g.ActiveTexture)(self.active_texture as GLenum);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, self.framebuffer as GLuint);
            let [x, y, width, height] = self.viewport;
            (g.Viewport)(x, y, width, height);
            (g.UseProgram)(self.program as GLuint);
            (g.BindVertexArray)(self.vertex_array as GLuint);
            for (capability, &on) in CAPABILITIES.iter().zip(&self.enabled) {
                if on {
                    (g.Enable)(*capability);
                }
            }
        }
    }
}
