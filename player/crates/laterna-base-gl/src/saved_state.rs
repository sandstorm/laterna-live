//! The GL state a pass of ours (pack, cut) changes, taken before and restored after, so cached engine state stays true.

use crate::{self as gl, GLenum, GLint, GLuint, Gl};

const FRAMEBUFFER_BINDING: GLenum = 0x8CA6;
const CURRENT_PROGRAM: GLenum = 0x8B8D;
const VERTEX_ARRAY_BINDING: GLenum = 0x85B5;
const ACTIVE_TEXTURE: GLenum = 0x84E0;
const TEXTURE_BINDING_2D: GLenum = 0x8069;
const VIEWPORT: GLenum = 0x0BA2;

/// The GL state a pass of ours (pack, cut) changes.
pub(crate) struct Saved {
    ints: [GLint; 5],
    viewport: [GLint; 4],
    caps: [u8; 4],
}

impl Saved {
    pub(crate) fn take(g: &Gl) -> Saved {
        let mut ints = [0; 5];
        let mut viewport = [0; 4];
        unsafe {
            for (i, p) in [FRAMEBUFFER_BINDING, CURRENT_PROGRAM, VERTEX_ARRAY_BINDING, ACTIVE_TEXTURE].into_iter().enumerate() {
                (g.GetIntegerv)(p, &mut ints[i]);
            }
            (g.ActiveTexture)(gl::TEXTURE0);
            (g.GetIntegerv)(TEXTURE_BINDING_2D, &mut ints[4]);
            (g.GetIntegerv)(VIEWPORT, viewport.as_mut_ptr());
            let caps = [gl::BLEND, gl::DEPTH_TEST, gl::CULL_FACE, gl::SCISSOR_TEST].map(|c| (g.IsEnabled)(c));
            Saved { ints, viewport, caps }
        }
    }

    pub(crate) fn restore(&self, g: &Gl) {
        unsafe {
            (g.BindTexture)(gl::TEXTURE_2D, self.ints[4] as GLuint);
            (g.ActiveTexture)(self.ints[3] as GLenum);
            (g.BindVertexArray)(self.ints[2] as GLuint);
            (g.UseProgram)(self.ints[1] as GLuint);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, self.ints[0] as GLuint);
            let [x, y, w, h] = self.viewport;
            (g.Viewport)(x, y, w, h);
            for (cap, on) in [gl::BLEND, gl::DEPTH_TEST, gl::CULL_FACE, gl::SCISSOR_TEST].into_iter().zip(self.caps) {
                if on != 0 { (g.Enable)(cap) } else { (g.Disable)(cap) }
            }
        }
    }
}
