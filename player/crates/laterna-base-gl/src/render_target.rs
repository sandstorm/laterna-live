//! An offscreen colour texture with a depth buffer: what a patch renders into, what the mixer and the packer read.

use crate::{self as gl, Gl, GLuint};

/// An offscreen colour texture + depth buffer that a patch renders into.
pub struct RenderTarget {
    pub fbo: GLuint,
    pub texture: GLuint,
    depth: GLuint,
}

impl RenderTarget {
    pub fn new(g: &Gl, width: i32, height: i32) -> Result<RenderTarget, String> {
        unsafe {
            let (mut fbo, mut tex, mut depth) = (0, 0, 0);
            (g.GenTextures)(1, &mut tex);
            (g.BindTexture)(gl::TEXTURE_2D, tex);
            (g.TexImage2D)(gl::TEXTURE_2D, 0, gl::RGBA8 as i32, width, height, 0, gl::RGBA, gl::UNSIGNED_BYTE, std::ptr::null());
            for (p, v) in [(gl::TEXTURE_MIN_FILTER, gl::NEAREST), (gl::TEXTURE_MAG_FILTER, gl::NEAREST), (gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE), (gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE)] {
                (g.TexParameteri)(gl::TEXTURE_2D, p, v);
            }
            (g.GenFramebuffers)(1, &mut fbo);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, tex, 0);
            (g.GenRenderbuffers)(1, &mut depth);
            (g.BindRenderbuffer)(gl::RENDERBUFFER, depth);
            (g.RenderbufferStorage)(gl::RENDERBUFFER, gl::DEPTH24_STENCIL8, width, height);
            (g.FramebufferRenderbuffer)(gl::FRAMEBUFFER, gl::DEPTH_STENCIL_ATTACHMENT, gl::RENDERBUFFER, depth);
            if (g.CheckFramebufferStatus)(gl::FRAMEBUFFER) != gl::FRAMEBUFFER_COMPLETE {
                return Err("layer framebuffer incomplete".into());
            }
            Ok(RenderTarget { fbo, texture: tex, depth })
        }
    }

    pub fn delete(&self, g: &Gl) {
        unsafe {
            (g.DeleteFramebuffers)(1, &self.fbo);
            (g.DeleteTextures)(1, &self.texture);
            (g.DeleteRenderbuffers)(1, &self.depth);
        }
    }
}
