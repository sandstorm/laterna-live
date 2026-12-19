//! Ops.Gl.MeshInstancer_v2

use std::rc::Rc;
use crate::cgl::{Mesh, ShaderId, ShaderModule, Stage, UniformValue, attribute_slot};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm::DEG2RAD;
use crate::glm;
use crate::ops::gl::geometry::{array, drop_mesh, geometry, new_mesh};
use crate::shadermod::module_prefix;
use super::instancing::{at, set_num_instances};

const INSTANCER_V2_HEAD: &str = "\nUNI float do_instancing;\nUNI float MOD_scale;\n#ifdef INSTANCING\n   IN mat4 instMat;\n   OUT mat4 instModelMat;\n#endif\n";

const INSTANCER_V2_BODY: &str = "\n#ifdef INSTANCING\n    mMatrix*=instMat;\n    pos.xyz*=MOD_scale;\n#endif\n\n";

struct MeshInstancerV2 {
    geom: PortId,
    scale: PortId,
    do_limit: PortId,
    limit: PortId,
    translates: PortId,
    scales: PortId,
    rot: PortId,
    out_num: PortId,
    mesh: Option<Mesh>,
    /// the shader the module was added to, and the module's prefix
    shader: Option<ShaderId>,
    module: Option<String>,
    num: usize,
    has_matrices: bool,
    recalc: bool,
}

pub fn mesh_instancer_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    let (geom, scale) = (b.in_object("geom"), b.in_float("Scale", 1.0));
    let (do_limit, limit) = (b.in_bool("Limit Instances", false), b.in_float("Limit", 100.0));
    b.hide(limit); // updateLimit(): hidePort while "Limit Instances" is off
    Box::new(MeshInstancerV2 {
        geom,
        scale,
        do_limit,
        limit,
        translates: b.in_array("positions"),
        scales: b.in_array("Scale Array"),
        rot: b.in_array("Rotations"),
        out_num: b.out_number("Num"),
        mesh: None,
        shader: None,
        module: None,
        num: 0,
        has_matrices: false,
        recalc: true,
    })
}

impl MeshInstancerV2 {
    fn remove_module(&mut self, e: &mut Engine) {
        if let (Some(s), Some(prefix)) = (self.shader, &self.module) {
            let s = &mut e.cgl.shaders[s];
            s.toggle_define("INSTANCING", false);
            s.remove_modules(prefix);
            self.shader = None;
        }
    }

    fn setup_array(&mut self, e: &mut Engine) {
        let Some(mut mesh) = self.mesh.take() else { return };
        let transforms = array(e, self.translates).unwrap_or_else(|| Rc::new(vec![0.0; 3]));
        let num = transforms.len() / 3;
        self.num = num;
        let scales = array(e, self.scales);
        let rot_arr = array(e, self.rot);
        let mut matrices = Vec::with_capacity(num * 16);
        for i in 0..num {
            let mut m = glm::translate(&glm::identity(), [at(&transforms, i * 3), at(&transforms, i * 3 + 1), at(&transforms, i * 3 + 2)].map(|v| v as f32));
            if let Some(r) = &rot_arr {
                m = glm::rotate_x(&m, at(r, i * 3) * DEG2RAD);
                m = glm::rotate_y(&m, at(r, i * 3 + 1) * DEG2RAD);
                m = glm::rotate_z(&m, at(r, i * 3 + 2) * DEG2RAD);
            }
            m = match &scales {
                Some(s) if s.len() > i => glm::scale(&m, [at(s, i * 3), at(s, i * 3 + 1), at(s, i * 3 + 2)].map(|v| v as f32)),
                _ => glm::scale(&m, [1.0, 1.0, 1.0]),
            };
            matrices.extend_from_slice(&m);
        }
        // matrixArray.length <= 1 stops rendering
        self.has_matrices = matrices.len() > 1;
        set_num_instances(e, &mut mesh, num as f64);
        mesh.set_instanced(&e.cgl.gl, attribute_slot("instMat").unwrap(), &matrices, 16);
        e.cgl.state.vao = 0;
        self.mesh = Some(mesh);
        self.recalc = false;
    }
}

impl Op for MeshInstancerV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.geom {
            drop_mesh(e, &mut self.mesh);
            if let Some(g) = geometry(e, self.geom) {
                self.mesh = Some(new_mesh(e, &g));
                self.recalc = true;
            }
        } else if [self.rot, self.translates, self.scales].contains(&p) {
            self.recalc = true;
        } else if p == self.do_limit {
            e.ports[self.limit].hidden = !e.bool(self.do_limit);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.mesh.is_none() {
            return;
        }
        if self.recalc {
            self.setup_array(e);
        }
        if self.recalc || !self.has_matrices {
            return;
        }
        let cur = e.cgl.current_shader();
        if self.shader != Some(cur) {
            self.remove_module(e);
            self.shader = Some(cur);
            let s = &mut e.cgl.shaders[cur];
            if !s.has_define("INSTANCING") {
                let prefix = module_prefix();
                s.add_module(ShaderModule {
                    title: "Ops.Gl.MeshInstancer_v2".into(),
                    name: "MODULE_VERTEX_POSITION".into(),
                    priority: -2,
                    src_head_vert: INSTANCER_V2_HEAD.into(),
                    src_body_vert: INSTANCER_V2_BODY.into(),
                    prefix: prefix.clone(),
                    ..Default::default()
                });
                s.define("INSTANCING", "");
                s.add_uniform(Stage::Undeclared, &format!("{prefix}scale"), UniformValue::F1(1.0));
                self.module = Some(prefix);
            }
        }
        if let Some(prefix) = &self.module {
            let v = e.num(self.scale) as f32;
            e.cgl.shaders[cur].set_uniform(&format!("{prefix}scale"), UniformValue::F1(v));
        }
        let n = if e.bool(self.do_limit) { (self.num as f64).min(e.num(self.limit)) } else { self.num as f64 };
        let mut mesh = self.mesh.take().unwrap();
        set_num_instances(e, &mut mesh, n);
        e.set_num(self.out_num, mesh.instances as f64);
        if mesh.instances > 0 {
            e.cgl.draw(&mesh);
        }
        self.mesh = Some(mesh);
    }
}
