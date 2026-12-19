//! Rendering the scene's nodes: lookup, transforms (with animation), drawing a node and its children.

use crate::cgl::Cgl;
use crate::glm::{self};
use super::*;

impl Gltf {
    /// gltf.getNodes(name)
    pub fn find_nodes(&self, name: &str) -> Vec<usize> {
        (0..self.nodes.len()).filter(|&i| self.nodes[i].name == name).collect()
    }

    /// node.unHide() for all nodes
    pub fn unhide_all(&mut self) {
        for n in &mut self.nodes {
            n.hidden = false;
        }
    }

    /// node.transform(cgl): applies the node matrix, or the animated one at gltf.time, and remembers
    /// the absolute one
    pub fn transform(&mut self, cgl: &mut Cgl, i: usize) {
        let t = self.time;
        self.transform_at(cgl, i, t);
    }

    /// node.transform(cgl, _time)
    pub fn transform_at(&mut self, cgl: &mut Cgl, i: usize, time: f64) {
        let n = &mut self.nodes[i];
        if n.anim_trans.is_none() && n.anim_rot.is_none() && n.anim_scale.is_none() {
            cgl.transform_model(&n.mat);
            n.anim_mat = None;
        } else {
            let mut m = glm::identity();
            if let Some(tr) = n.anim_trans.as_ref() {
                let v = [0, 1, 2].map(|k| tr.anims.get(k).map_or(f64::NAN, |a| a.value_at(time)) as f32);
                m = glm::translate(&m, v);
            } else if let Some(t) = n.translation {
                m = glm::translate(&m, t);
            }
            if let Some(rt) = n.anim_rot.as_ref() {
                let q = if rt.easing == laterna_algo_keyframes::easing::ABSOLUTE {
                    [0, 1, 2, 3].map(|k| rt.anims.get(k).map_or(f64::NAN, |a| a.value_at(time)) as f32)
                } else {
                    slerp_quaternion(time, &rt.anims)
                };
                m = glm::multiply(&m, &from_quat(q));
            } else if let Some(r) = n.rotation {
                m = glm::multiply(&m, &from_quat(r));
            }
            if let Some(sc) = n.anim_scale.as_ref() {
                let v = [0, 1, 2].map(|k| sc.anims.get(k).map_or(f64::NAN, |a| a.value_at(time)) as f32);
                m = glm::scale(&m, v);
            } else if let Some(s) = n.scale {
                m = glm::scale(&m, s);
            }
            cgl.transform_model(&m);
            n.anim_mat = Some(m);
        }
        if let Some(w) = n.anim_weights.as_ref() {
            n.weights.resize(w.anims.len(), 0.0);
            for (k, a) in w.anims.iter().enumerate() {
                n.weights[k] = a.value_at(time);
            }
        }
        n.abs_mat = cgl.m_matrix;
    }

    /// setAnimAction(name) on every node (updateAnimation)
    pub fn set_anim_action(&mut self, name: &str) {
        for n in &mut self.nodes {
            n.set_anim_action(name);
        }
    }

    /// node.render(cgl, dontTransform, dontDrawMesh, ignoreMaterial, ignoreChilds, drawHidden)
    #[allow(clippy::too_many_arguments)]
    pub fn render_node(&mut self, cgl: &mut Cgl, i: usize, dont_transform: bool, dont_draw_mesh: bool, ignore_material: bool, ignore_childs: bool, draw_hidden: bool) {
        if !dont_transform {
            cgl.push_model_matrix();
        }
        // "if (!dontTransform || this.skinRenderer) this.transform(cgl, _time)"
        if !dont_transform || self.nodes[i].skin.is_some() {
            self.transform(cgl, i);
        }
        if self.v5 && self.nodes[i].needs_sort {
            // children.sort((a, b) => nodes[a].order - nodes[b].order) (stable)
            let mut ch = std::mem::take(&mut self.nodes[i].children);
            ch.sort_by(|&a, &b| {
                let o = |k: usize| self.nodes.get(k).map_or(f64::NAN, |n| n.order);
                (o(a) - o(b)).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
            });
            self.nodes[i].children = ch;
            self.nodes[i].needs_sort = false;
        }
        let hidden = self.nodes[i].hidden;
        if !hidden || draw_hidden {
            if let (Some(m), false) = (self.nodes[i].mesh, dont_draw_mesh) {
                // node.weights exist once animWeights played
                let weights = self.nodes[i].anim_weights.as_ref().map(|_| self.nodes[i].weights.clone());
                let skin = self.nodes[i].skin.map(|_| i);
                if self.v5 {
                    let inst = self.nodes[i].instancer.clone().map(|v| (i, v));
                    self.render_mesh_group_v5(cgl, m, ignore_material, inst, weights, skin);
                } else {
                    self.render_mesh_group(cgl, m, ignore_material, weights, skin);
                }
            }
        }
        if !ignore_childs && !hidden {
            for k in 0..self.nodes[i].children.len() {
                let c = self.nodes[i].children[k];
                if c < self.nodes.len() {
                    self.render_node(cgl, c, dont_transform, dont_draw_mesh, ignore_material, ignore_childs, draw_hidden);
                }
            }
        }
        if !dont_transform {
            cgl.pop_model_matrix();
        }
    }

    pub fn dispose(&mut self, cgl: &Cgl) {
        for g in &mut self.meshes {
            for p in &mut g.prims {
                if let Some(mut m) = p.mesh.take() {
                    m.dispose(&cgl.gl);
                }
            }
        }
    }
}
