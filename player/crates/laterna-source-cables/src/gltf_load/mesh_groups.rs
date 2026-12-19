//! Drawing a node's mesh group (v4 and v5 material handling, instancing).

use std::rc::Rc;
use crate::cgl::{Cgl, Mesh, UniformValue};
use super::*;

impl Gltf {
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
