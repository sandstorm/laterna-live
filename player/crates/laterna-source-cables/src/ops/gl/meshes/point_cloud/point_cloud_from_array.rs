//! Ops.Gl.Meshes.PointCloudFromArray (v1, v2)

use std::rc::Rc;
use crate::cgl::{Geometry, Mesh, attribute_slot};
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::gl::geometry::{array, drop_mesh, new_mesh};
use laterna_base_gl as gl;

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
