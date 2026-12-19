use std::rc::Rc;
use laterna_base_gl::{GLuint, Gl};
use crate::engine::Engine;
use crate::glm;
use crate::ops::gl::matrix::camera::look_at;
use crate::texture::{Filter, Texture, Wrap};
use laterna_base_gl as gl;

/// Clears the bound target as WebGL's lazy initialisation would have: colour 0, depth 1.
fn clear_like_new(e: &mut Engine) {
    e.cgl.push_depth_write(true);
    e.cgl.clear(0.0, 0.0, 0.0, 0.0, true);
    e.cgl.pop_depth_write();
}

// CGL.CubemapFramebuffer (RGBA8 cubemap texture, DEPTH_COMPONENT16 renderbuffer), "clear": false
/// face, lookAt direction, up (cubemapProperties)
const FACES: [([f64; 3], [f64; 3]); 6] = [
    ([1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
    ([-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
    ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, -1.0, 0.0], [0.0, 0.0, -1.0]),
    ([0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
    ([0.0, 0.0, -1.0], [0.0, -1.0, 0.0]),
];

pub(super) struct CubemapFb {
    gl: Gl,
    fb: GLuint,
    depth_rb: GLuint,
    pub(super) tex: Rc<Texture>,
    size: i32,
    filter: Filter,
    wrap: Wrap,
}

impl Drop for CubemapFb {
    fn drop(&mut self) {
        self.delete_buffers();
    }
}

impl CubemapFb {
    pub(super) fn new(g: &Gl, size: f64, filter: Filter, wrap: Wrap) -> CubemapFb {
        let mut c = CubemapFb { gl: *g, fb: 0, depth_rb: 0, tex: Texture::new_cube(g, 8, filter, wrap), size: 8, filter, wrap };
        c.set_size(size);
        c
    }

    fn delete_buffers(&mut self) {
        unsafe {
            if self.fb != 0 {
                (self.gl.DeleteFramebuffers)(1, &self.fb);
                (self.gl.DeleteRenderbuffers)(1, &self.depth_rb);
            }
        }
        self.fb = 0;
    }

    /// setSize: a new framebuffer, depth renderbuffer and cubemap texture
    pub(super) fn set_size(&mut self, size: f64) {
        self.delete_buffers();
        let s = size.floor() as i32;
        // CubemapTexture.setSize: a size <= 0 becomes 8
        let tex_size = if s <= 0 { 8 } else { s };
        self.size = s.max(1);
        self.tex = Texture::new_cube(&self.gl, tex_size, self.filter, self.wrap);
        let g = self.gl;
        unsafe {
            (g.GenFramebuffers)(1, &mut self.fb);
            (g.GenRenderbuffers)(1, &mut self.depth_rb);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, self.fb);
            (g.BindRenderbuffer)(gl::RENDERBUFFER, self.depth_rb);
            (g.RenderbufferStorage)(gl::RENDERBUFFER, gl::DEPTH_COMPONENT16, self.size, self.size);
            (g.FramebufferRenderbuffer)(gl::FRAMEBUFFER, gl::DEPTH_ATTACHMENT, gl::RENDERBUFFER, self.depth_rb);
            (g.BindRenderbuffer)(gl::RENDERBUFFER, 0);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, 0);
        }
    }

    pub(super) fn render_start(&self, e: &mut Engine) {
        e.cgl.push_framebuffer(self.fb);
        e.cgl.push_viewport(0, 0, self.size, self.size);
    }

    /// renderStartCubemapFace .. renderEndCubemapFace around `draw`: the face as colour attachment,
    /// camera at the origin looking along the face direction, 90 degree perspective
    pub(super) fn render_face(&self, e: &mut Engine, i: usize, draw: impl FnOnce(&mut Engine)) {
        e.cgl.push_model_matrix();
        e.cgl.push_view_matrix();
        e.cgl.push_p_matrix();
        unsafe {
            (self.gl.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_CUBE_MAP_POSITIVE_X + i as u32, self.tex.tex, 0);
            (self.gl.FramebufferRenderbuffer)(gl::FRAMEBUFFER, gl::DEPTH_ATTACHMENT, gl::RENDERBUFFER, self.depth_rb);
        }
        clear_like_new(e);
        let (dir, up) = FACES[i];
        e.cgl.set_model(glm::identity());
        e.cgl.set_view(look_at([0.0; 3], dir, up));
        e.cgl.set_projection(glm::perspective(std::f64::consts::PI / 180.0 * 90.0, 1.0, 0.1, 1000.0));
        draw(e);
        e.cgl.pop_p_matrix();
        e.cgl.pop_model_matrix();
        e.cgl.pop_view_matrix();
    }

    pub(super) fn render_end(&self, e: &mut Engine) {
        e.cgl.pop_framebuffer();
        e.cgl.pop_viewport();
        if self.filter == Filter::Mipmap {
            self.tex.update_mipmap();
            unsafe { (self.gl.BindTexture)(gl::TEXTURE_CUBE_MAP, 0) };
        }
    }
}
