//! Drawing the scene: node transforms and animation time, mesh groups, skins, instancing.

use super::*;
use crate::cgl::{Cgl, Mesh, UniformValue};
use crate::glm::{self, Mat4};
use std::rc::Rc;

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
            if let Some(tr) = n.anim_trans.as_mut() {
                let v = [0, 1, 2].map(|k| tr.anims.get_mut(k).map_or(f64::NAN, |a| a.value_at(time)) as f32);
                m = glm::translate(&m, v);
            } else if let Some(t) = n.translation {
                m = glm::translate(&m, t);
            }
            if let Some(rt) = n.anim_rot.as_mut() {
                let q = if rt.easing == laterna_algo_keyframes::easing::ABSOLUTE {
                    [0, 1, 2, 3].map(|k| rt.anims.get_mut(k).map_or(f64::NAN, |a| a.value_at(time)) as f32)
                } else {
                    slerp_quaternion(time, &mut rt.anims)
                };
                m = glm::multiply(&m, &from_quat(q));
            } else if let Some(r) = n.rotation {
                m = glm::multiply(&m, &from_quat(r));
            }
            if let Some(sc) = n.anim_scale.as_mut() {
                let v = [0, 1, 2].map(|k| sc.anims.get_mut(k).map_or(f64::NAN, |a| a.value_at(time)) as f32);
                m = glm::scale(&m, v);
            } else if let Some(s) = n.scale {
                m = glm::scale(&m, s);
            }
            cgl.transform_model(&m);
            n.anim_mat = Some(m);
        }
        if let Some(w) = n.anim_weights.as_mut() {
            n.weights.resize(w.anims.len(), 0.0);
            for (k, a) in w.anims.iter_mut().enumerate() {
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

    /// gltfMesh.render (v5): the material's shader from gltf.shaders, or with "Use Material Properties"
    /// the GltfMaterial bound to the current shader's materialPropUniforms around the draw
    pub(super) fn render_mesh_group_v5(&mut self, cgl: &mut Cgl, m: usize, ignore_material: bool, inst: Option<(usize, Rc<Vec<f32>>)>, weights: Option<Vec<f64>>, skin: Option<usize>) {
        for k in 0..self.meshes[m].prims.len() {
            let p = &mut self.meshes[m].prims[k];
            if p.mesh.is_none() {
                p.mesh = Some(p.create_mesh(cgl));
            }
            let mat = p.material;
            let assigned = mat.and_then(|i| self.shaders.get(&i).copied());
            let use_mat = !ignore_material && assigned.is_some();
            if let (true, Some(s)) = (use_mat, assigned) {
                cgl.push_shader(s);
            }
            if let Some(n) = skin {
                self.skin_start(cgl, n);
            }
            // GltfInstancer.renderStart / reset: the instance matrices go onto the mesh when another
            // instancer (or none) used it last; the "gltfinstancer" module multiplies mMatrix by instMat
            let p = &mut self.meshes[m].prims[k];
            let key = inst.as_ref().map(|(n, _)| *n);
            if p.inst_key != key {
                if let Some(mesh) = p.mesh.as_mut() {
                    match &inst {
                        Some((_, mats)) => {
                            mesh.set_instanced(&cgl.gl, crate::cgl::attribute_slot("instMat").unwrap(), mats, 16);
                            set_num_instances(cgl, mesh, (mats.len() / 16) as i32);
                            p.inst_key = key;
                        }
                        // reset() only acts on a mesh an instancer used
                        None if p.inst_key.is_some() => {
                            set_num_instances(cgl, mesh, 0);
                            p.inst_key = None;
                        }
                        None => {}
                    }
                }
            }
            if let Some(w) = &weights {
                self.meshes[m].prims[k].weights = Some(w.clone());
            }
            let morphed = self.meshes[m].prims[k].morph_start(cgl, true);
            if inst.is_some() {
                let md = self.inst_mod.get_or_insert_with(|| {
                    let mut md = crate::shadermod::ShaderModifier::new();
                    md.add_module(crate::shadermod::ModuleDef {
                        title: "gltfinstancer".into(),
                        name: "MODULE_VERTEX_POSITION",
                        priority: -2,
                        src_head_vert: "IN mat4 instMat;\n".into(),
                        src_body_vert: "mMatrix*=instMat;\n".into(),
                        ..Default::default()
                    });
                    md
                });
                md.bind(cgl);
            }
            let bind = self.use_mat_props && assigned.is_none() && mat.is_some_and(|i| i < self.materials.len());
            let cur = cgl.current_shader();
            if bind {
                self.bind_material(cgl, mat.unwrap(), cur);
            }
            if let Some(mesh) = &self.meshes[m].prims[k].mesh {
                cgl.draw(mesh);
            }
            if bind {
                self.unbind_material(cgl, mat.unwrap(), cur);
            }
            if inst.is_some() {
                if let Some(md) = self.inst_mod.as_mut() {
                    md.unbind(cgl);
                }
            }
            if morphed {
                self.meshes[m].prims[k].morph_finish(cgl);
            }
            if let Some(n) = skin {
                self.skin_finish(cgl, n);
            }
            if use_mat {
                cgl.pop_shader();
            }
        }
    }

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

    /// gltfMeshGroup.render -> gltfMesh.render (v4): the material's shader from gltf.shaders, or with
    /// "Use Material Properties" the glTF colour/metalness/roughness on the current shader's uniforms
    pub(super) fn render_mesh_group(&mut self, cgl: &mut Cgl, m: usize, ignore_material: bool, weights: Option<Vec<f64>>, skin: Option<usize>) {
        if self.v5 {
            return self.render_mesh_group_v5(cgl, m, ignore_material, None, weights, skin);
        }
        let use_props = self.use_mat_props;
        for k in 0..self.meshes[m].prims.len() {
            let p = &mut self.meshes[m].prims[k];
            if p.mesh.is_none() {
                p.mesh = Some(p.create_mesh(cgl));
            }
            let assigned = p.material.and_then(|i| self.shaders.get(&i).copied());
            let use_mat = !ignore_material && assigned.is_some();
            if let (true, Some(s)) = (use_mat, assigned) {
                cgl.push_shader(s);
            }
            // meshGroup: skinRenderer.renderStart after the material shader, before gltfMesh.render
            if let Some(n) = skin {
                self.skin_start(cgl, n);
            }
            let p = &mut self.meshes[m].prims[k];
            let cur = cgl.current_shader();
            let [diff_u, metal_u, rough_u] = cgl.shaders[cur].gltf_props;
            if assigned.is_none() && use_props {
                let s = &mut cgl.shaders[cur];
                if let (Some(u), Some(d)) = (diff_u, p.mat_diffuse) {
                    if let Some(UniformValue::F4(v)) = s.uniform_value(u) {
                        p.orig_diffuse = Some(*v);
                    }
                    s.set_uniform(u, UniformValue::F4(d));
                }
                if let Some(u) = metal_u {
                    match p.mat_metal {
                        Some(v) => {
                            if let Some(UniformValue::F1(o)) = s.uniform_value(u) {
                                p.orig_metal = Some(*o);
                            }
                            s.set_uniform(u, UniformValue::F1(v));
                        }
                        None => s.set_uniform(u, UniformValue::F1(0.0)),
                    }
                }
                if let Some(u) = rough_u {
                    match p.mat_rough {
                        Some(v) => {
                            if let Some(UniformValue::F1(o)) = s.uniform_value(u) {
                                p.orig_rough = Some(*o);
                            }
                            s.set_uniform(u, UniformValue::F1(v));
                        }
                        None => s.set_uniform(u, UniformValue::F1(0.0)),
                    }
                }
            }
            if let Some(w) = &weights {
                p.weights = Some(w.clone());
            }
            let morphed = p.morph_start(cgl, false);
            if let Some(mesh) = &p.mesh {
                cgl.draw(mesh);
            }
            if morphed {
                p.morph_finish(cgl);
            }
            if use_props {
                // setMatProps: restore (an undefined original leaves the uniform as it is)
                let s = &mut cgl.shaders[cur];
                if let (Some(u), Some(_), Some(o)) = (diff_u, p.mat_diffuse, p.orig_diffuse) {
                    s.set_uniform(u, UniformValue::F4(o));
                }
                if let (Some(u), Some(o)) = (metal_u, p.orig_metal) {
                    s.set_uniform(u, UniformValue::F1(o));
                }
                if let (Some(u), Some(o)) = (rough_u, p.orig_rough) {
                    s.set_uniform(u, UniformValue::F1(o));
                }
            }
            if let Some(n) = skin {
                self.skin_finish(cgl, n);
            }
            if use_mat {
                cgl.pop_shader();
            }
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

/// mesh.setNumInstances(n): instanceIndex 0..n when the count changes
pub(super) fn set_num_instances(cgl: &mut Cgl, mesh: &mut Mesh, n: i32) {
    if mesh.instances != n {
        mesh.instances = n;
        let idx: Vec<f32> = (0..n).map(|i| i as f32).collect();
        mesh.set_instanced(&cgl.gl, crate::cgl::attribute_slot("instanceIndex").unwrap(), &idx, 1);
    }
    cgl.state.vao = 0;
}
