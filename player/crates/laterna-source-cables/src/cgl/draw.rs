//! Drawing a mesh with the current shader.

use laterna_base_gl::{self as gl};
use crate::cgl::Mesh;
use super::context::Cgl;

impl Cgl {
    /// mesh.render(cgl.getShader())
    pub fn draw(&mut self, mesh: &Mesh) {
        if self.skip_draws {
            return;
        }
        let id = self.current_shader();
        let (p, v, m) = (self.p_matrix, self.v_matrix, self.m_matrix);
        let shader = &mut self.shaders[id];
        let ok = shader.bind(id, &self.gl, &mut self.state, &mut self.programs, &p, &v, &m);
        if let Some(e) = shader.compile_error.take() {
            self.errors.push(e);
        }
        if !ok {
            return;
        }
        let prim = shader.prim.or(mesh.prim).unwrap_or(gl::TRIANGLES);
        // shader.wireframe: draw the unindexed copy with barycentric coordinates
        let wire;
        let mesh = if shader.wireframe && mesh.instances == 0 {
            if mesh.wire.borrow().is_none() {
                self.state.vao = 0; // building it binds VAOs
            }
            wire = mesh.wireframe(&self.gl);
            wire.as_deref().unwrap_or(mesh)
        } else {
            mesh
        };
        unsafe {
            if self.state.vao != mesh.vao {
                (self.gl.BindVertexArray)(mesh.vao);
                self.state.vao = mesh.vao;
            }
            if mesh.instances > 0 && mesh.indexed {
                (self.gl.DrawElementsInstanced)(prim, mesh.count, gl::UNSIGNED_INT, std::ptr::null(), mesh.instances);
            } else if mesh.instances > 0 {
                (self.gl.DrawArraysInstanced)(prim, 0, mesh.count, mesh.instances);
            } else if mesh.indexed {
                (self.gl.DrawElements)(prim, mesh.count, gl::UNSIGNED_INT, std::ptr::null());
            } else {
                (self.gl.DrawArrays)(prim, 0, mesh.count);
            }
        }
    }
}
