//! A pass's target buffer: two textures (what the passes read, what this pass writes), swapped after the pass;
//! a persistent one keeps what it drew from frame to frame.

use laterna_base_gl::{self as gl, GLuint, Gl};

use crate::doc;
use crate::texture::texture;
use crate::Isf;

/// A pass target: two textures (what the passes read, what this pass writes), swapped after it is drawn.
pub(crate) struct Target {
    pub(crate) name: String,
    pub(crate) read: GLuint,
    pub(crate) write: GLuint,
    pub(crate) fbo: GLuint,
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) persistent: bool,
}

impl Target {
    pub(crate) fn delete(&self, g: &Gl) {
        unsafe {
            (g.DeleteTextures)(2, [self.read, self.write].as_ptr());
            (g.DeleteFramebuffers)(1, &self.fbo);
        }
    }

    /// After its pass: what it wrote becomes what the next passes read. A persistent buffer keeps what it drew:
    /// the next frame draws over a copy of it.
    pub(crate) fn swap(&mut self, g: &Gl) {
        std::mem::swap(&mut self.read, &mut self.write);
        if self.persistent {
            unsafe {
                (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, self.fbo);
                (g.FramebufferTexture2D)(gl::READ_FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, self.read, 0);
                (g.BindTexture)(gl::TEXTURE_2D, self.write);
                (g.CopyTexSubImage2D)(gl::TEXTURE_2D, 0, 0, 0, 0, 0, self.w, self.h);
            }
        }
    }
}

impl Isf {
    /// The target `name` at (w, h), made (again) when its size changed.
    pub(crate) fn target(&mut self, name: &str, w: i32, h: i32, float: bool, persistent: bool) -> usize {
        if let Some(k) = self.targets.iter().position(|t| t.name == name) {
            if (self.targets[k].w, self.targets[k].h) == (w, h) {
                return k;
            }
            self.targets.remove(k).delete(&self.g);
        }
        let g = &self.g;
        let (mut read, mut write) = (texture(g, w, h, float, None), texture(g, w, h, float, None));
        let mut fbo = 0;
        unsafe {
            (g.GenFramebuffers)(1, &mut fbo);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, write, 0);
            if float && (g.CheckFramebufferStatus)(gl::FRAMEBUFFER) != gl::FRAMEBUFFER_COMPLETE {
                // no float render targets here: 8 bit
                (g.DeleteTextures)(2, [read, write].as_ptr());
                read = texture(g, w, h, false, None);
                write = texture(g, w, h, false, None);
                self.log.push(format!("{}: no float buffers here, 8 bit", name));
            }
            // both start transparent black
            for t in [read, write] {
                (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, t, 0);
                (g.ClearColor)(0.0, 0.0, 0.0, 0.0);
                (g.Clear)(gl::COLOR_BUFFER_BIT);
            }
        }
        self.targets.push(Target { name: name.to_string(), read, write, fbo, w, h, persistent });
        self.targets.len() - 1
    }

    /// A pass's size: its expressions against the render size and the float inputs.
    pub(crate) fn pass_size(&self, k: usize) -> (i32, i32) {
        let p = &self.doc.passes[k];
        let var = |n: &str| match n {
            "WIDTH" => Some(self.w as f64),
            "HEIGHT" => Some(self.h as f64),
            _ => self.values.get(n).and_then(|v| v.as_f64()),
        };
        let size = |e: &Option<String>, full: i32| match e {
            Some(e) => match doc::eval(e, &var) {
                Ok(v) if v.is_finite() => (v.round() as i32).clamp(1, 8192),
                _ => full,
            },
            None => full,
        };
        (size(&p.width, self.w), size(&p.height, self.h))
    }
}
