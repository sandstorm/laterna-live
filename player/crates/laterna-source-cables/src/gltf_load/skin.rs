//! Skinning: the joint matrices set before a skinned mesh draws, and reset after.

use crate::cgl::{Cgl, UniformValue};
use crate::glm::{self, Mat4};
use super::*;

impl Gltf {
    /// GltfSkin.renderStart: bone matrices (joint node's last absolute matrix * inverse bind matrix) on
    /// the node's "skin" module, identity model matrix while the mesh draws
    pub(super) fn skin_start(&mut self, cgl: &mut Cgl, n: usize) {
        let Some(si) = self.nodes[n].skin else { return };
        let (joints, inv) = &self.skins[si];
        let mut mats = vec![0.0f32; joints.len() * 16];
        for (i, &j) in joints.iter().enumerate() {
            let ib: Mat4 = std::array::from_fn(|k| inv.get(i * 16 + k).copied().unwrap_or(f32::NAN));
            let abs = self.nodes.get(j).map_or(glm::identity(), |nd| nd.abs_mat);
            mats[i * 16..i * 16 + 16].copy_from_slice(&glm::multiply(&abs, &ib));
        }
        let num = joints.len();
        let md = self.nodes[n].skin_mod.get_or_insert_with(|| {
            let mut m = crate::shadermod::ShaderModifier::new();
            m.add_module(crate::shadermod::ModuleDef {
                title: "skin".into(),
                name: "MODULE_VERTEX_POSITION",
                priority: -2,
                src_head_vert: shader!("ops/Ops.Gl.GLTF.GltfScene_v4/att_skin_head.vert").into(),
                src_body_vert: shader!("ops/Ops.Gl.GLTF.GltfScene_v4/att_skin.vert").into(),
                ..Default::default()
            });
            m.add_uniform(crate::cgl::Stage::Undeclared, "MOD_boneMats", UniformValue::M4Arr(vec![]));
            m
        });
        // set before bind: the first draw with a material (frame 1) gets the empty array, collapsing the mesh
        md.set_uniform_copies(cgl, "MOD_boneMats", UniformValue::M4Arr(mats));
        md.define("SKIN_NUM_BONES", &num.to_string());
        md.bind(cgl);
        cgl.push_model_matrix();
        cgl.m_matrix = glm::identity();
    }

    /// GltfSkin.renderFinish
    pub(super) fn skin_finish(&mut self, cgl: &mut Cgl, n: usize) {
        cgl.pop_model_matrix();
        if let Some(md) = self.nodes[n].skin_mod.as_mut() {
            md.unbind(cgl);
        }
    }
}
