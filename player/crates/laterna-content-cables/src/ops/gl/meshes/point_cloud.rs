//! Ops.Gl.Meshes.PointCloudFromArray* and PointCloudFromTexture (a point per texel, position read from the texture).

use crate::cgl::{attribute_slot, Geometry, Mesh, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::gl::geometry::{array, drop_mesh, new_mesh};
use crate::shadermod::{ModuleDef, ShaderModifier};
use laterna_base_gl as gl;
use std::rc::Rc;

// Ops.Gl.Meshes.PointCloudFromArray (v1, v2) -----------------------------------------------------

struct PointCloudFromArray {
    v2: bool,
    arr: PortId,
    num_points: PortId,
    trigger: PortId,
    geom_out: PortId,
    tc_random: PortId,
    seed: PortId,
    coords: PortId,
    point_sizes: PortId,
    vert_cols: PortId,
    mesh: Option<Mesh>,
    /// geom.vertices.length (the geometry is rebuilt from scratch every time)
    geom_len: usize,
    /// geom.getAttribute("attrPointSize") exists
    has_point_size_attr: bool,
    deactivated: bool,
    needs_rebuild: bool,
}

pub fn point_cloud_from_array(b: &mut Builder) -> Box<dyn Op> {
    point_cloud(b, false)
}

pub fn point_cloud_from_array_v2(b: &mut Builder) -> Box<dyn Op> {
    point_cloud(b, true)
}

fn point_cloud(b: &mut Builder, v2: bool) -> Box<dyn Op> {
    b.in_trigger("exe");
    Box::new(PointCloudFromArray {
        v2,
        arr: b.in_array("Array"),
        num_points: b.in_float("Num Points", 0.0),
        trigger: b.out_trigger("Trigger out"),
        geom_out: b.out_object("Geometry"),
        tc_random: b.in_bool("Scramble Texcoords", true),
        seed: b.in_float("Seed", 1.0),
        coords: b.in_array("Coordinates"),
        point_sizes: b.in_array("Point sizes"),
        vert_cols: b.in_array("Vertex Colors"),
        mesh: None,
        geom_len: 0,
        has_point_size_attr: false,
        deactivated: false,
        needs_rebuild: true,
    })
}

impl PointCloudFromArray {
    fn reset(&mut self, e: &Engine) {
        self.deactivated = matches!(e.get(self.arr), Value::None);
        self.needs_rebuild = !self.deactivated;
    }

    fn update_num_verts(&mut self, e: &Engine) {
        // v1 calls setNumVertices, which an indexed mesh (always the case here) ignores
        if !self.v2 {
            return;
        }
        if let Some(mesh) = &mut self.mesh {
            let n = e.num(self.num_points);
            let all = (self.geom_len / 3) as f64;
            let c = if n == 0.0 { all } else { all.min(n) };
            mesh.set_count(c as i32);
        }
    }

    fn rebuild(&mut self, e: &mut Engine) {
        let verts = match array(e, self.arr) {
            Some(a) => a,
            None if self.v2 => Rc::new(vec![]),
            None => return,
        };
        if !self.v2 && verts.is_empty() {
            return;
        }
        if verts.len() % 3 != 0 {
            return; // "Array length not multiple of 3"
        }
        let gl = e.cgl.gl;
        if self.geom_len == verts.len() && self.mesh.is_some() && !e.is_linked(self.coords) && !e.is_linked(self.vert_cols) && !self.has_point_size_attr {
            // only the positions changed
            let pos: Vec<f32> = verts.iter().map(|&v| v as f32).collect();
            self.mesh.as_mut().unwrap().set_vertex_attribute(&gl, 0, &pos, 3);
            e.cgl.state.vao = 0;
            self.needs_rebuild = false;
            return;
        }
        // geom.clear()
        self.geom_len = 0;
        self.has_point_size_attr = false;
        let num = verts.len() / 3;
        if num == 0 {
            return;
        }
        let mut tex_coords: Vec<f32> = vec![];
        if !e.is_linked(self.coords) {
            e.random_seed = e.num(self.seed);
            let rnd = e.bool(self.tc_random);
            for i in 0..num {
                if rnd {
                    tex_coords.push(e.seeded_random() as f32);
                    tex_coords.push(e.seeded_random() as f32);
                } else {
                    tex_coords.push((i as f64 / num as f64) as f32);
                    tex_coords.push((i as f64 / num as f64) as f32);
                }
            }
        }
        let mut colors: Vec<f32> = vec![];
        if let Some(c) = array(e, self.vert_cols) {
            if c.len() != num * 4 {
                drop_mesh(e, &mut self.mesh); // "Color array does not have the correct length"
                return;
            }
            colors = c.iter().map(|&v| v as f32).collect();
        }
        let mut sizes: Vec<f32> = vec![];
        if let Some(s) = array(e, self.point_sizes) {
            if s.len() != num {
                drop_mesh(e, &mut self.mesh);
                return;
            }
            sizes = s.iter().map(|&v| v as f32).collect();
        }
        self.has_point_size_attr = true; // set with [] when there are no sizes
        if e.is_linked(self.coords) {
            tex_coords = array(e, self.coords).map(|a| a.iter().map(|&v| v as f32).collect()).unwrap_or_default();
        }
        // geom.setPointVertices + setTexCoords
        let g = Geometry {
            vertices: verts.iter().map(|&v| v as f32).collect(),
            tex_coords,
            indices: (0..num as u32).collect(),
            ..Default::default()
        };
        self.geom_len = verts.len();
        drop_mesh(e, &mut self.mesh);
        let mut mesh = new_mesh(e, &g);
        mesh.prim = Some(gl::POINTS);
        mesh.set_vertex_attribute(&gl, attribute_slot("attrVertColor").unwrap(), &colors, 4);
        mesh.set_vertex_attribute(&gl, attribute_slot("attrPointSize").unwrap(), &sizes, 1);
        e.cgl.state.vao = 0;
        self.mesh = Some(mesh);
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
        self.update_num_verts(e);
        self.needs_rebuild = false;
    }
}

impl Op for PointCloudFromArray {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.coords || p == self.tc_random {
            drop_mesh(e, &mut self.mesh);
            self.needs_rebuild = true;
        } else if p == self.vert_cols {
            self.needs_rebuild = true; // onChange (onLinkChanged resets too)
        } else if p == self.num_points {
            self.update_num_verts(e);
        } else if p == self.point_sizes {
            let Some(s) = array(e, self.point_sizes) else { return };
            if !self.has_point_size_attr {
                self.reset(e);
            }
            if let Some(mesh) = &mut self.mesh {
                let data: Vec<f32> = s.iter().map(|&v| v as f32).collect();
                mesh.set_vertex_attribute(&e.cgl.gl, attribute_slot("attrPointSize").unwrap(), &data, 1);
                e.cgl.state.vao = 0;
            }
        } else if p == self.seed || p == self.arr {
            self.reset(e);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.needs_rebuild || self.mesh.is_none() {
            self.rebuild(e);
        }
        if !self.deactivated {
            if let Some(mesh) = &self.mesh {
                e.cgl.draw(mesh);
            }
        }
        e.trigger(self.trigger);
    }
}

// Ops.Gl.Meshes.PointCloudFromTexture ---------------------------------------------------------

struct PointCloudFromTexture {
    num: PortId,
    axis: PortId,
    tex: PortId,
    tex_ps: PortId,
    norm: PortId,
    ignore_alpha0: PortId,
    trigger: PortId,
    out_num_points: PortId,
    modifier: ShaderModifier,
    mesh: Option<Mesh>,
    num_verts: usize,
    current_num: usize,
    needs_mesh_setup: bool,
}

pub fn point_cloud_from_texture(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let num = b.in_float("Num Points", 0.0);
    let axis = b.in_string("Axis", "XYZ");
    let tex = b.in_texture("Texture");
    let tex_ps = b.in_texture("Point Size");
    let norm = b.in_bool("Normalize", false);
    b.in_bool("Remove Point at 0", false);
    let ignore_alpha0 = b.in_bool("Ignore Alpha 0", true);
    let mut op = PointCloudFromTexture {
        num,
        axis,
        tex,
        tex_ps,
        norm,
        ignore_alpha0,
        trigger: b.out_trigger("Trigger"),
        out_num_points: b.out_number("Total Points"),
        modifier: ShaderModifier::new(),
        mesh: None,
        num_verts: 0,
        current_num: 0,
        needs_mesh_setup: true,
    };
    let m = &mut op.modifier;
    m.add_module(ModuleDef {
        title: "Ops.Gl.Meshes.PointCloudFromTexture".into(),
        name: "MODULE_VERTEX_POSITION",
        priority: -10,
        src_body_vert: shader!("ops/Ops.Gl.Meshes.PointCloudFromTexture/att_vertposbody.vert").into(),
        ..Default::default()
    });
    m.add_uniform(Stage::Vert, "MOD_tex", UniformValue::Tex(0));
    m.add_uniform(Stage::Vert, "MOD_texPointSize", UniformValue::Tex(0));
    op.update_defines(b.e);
    op.modifier.add_uniform(Stage::Vert, "MOD_texSize", UniformValue::F1(0.0));
    Box::new(op)
}

impl PointCloudFromTexture {
    fn update_defines(&mut self, e: &Engine) {
        let axis = e.get(self.axis).as_str();
        let m = &mut self.modifier;
        // toggleDefine("MOD_REMOVEZERO", inRemove0): the port object, not its value: always on
        m.toggle_define("MOD_REMOVEZERO", true);
        m.toggle_define("MOD_AXIS_XY", axis == "XY");
        m.toggle_define("MOD_AXIS_XYZ", axis == "XYZ");
        m.toggle_define("MOD_NORMALIZE", e.bool(self.norm));
        m.toggle_define("MOD_HAS_PS_TEX", e.bool(self.tex_ps));
        m.toggle_define("MOD_IGNOREALPHA0", e.bool(self.ignore_alpha0));
    }

    fn setup_mesh(&mut self, e: &mut Engine) {
        let Some(tex) = e.texture(self.tex) else {
            e.set_num(self.out_num_points, 0.0);
            return;
        };
        let (w, h) = (tex.width as usize, tex.height as usize);
        let num = w * h;
        e.set_num(self.out_num_points, num as f64);
        if num == self.current_num {
            return;
        }
        self.current_num = num;
        let mut tc = vec![0.0f32; num * 2];
        let bias = 0.5 * (1.0 / w as f64);
        for x in 0..w {
            for y in 0..h {
                tc[(x + y * w) * 2] = ((x as f64 / w as f64) + bias) as f32;
                tc[(x + y * w) * 2 + 1] = ((y as f64 / h as f64) + bias) as f32;
            }
        }
        let geom = Geometry { vertices: vec![0.0; num * 3], tex_coords: tc, ..Default::default() };
        self.num_verts = num;
        drop_mesh(e, &mut self.mesh);
        if self.num_verts > 0 {
            let mut mesh = Mesh::new(&e.cgl.gl, &geom);
            e.cgl.state.vao = 0;
            mesh.prim = Some(laterna_base_gl::POINTS);
            self.mesh = Some(mesh);
        }
        if self.mesh.is_none() {
            return;
        }
        self.needs_mesh_setup = false;
    }
}

impl Op for PointCloudFromTexture {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.norm || p == self.tex_ps || p == self.ignore_alpha0 || p == self.axis || e.ports[p].name == "Remove Point at 0" {
            self.update_defines(e);
        } else if p == self.tex {
            let empty = e.cgl.empty_texture();
            let is_empty = e.texture(self.tex).is_some_and(|t| Rc::ptr_eq(&t, &empty));
            if !is_empty {
                self.needs_mesh_setup = true;
            }
        } else if p == self.num {
            self.needs_mesh_setup = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let empty = e.cgl.empty_texture();
        if e.texture(self.tex).is_some_and(|t| Rc::ptr_eq(&t, &empty)) {
            e.trigger(self.trigger);
            return;
        }
        if self.needs_mesh_setup {
            self.setup_mesh(e);
        }
        let Some(tex) = e.texture(self.tex) else { return };
        self.modifier.bind(&mut e.cgl);
        self.modifier.push_texture("MOD_tex", tex.clone());
        if let Some(ps) = e.texture(self.tex_ps) {
            self.modifier.push_texture("MOD_texPointSize", ps);
        }
        self.modifier.set_uniform(&mut e.cgl, "MOD_texSize", UniformValue::F1((tex.width + 1) as f32));
        let n = e.num(self.num);
        if self.num_verts > 0 && n >= 0.0 {
            if let Some(mut mesh) = self.mesh.take() {
                // setNumVertices
                let count = if n > 0.0 { (self.num_verts as f64).min(n) } else { self.num_verts as f64 };
                mesh.set_count(count as i32);
                e.cgl.draw(&mesh);
                self.mesh = Some(mesh);
            }
        }
        self.modifier.unbind(&mut e.cgl);
        e.trigger(self.trigger);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Meshes.PointCloudFromArray_v2", point_cloud_from_array_v2);
    r.insert("Ops.Gl.Meshes.PointCloudFromArray", point_cloud_from_array);
    r.insert("Ops.Gl.Meshes.PointCloudFromTexture", point_cloud_from_texture);
}
