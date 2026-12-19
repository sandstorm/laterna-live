//! Ops.Gl.MeshInstancer_v4

use std::rc::Rc;
use crate::cgl::{Mesh, Stage, UniformValue, attribute_slot};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm::DEG2RAD;
use crate::glm;
use crate::ops::gl::geometry::{array, drop_mesh, geometry, new_mesh};
use crate::shadermod::{ModuleDef, ShaderModifier};
use super::instancing::{at, from_quat, normal_rotation, set_num_instances};

struct MeshInstancerV4 {
    geom: PortId,
    scale: PortId,
    do_limit: PortId,
    limit: PortId,
    translates: PortId,
    scales: PortId,
    rot: PortId,
    rot_meth: PortId,
    billboarding: PortId,
    blend_mode: PortId,
    colors: PortId,
    tex_coords: PortId,
    trigger: PortId,
    out_num: PortId,
    modifier: ShaderModifier,
    mesh: Option<Mesh>,
    num: usize,
    inst_colors: Vec<f32>,
    inst_tex_coords: Vec<f32>,
    array_changed_color: bool,
    array_changed_tex_coords: bool,
    recalc: bool,
    needs_update_defines: bool,
}

pub fn mesh_instancer_v4(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    let mut op = MeshInstancerV4 {
        geom: b.in_object("geom"),
        scale: b.in_float("Scale", 1.0),
        do_limit: b.in_bool("Limit Instances", false),
        limit: b.in_float("Limit", 100.0),
        translates: b.in_array("positions"),
        scales: b.in_array("Scale Array"),
        rot: b.in_array("Rotations"),
        rot_meth: b.in_string("Rotation Type", "Euler"),
        billboarding: b.in_string("Billboarding", "Off"),
        blend_mode: b.in_string("Material blend mode", "Multiply"),
        colors: b.in_array("Colors"),
        tex_coords: b.in_array("TexCoords"),
        trigger: b.out_trigger("Trigger Out"),
        out_num: b.out_number("Num"),
        modifier: ShaderModifier::new(),
        mesh: None,
        num: 0,
        inst_colors: vec![],
        inst_tex_coords: vec![],
        array_changed_color: true,
        array_changed_tex_coords: true,
        recalc: true,
        needs_update_defines: true,
    };
    let m = &mut op.modifier;
    m.toggle_define("INSTANCING", true);
    m.add_module(ModuleDef {
        title: "Ops.Gl.MeshInstancer_v4".into(),
        name: "MODULE_VERTEX_POSITION",
        priority: -2,
        src_head_vert: shader!("ops/Ops.Gl.MeshInstancer_v4/att_instancer_head.vert").into(),
        src_body_vert: shader!("ops/Ops.Gl.MeshInstancer_v4/att_instancer_body.vert").into(),
        ..Default::default()
    });
    m.add_module(ModuleDef {
        title: "Ops.Gl.MeshInstancer_v4".into(),
        name: "MODULE_VERTEX_MODELVIEW",
        src_body_vert: shader!("ops/Ops.Gl.MeshInstancer_v4/att_billboard.vert").into(),
        ..Default::default()
    });
    m.add_module(ModuleDef {
        title: "Ops.Gl.MeshInstancer_v4".into(),
        name: "MODULE_COLOR",
        priority: -2,
        src_head_frag: shader!("ops/Ops.Gl.MeshInstancer_v4/att_instancer_head.frag").into(),
        src_body_frag: shader!("ops/Ops.Gl.MeshInstancer_v4/att_instancer_body.frag").into(),
        ..Default::default()
    });
    m.add_uniform(Stage::Vert, "MOD_scale", UniformValue::F1(1.0));
    Box::new(op)
}

impl MeshInstancerV4 {
    fn update_defines(&mut self, e: &Engine) {
        let bb = e.get(self.billboarding).as_str();
        let blend = e.get(self.blend_mode).as_str();
        let m = &mut self.modifier;
        m.toggle_define("BILLBOARDING", bb != "Off");
        m.toggle_define("BILLBOARDING_CYLINDRIC", bb == "Cylindrical");
        m.toggle_define("COLORIZE_INSTANCES", e.bool(self.colors));
        m.toggle_define("TEXCOORDS_INSTANCES", e.bool(self.tex_coords));
        m.toggle_define("BLEND_MODE_MULTIPLY", blend == "Multiply");
        m.toggle_define("BLEND_MODE_ADD", blend == "Add");
        m.toggle_define("BLEND_MODE_NONE", blend == "Normal");
        self.needs_update_defines = false;
    }

    fn setup_array(&mut self, e: &mut Engine) {
        if self.mesh.is_none() {
            return;
        }
        let transforms = array(e, self.translates).unwrap_or_else(|| Rc::new(vec![0.0; 3]));
        let num = transforms.len() / 3;
        self.num = num;
        if self.needs_update_defines {
            self.update_defines(e);
        }
        let col_arr = array(e, self.colors);
        let tc_arr = array(e, self.tex_coords);
        let scales = array(e, self.scales);
        let rot_arr = array(e, self.rot);
        let meth = e.get(self.rot_meth).as_str();

        if self.inst_colors.len() != num * 4 {
            self.array_changed_color = true;
            self.inst_colors = vec![0.0; num * 4];
        }
        if self.inst_tex_coords.len() != num * 4 {
            self.array_changed_tex_coords = true;
            self.inst_tex_coords = vec![0.0; num * 4];
        }
        let mut matrices = Vec::with_capacity(num * 16);
        for i in 0..num {
            let mut m = glm::translate(&glm::identity(), [at(&transforms, i * 3), at(&transforms, i * 3 + 1), at(&transforms, i * 3 + 2)].map(|v| v as f32));
            if let Some(r) = &rot_arr {
                match meth.as_str() {
                    "Quaternions" => m = glm::multiply(&m, &from_quat([at(r, i * 4), at(r, i * 4 + 1), at(r, i * 4 + 2), at(r, i * 4 + 3)])),
                    "Normals" => m = glm::multiply(&m, &normal_rotation([at(r, i * 3), at(r, i * 3 + 1), at(r, i * 3 + 2)])),
                    _ => {}
                }
                if meth == "Euler" {
                    m = glm::rotate_x(&m, at(r, i * 3) * DEG2RAD);
                    m = glm::rotate_y(&m, at(r, i * 3 + 1) * DEG2RAD);
                    m = glm::rotate_z(&m, at(r, i * 3 + 2) * DEG2RAD);
                }
            }
            if self.array_changed_color {
                if let Some(c) = &col_arr {
                    for k in 0..4 {
                        self.inst_colors[i * 4 + k] = at(c, i * 4 + k) as f32;
                    }
                }
            }
            if self.array_changed_tex_coords {
                if let Some(t) = &tc_arr {
                    for k in 0..4 {
                        self.inst_tex_coords[i * 4 + k] = at(t, i * 4 + k) as f32;
                    }
                }
            }
            // `scales.length > i` (sic): compares the length with the instance index
            m = match &scales {
                Some(s) if s.len() > i => glm::scale(&m, [at(s, i * 3), at(s, i * 3 + 1), at(s, i * 3 + 2)].map(|v| v as f32)),
                _ => glm::scale(&m, [1.0, 1.0, 1.0]),
            };
            matrices.extend_from_slice(&m);
        }
        let mut mesh = self.mesh.take().unwrap();
        set_num_instances(e, &mut mesh, num as f64);
        let gl = e.cgl.gl;
        mesh.set_instanced(&gl, attribute_slot("instMat").unwrap(), &matrices, 16);
        mesh.set_instanced(&gl, attribute_slot("instColor").unwrap(), &self.inst_colors, 4);
        mesh.set_instanced(&gl, attribute_slot("instTexCoords").unwrap(), &self.inst_tex_coords, 4);
        e.cgl.state.vao = 0;
        self.mesh = Some(mesh);
        self.modifier.toggle_define("HAS_TEXCOORDS", tc_arr.is_some());
        self.modifier.toggle_define("HAS_COLORS", col_arr.is_some());
        self.array_changed_color = false;
        self.recalc = false;
    }
}

impl Op for MeshInstancerV4 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.blend_mode {
            self.needs_update_defines = true;
        } else if [self.rot, self.scales, self.translates, self.rot_meth].contains(&p) {
            self.recalc = true;
        } else if p == self.billboarding || p == self.tex_coords {
            self.array_changed_tex_coords = true;
            self.recalc = true;
            self.needs_update_defines = true;
        } else if p == self.colors {
            self.array_changed_color = true;
            self.recalc = true;
            self.needs_update_defines = true;
        } else if p == self.geom {
            drop_mesh(e, &mut self.mesh);
            if let Some(g) = geometry(e, self.geom) {
                self.mesh = Some(new_mesh(e, &g));
                self.array_changed_color = true;
                self.recalc = true;
            }
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.mesh.is_none() {
            return;
        }
        if self.recalc {
            self.setup_array(e);
        }
        let scale = UniformValue::F1(e.num(self.scale) as f32);
        self.modifier.set_uniform(&mut e.cgl, "MOD_scale", scale);
        self.modifier.bind(&mut e.cgl);
        let n = if e.bool(self.do_limit) { (self.num as f64).min(e.num(self.limit)) } else { self.num as f64 };
        let mut mesh = self.mesh.take().unwrap();
        set_num_instances(e, &mut mesh, n);
        e.set_num(self.out_num, mesh.instances as f64);
        if mesh.instances > 0 {
            e.cgl.draw(&mesh);
        }
        self.mesh = Some(mesh);
        e.trigger(self.trigger);
        self.modifier.unbind(&mut e.cgl);
    }
}
