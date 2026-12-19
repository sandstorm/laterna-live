//! Ops.Gl.RenderGeometry* and Ops.Gl.MeshInstancer_*: draw geometry objects, once or instanced.

use crate::cgl::{attribute_slot, Mesh, ShaderId, ShaderModule, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm::{DEG2RAD, Mat4};
use crate::ops::Registry;
use crate::ops::gl::geometry::{array, drop_mesh, geometry, new_mesh};
use crate::shadermod::{module_prefix, ModuleDef, ShaderModifier};
use crate::glm;
use std::rc::Rc;

/// arr[i] as JavaScript reads it: undefined (NaN in a Float32Array / arithmetic) past the end
fn at(a: &[f64], i: usize) -> f64 {
    a.get(i).copied().unwrap_or(f64::NAN)
}

// Instancing --------------------------------------------------------------------------------------

/// mesh.setNumInstances(n): instanceIndex attribute 0..n when the count changes
fn set_num_instances(e: &mut Engine, mesh: &mut Mesh, n: f64) {
    let n = if n.is_nan() { 0 } else { n.max(0.0) as i32 };
    if mesh.instances != n {
        mesh.instances = n;
        let idx: Vec<f32> = (0..n).map(|i| i as f32).collect();
        mesh.set_instanced(&e.cgl.gl, attribute_slot("instanceIndex").unwrap(), &idx, 1);
        e.cgl.state.vao = 0;
    }
}

/// quat.normalize + mat4.fromQuat
fn from_quat(q: [f64; 4]) -> Mat4 {
    let len = q.iter().map(|v| v * v).sum::<f64>();
    let l = if len > 0.0 { 1.0 / len.sqrt() } else { 0.0 };
    let [x, y, z, w] = q.map(|v| v * l);
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, yx, yy) = (x * x2, y * x2, y * y2);
    let (zx, zy, zz) = (z * x2, z * y2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    [
        1.0 - yy - zz, yx + wz, zx - wy, 0.0,
        yx - wz, 1.0 - xx - zz, zy + wx, 0.0,
        zx + wy, zy - wx, 1.0 - xx - yy, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ]
    .map(|v| v as f32)
}

/// Rotation for the "Normals" rotation type: the rotation taking +x to the normal
fn normal_rotation(n: [f64; 3]) -> Mat4 {
    let up = [1.0, 0.0, 0.0];
    // vec3.cross + vec3.normalize into a Float32Array
    let c = [up[1] * n[2] - up[2] * n[1], up[2] * n[0] - up[0] * n[2], up[0] * n[1] - up[1] * n[0]].map(|v| v as f32 as f64);
    let len = c.iter().map(|v| v * v).sum::<f64>();
    let v = if len > 0.0 { c.map(|x| (x / len.sqrt()) as f32 as f64) } else { c };
    let angle = (up[0] * n[0] + up[1] * n[1] + up[2] * n[2]).acos();
    let s = (angle / 2.0).sin();
    let q = [s * v[0], s * v[1], s * v[2], (angle / 2.0).cos()].map(|x| x as f32 as f64);
    from_quat(q)
}

// Ops.Gl.MeshInstancer_v4 ------------------------------------------------------------------------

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

// Ops.Gl.MeshInstancer_v2 ------------------------------------------------------------------------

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

// Ops.Gl.RenderGeometry --------------------------------------------------------------------------

struct RenderGeometry {
    geometry: PortId,
    vert_nums: PortId,
    trigger: PortId,
    mesh: Option<Mesh>,
}

pub fn render_geometry(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let geometry = b.in_object("Geometry");
    b.in_bool("Update All", true);
    b.in_bool("Update Face Indices", false);
    b.in_bool("Update Vertices", false);
    b.in_bool("Update Texcoords", false);
    Box::new(RenderGeometry { geometry, vert_nums: b.in_bool("Vertex Numbers", true), trigger: b.out_trigger("trigger"), mesh: None })
}

impl Op for RenderGeometry {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p != self.geometry && p != self.vert_nums {
            return;
        }
        // a new mesh from the geometry; every "Update" option re-uploads the same data
        drop_mesh(e, &mut self.mesh);
        if let Some(g) = geometry(e, self.geometry) {
            let mut mesh = new_mesh(e, &g);
            if !e.bool(self.vert_nums) {
                mesh.set_vertex_attribute(&e.cgl.gl, attribute_slot("attrVertIndex").unwrap(), &[], 1);
            }
            self.mesh = Some(mesh);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if let Some(mesh) = &self.mesh {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}

// Ops.Gl.RenderGeometry_v2 ---------------------------------------------------------------------------

struct RenderGeometryV2 {
    geometry: PortId,
    active: PortId,
    vert_nums: PortId,
    trigger: PortId,
    mesh: Option<Mesh>,
    needs_update: bool,
}

pub fn render_geometry_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let geometry = b.in_object("Geometry");
    let active = b.in_bool("Render Mesh", true);
    let vert_nums = b.in_bool("Add Vertex Numbers", true);
    Box::new(RenderGeometryV2 { geometry, active, vert_nums, trigger: b.out_trigger("trigger"), mesh: None, needs_update: true })
}

impl Op for RenderGeometryV2 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p == self.geometry || p == self.vert_nums {
            self.needs_update = true;
        }
    }
    fn link_changed(&mut self, _e: &mut Engine, p: PortId) {
        if p == self.geometry {
            self.needs_update = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.needs_update {
            self.needs_update = false;
            drop_mesh(e, &mut self.mesh);
            if let Some(g) = geometry(e, self.geometry) {
                let mut mesh = new_mesh(e, &g);
                if !e.bool(self.vert_nums) {
                    mesh.set_vertex_attribute(&e.cgl.gl, attribute_slot("attrVertIndex").unwrap(), &[], 1);
                }
                self.mesh = Some(mesh);
            }
        }
        if let (Some(mesh), true) = (&self.mesh, e.bool(self.active)) {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.MeshInstancer_v2", mesh_instancer_v2);
    r.insert("Ops.Gl.MeshInstancer_v4", mesh_instancer_v4);
    r.insert("Ops.Gl.RenderGeometry_v2", render_geometry_v2);
    r.insert("Ops.Gl.RenderGeometry", render_geometry);
}
