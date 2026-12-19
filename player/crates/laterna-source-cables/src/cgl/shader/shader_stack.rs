//! The shaders of a `Cgl`: added, pushed and popped around the ops that draw with them, compiled when changed.

use super::definition::{Shader, ShaderId};
use super::super::*;

impl Cgl {
    pub fn add_shader(&mut self, s: Shader) -> ShaderId {
        self.shaders.push(s);
        self.shaders.len() - 1
    }

    pub fn push_shader(&mut self, s: ShaderId) {
        self.shader_stack.push(s);
    }

    pub fn pop_shader(&mut self) {
        self.shader_stack.pop();
    }

    /// cgl.getDefaultShader()
    pub fn default_shader(&self) -> ShaderId {
        self.simple_shader
    }

    pub fn current_shader(&self) -> ShaderId {
        *self.shader_stack.last().unwrap_or(&self.simple_shader)
    }

    /// shader.compile() outside of a draw (ShaderModifier compiles the original before copying)
    pub fn compile_shader(&mut self, id: ShaderId) {
        let s = &mut self.shaders[id];
        s.compile(&self.gl, &mut self.programs);
        if let Some(e) = s.compile_error.take() {
            self.errors.push(e);
        }
    }
}
