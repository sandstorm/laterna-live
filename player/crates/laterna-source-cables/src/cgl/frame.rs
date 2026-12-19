//! Frame start and end (renderStart / renderEnd) and clearing.

use laterna_base_gl::{self as gl};
use crate::cgl::BLEND_NORMAL;
use crate::glm;
use super::context::Cgl;

impl Cgl {
    /// cgl.renderStart (MainLoop): default GL state, viewport, matrix stacks, simple shader.
    pub fn render_start(&mut self) {
        let gl = &self.gl;
        // Another patch (mixer layer) may have used the context in between.
        self.state.program = 0;
        self.state.vao = 0;
        self.state.p_state += 1;
        self.state.v_state += 1;
        unsafe {
            (gl.BindFramebuffer)(gl::FRAMEBUFFER, self.target_fbo);
            (gl.Enable)(gl::DEPTH_TEST);
            (gl.DepthMask)(1);
            (gl.DepthFunc)(gl::LEQUAL);
            (gl.CullFace)(gl::BACK);
            (gl.Disable)(gl::CULL_FACE);
            (gl.Viewport)(0, 0, self.width as i32, self.height as i32);
            // BLEND_NORMAL, not premultiplied
            (gl.Enable)(gl::BLEND);
            (gl.BlendEquationSeparate)(gl::FUNC_ADD, gl::FUNC_ADD);
            (gl.BlendFuncSeparate)(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA, gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
        }
        // cables passes 45 straight to mat4.perspective, which takes radians.
        self.p_matrix = glm::perspective(45.0, self.width as f64 / self.height as f64, 0.1, 1000.0);
        self.m_matrix = glm::translate(&glm::identity(), [0.0, 0.0, 0.0]);
        self.v_matrix = glm::translate(&glm::identity(), [0.0, 0.0, -2.0]);
        self.p_stack.clear();
        self.m_stack.clear();
        self.v_stack.clear();
        self.shader_stack.clear();
        self.shader_stack.push(self.simple_shader);
        self.viewport = [0, 0, self.width as i32, self.height as i32];
        self.viewport_stack.clear();
        self.depth_test_stack = vec![true];
        self.depth_write_stack = vec![true];
        self.depth_func_stack = vec![gl::LEQUAL];
        self.blend_stack = vec![true];
        self.blend_mode_stack = vec![(BLEND_NORMAL, false)];
        self.cull_stack = vec![false];
        self.cull_facing_stack = vec![gl::BACK];
        self.fb_stack = vec![self.target_fbo];
        self.current_effect = None;
    }

    pub fn render_end(&mut self) {
        self.shader_stack.clear();
    }

    pub fn clear(&self, r: f32, g: f32, b: f32, a: f32, depth: bool) {
        unsafe {
            (self.gl.ClearColor)(r, g, b, a);
            (self.gl.Clear)(gl::COLOR_BUFFER_BIT | if depth { gl::DEPTH_BUFFER_BIT } else { 0 });
        }
    }
}
