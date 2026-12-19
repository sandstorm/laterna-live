//! The context's state stacks (cgl.pushViewPort, pushDepthTest, pushBlend, pushGlFrameBuffer, ...) and
//! matrix stacks, and the GL state it tracks to skip redundant calls.

use super::*;
use laterna_base_gl::{self as gl, GLuint};
use crate::glm::{self, Mat4, Vec3};

/// GL state the context tracks to skip redundant calls.
#[derive(Default)]
pub struct GlState {
    pub program: GLuint,
    pub vao: GLuint,
    /// Bumped whenever the projection / view matrix changes.
    pub p_state: u64,
    pub v_state: u64,
    /// Which shader last uploaded uniforms to each program.
    pub uniform_owner: std::collections::HashMap<GLuint, ShaderId>,
}

/// CONSTANTS.BLEND_MODES
pub const BLEND_NONE: u8 = 0;
pub const BLEND_NORMAL: u8 = 1;
pub const BLEND_ADD: u8 = 2;
pub const BLEND_SUB: u8 = 3;
pub const BLEND_MUL: u8 = 4;

impl Cgl {
    // -- state stacks (cgl.pushViewPort, pushDepthTest, pushBlend, pushGlFrameBuffer) ----------

    pub fn push_viewport(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.viewport_stack.push(self.viewport);
        self.set_viewport([x, y, w, h]);
    }
    pub fn pop_viewport(&mut self) {
        if let Some(v) = self.viewport_stack.pop() {
            self.set_viewport(v);
        }
    }
    pub fn set_viewport(&mut self, v: [i32; 4]) {
        self.viewport = v;
        unsafe { (self.gl.Viewport)(v[0], v[1], v[2], v[3]) };
    }
    pub fn push_depth_test(&mut self, on: bool) {
        self.depth_test_stack.push(on);
        unsafe { if on { (self.gl.Enable)(gl::DEPTH_TEST) } else { (self.gl.Disable)(gl::DEPTH_TEST) } }
    }
    pub fn pop_depth_test(&mut self) {
        self.depth_test_stack.pop();
        let on = *self.depth_test_stack.last().unwrap_or(&true);
        unsafe { if on { (self.gl.Enable)(gl::DEPTH_TEST) } else { (self.gl.Disable)(gl::DEPTH_TEST) } }
    }
    /// cgl.pushDepthWrite: gl.depthMask
    pub fn push_depth_write(&mut self, on: bool) {
        self.depth_write_stack.push(on);
        unsafe { (self.gl.DepthMask)(on as u8) };
    }
    pub fn pop_depth_write(&mut self) {
        self.depth_write_stack.pop();
        let on = *self.depth_write_stack.last().unwrap_or(&true);
        unsafe { (self.gl.DepthMask)(on as u8) };
    }
    /// cgl.pushDepthFunc: gl.depthFunc
    pub fn push_depth_func(&mut self, f: gl::GLenum) {
        self.depth_func_stack.push(f);
        unsafe { (self.gl.DepthFunc)(f) };
    }
    pub fn pop_depth_func(&mut self) {
        self.depth_func_stack.pop();
        let f = *self.depth_func_stack.last().unwrap_or(&gl::LEQUAL);
        unsafe { (self.gl.DepthFunc)(f) };
    }
    /// cgl.pushBlendMode(BLEND_NORMAL, premultiplied)
    pub fn push_blend_mode_normal(&mut self, premultiplied: bool) {
        self.push_blend_mode(BLEND_NORMAL, premultiplied);
    }
    /// cgl.pushBlendMode(mode, premul): also pushBlend(mode != BLEND_NONE)
    pub fn push_blend_mode(&mut self, mode: u8, premultiplied: bool) {
        self.blend_mode_stack.push((mode, premultiplied));
        self.push_blend(mode != BLEND_NONE);
        self.apply_blend_mode(mode, premultiplied);
    }
    pub fn pop_blend_mode(&mut self) {
        self.blend_mode_stack.pop();
        self.pop_blend();
        if let Some(&(mode, pm)) = self.blend_mode_stack.last() {
            self.apply_blend_mode(mode, pm);
        }
    }
    /// cgl._setBlendMode (gl.blendEquation(e) / gl.blendFunc(a, b) are the separate calls with equal pairs)
    fn apply_blend_mode(&self, mode: u8, premul: bool) {
        use gl::*;
        let (eq, f) = match (mode, premul) {
            (BLEND_ADD, true) => (FUNC_ADD, [ONE, ONE, ONE, ONE]),
            (BLEND_ADD, false) => (FUNC_ADD, [SRC_ALPHA, ONE, SRC_ALPHA, ONE]),
            (BLEND_SUB, true) => (FUNC_ADD, [ZERO, ZERO, ONE_MINUS_SRC_COLOR, ONE_MINUS_SRC_ALPHA]),
            (BLEND_SUB, false) => (FUNC_ADD, [ZERO, ONE_MINUS_SRC_COLOR, ZERO, ONE_MINUS_SRC_COLOR]),
            (BLEND_MUL, true) => (FUNC_ADD, [ZERO, SRC_COLOR, ZERO, SRC_ALPHA]),
            (BLEND_MUL, false) => (FUNC_ADD, [ZERO, SRC_COLOR, ZERO, SRC_COLOR]),
            (BLEND_NORMAL, true) => (FUNC_ADD, [ONE, ONE_MINUS_SRC_ALPHA, ONE, ONE_MINUS_SRC_ALPHA]),
            (BLEND_NORMAL, false) => (FUNC_ADD, [SRC_ALPHA, ONE_MINUS_SRC_ALPHA, ONE, ONE_MINUS_SRC_ALPHA]),
            _ => return, // BLEND_NONE leaves the functions alone
        };
        unsafe {
            (self.gl.BlendEquationSeparate)(eq, eq);
            (self.gl.BlendFuncSeparate)(f[0], f[1], f[2], f[3]);
        }
    }
    /// cgl.pushCullFace
    pub fn push_cull_face(&mut self, on: bool) {
        self.cull_stack.push(on);
        unsafe { if on { (self.gl.Enable)(gl::CULL_FACE) } else { (self.gl.Disable)(gl::CULL_FACE) } }
    }
    pub fn pop_cull_face(&mut self) {
        self.cull_stack.pop();
        let on = *self.cull_stack.last().unwrap_or(&false);
        unsafe { if on { (self.gl.Enable)(gl::CULL_FACE) } else { (self.gl.Disable)(gl::CULL_FACE) } }
    }
    /// cgl.pushCullFaceFacing
    pub fn push_cull_face_facing(&mut self, face: gl::GLenum) {
        self.cull_facing_stack.push(face);
        unsafe { (self.gl.CullFace)(face) };
    }
    pub fn pop_cull_face_facing(&mut self) {
        self.cull_facing_stack.pop();
        if let Some(&f) = self.cull_facing_stack.last() {
            unsafe { (self.gl.CullFace)(f) };
        }
    }
    pub fn push_blend(&mut self, on: bool) {
        self.blend_stack.push(on);
        unsafe { if on { (self.gl.Enable)(gl::BLEND) } else { (self.gl.Disable)(gl::BLEND) } }
    }
    pub fn pop_blend(&mut self) {
        self.blend_stack.pop();
        let on = *self.blend_stack.last().unwrap_or(&false);
        unsafe { if on { (self.gl.Enable)(gl::BLEND) } else { (self.gl.Disable)(gl::BLEND) } }
    }
    pub fn push_framebuffer(&mut self, fb: GLuint) {
        self.fb_stack.push(fb);
        unsafe { (self.gl.BindFramebuffer)(gl::FRAMEBUFFER, fb) };
    }
    /// binds the framebuffer on top of the stack again (after a raw bind)
    pub fn rebind_framebuffer(&self) {
        let fb = *self.fb_stack.last().unwrap_or(&self.target_fbo);
        unsafe { (self.gl.BindFramebuffer)(gl::FRAMEBUFFER, fb) };
    }
    /// Pops and binds the framebuffer below (cgl.popGlFrameBuffer + bindFramebuffer).
    pub fn pop_framebuffer(&mut self) {
        self.fb_stack.pop();
        let fb = *self.fb_stack.last().unwrap_or(&self.target_fbo);
        unsafe { (self.gl.BindFramebuffer)(gl::FRAMEBUFFER, fb) };
    }
    pub fn set_projection(&mut self, p: Mat4) {
        self.p_matrix = p;
        self.state.p_state += 1;
    }
    pub fn set_view(&mut self, v: Mat4) {
        self.v_matrix = v;
        self.state.v_state += 1;
    }

    pub fn push_model_matrix(&mut self) {
        self.m_stack.push(self.m_matrix);
    }
    pub fn set_model(&mut self, m: Mat4) {
        self.m_matrix = m;
    }
    pub fn pop_model_matrix(&mut self) {
        if let Some(m) = self.m_stack.pop() {
            self.m_matrix = m;
        }
    }
    pub fn push_view_matrix(&mut self) {
        self.v_stack.push(self.v_matrix);
    }
    pub fn pop_view_matrix(&mut self) {
        if let Some(m) = self.v_stack.pop() {
            self.v_matrix = m;
            self.state.v_state += 1;
        }
    }
    pub fn push_p_matrix(&mut self) {
        self.p_stack.push(self.p_matrix);
    }
    pub fn pop_p_matrix(&mut self) {
        if let Some(m) = self.p_stack.pop() {
            self.p_matrix = m;
            self.state.p_state += 1;
        }
    }
    pub fn transform_model(&mut self, t: &Mat4) {
        self.m_matrix = glm::multiply(&self.m_matrix, t);
    }
    pub fn scale_model(&mut self, v: Vec3) {
        self.m_matrix = glm::scale(&self.m_matrix, v);
    }
}
