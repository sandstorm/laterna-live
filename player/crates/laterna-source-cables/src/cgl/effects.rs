//! Texture effects (CGL.TextureEffect): the target an effect op draws into, and its ping-pong between passes.

use crate::cgl::{Geometry, Mesh};
use crate::glm;
use super::context::Cgl;

impl Cgl {
    /// TextureEffect.continueEffect (called by startEffect)
    pub fn effect_begin(&mut self, target_w: i32, target_h: i32) {
        self.push_depth_test(false);
        self.push_model_matrix();
        self.push_p_matrix();
        self.push_viewport(0, 0, target_w, target_h);
        self.set_projection(glm::perspective(45.0, target_w as f64 / target_h as f64, 0.1, 1100.0));
        self.push_p_matrix();
        self.set_projection(glm::identity());
        self.push_view_matrix();
        self.set_view(glm::identity());
        self.push_model_matrix();
        self.m_matrix = glm::identity();
    }

    /// TextureEffect.endEffect
    pub fn effect_end(&mut self) {
        self.pop_depth_test();
        self.pop_model_matrix();
        self.pop_p_matrix();
        self.pop_model_matrix();
        self.pop_view_matrix();
        self.pop_p_matrix();
        self.pop_viewport();
    }

    /// currentTextureEffect.bind(): render into the effect's current target
    pub fn effect_bind(&mut self) {
        let fb = self.current_effect.as_ref().map(|e| e.borrow().bind_target_fb());
        if let Some(fb) = fb {
            self.push_framebuffer(fb);
        }
    }

    /// currentTextureEffect.finish(): full-screen pass with the current shader, then swap
    pub fn effect_finish(&mut self) {
        if self.effect_mesh.is_none() {
            // MESHES.getSimpleRect
            let g = Geometry {
                vertices: vec![1.0, 1.0, 0.0, -1.0, 1.0, 0.0, 1.0, -1.0, 0.0, -1.0, -1.0, 0.0],
                tex_coords: vec![1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0],
                normals: vec![0.0; 12],
                indices: vec![0, 1, 2, 2, 1, 3],
                ..Default::default()
            };
            self.effect_mesh = Some(Mesh::new(&self.gl, &g));
            self.state.vao = 0;
        }
        let mesh = self.effect_mesh.take().unwrap();
        self.draw(&mesh);
        self.effect_mesh = Some(mesh);
        self.pop_framebuffer();
        if let Some(e) = &self.current_effect {
            e.borrow_mut().after_pass();
        }
    }
}
