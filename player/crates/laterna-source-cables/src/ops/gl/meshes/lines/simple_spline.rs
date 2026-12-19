//! Ops.Gl.Meshes.SimpleSpline_v2

use std::rc::Rc;
use crate::cgl::{Geometry, Mesh, attribute_slot};
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::gl::geometry::{array, drop_mesh, new_mesh};
use laterna_base_gl as gl;

struct SimpleSplineV2 {
    points: PortId,
    num_points: PortId,
    strip: PortId,
    tex_coords: PortId,
    in_tex_coords: PortId,
    vert_cols: PortId,
    next: PortId,
    geom_out: PortId,
    mesh: Option<Mesh>,
    needs_rebuild: bool,
    /// currentTexCoords and the generated texcoord buffer (kept while mode and length stay)
    current_tc: String,
    buf_tc: Vec<f32>,
    /// buff.length (the position buffer)
    len: usize,
}

pub fn simple_spline_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let points = b.in_array("Points");
    let num_points = b.in_float("Num Points", 0.0);
    let strip = b.in_bool("Line Strip", true);
    let tex_coords = b.in_string("TexCoords", "0");
    let in_tex_coords = b.in_array("TexCoords Array");
    let vert_cols = b.in_array("Vertex Colors");
    let next = b.out_trigger("Next");
    let geom_out = b.out_object("Geometry");
    // geom.vertices = [0,0,0, 0,0,0, 0,0,0]; outGeom.setRef(geom)
    b.e.set(geom_out, Value::Obj(Rc::new(Geometry { vertices: vec![0.0; 9], ..Default::default() })));
    Box::new(SimpleSplineV2 { points, num_points, strip, tex_coords, in_tex_coords, vert_cols, next, geom_out, mesh: None, needs_rebuild: true, current_tc: String::new(), buf_tc: vec![], len: 0 })
}

impl SimpleSplineV2 {
    fn rebuild(&mut self, e: &mut Engine) {
        let points: Vec<f32> = array(e, self.points).map(|a| a.iter().map(|v| *v as f32).collect()).unwrap_or_default();
        self.len = points.len();
        let n = self.len / 3;
        let num_tc = n * 2;
        let mut g = Geometry { vertices: points.clone(), normals: vec![0.0; self.len], ..Default::default() };
        let mode = e.get(self.tex_coords).as_str().to_string();
        if let Some(tc) = array(e, self.in_tex_coords) {
            g.tex_coords = tc.iter().map(|v| *v as f32).collect();
        } else {
            if self.current_tc != mode || self.buf_tc.len() != num_tc {
                self.current_tc = mode.clone();
                self.buf_tc = vec![0.0; num_tc];
                match mode.as_str() {
                    "0-1" => {
                        for i in (0..num_tc).step_by(2) {
                            self.buf_tc[i] = i as f32 / num_tc as f32;
                            self.buf_tc[i + 1] = 0.5;
                        }
                    }
                    "Fill" => {
                        // idx is incremented before the write (the first pair stays 0); writes past the end are dropped
                        let sizel = ((num_tc / 2) as f64).sqrt();
                        let mut idx = 0;
                        let mut j = 0.0;
                        while j < sizel {
                            let mut i = 0.0;
                            while i < sizel {
                                idx += 1;
                                if idx * 2 + 1 < num_tc {
                                    self.buf_tc[idx * 2] = (i / sizel) as f32;
                                    self.buf_tc[idx * 2 + 1] = (j / sizel) as f32;
                                } else if idx * 2 < num_tc {
                                    self.buf_tc[idx * 2] = (i / sizel) as f32;
                                }
                                i += 1.0;
                            }
                            j += 1.0;
                        }
                    }
                    "Random" => {
                        for v in self.buf_tc.iter_mut() {
                            *v = e.random.next() as f32;
                        }
                    }
                    _ => {}
                }
            }
            g.tex_coords = self.buf_tc.clone();
        }
        drop_mesh(e, &mut self.mesh);
        let mut mesh = new_mesh(e, &g);
        if let Some(vc) = array(e, self.vert_cols) {
            let vc: Vec<f32> = vc.iter().map(|v| *v as f32).collect();
            mesh.set_vertex_attribute(&e.cgl.gl, attribute_slot("attrVertColor").unwrap(), &vc, 4);
        }
        self.mesh = Some(mesh);
        // geom.vertices = points; geom.texCoords = points (sic)
        let out = Geometry { vertices: points.clone(), tex_coords: points, ..Default::default() };
        e.set(self.geom_out, Value::Obj(Rc::new(out)));
        self.needs_rebuild = false;
    }
}

impl Op for SimpleSplineV2 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if [self.vert_cols, self.in_tex_coords, self.tex_coords, self.num_points, self.points].contains(&p) {
            self.needs_rebuild = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if array(e, self.points).is_none() {
            return;
        }
        if self.needs_rebuild {
            self.rebuild(e);
        }
        let sid = e.cgl.current_shader();
        let prim = e.cgl.shaders[sid].prim;
        e.cgl.shaders[sid].prim = Some(if e.bool(self.strip) { gl::LINE_STRIP } else { 0x0001 });
        let total = (self.len / 3) as i32;
        let np = e.num(self.num_points);
        if let Some(mesh) = &mut self.mesh {
            mesh.set_count(if np <= 0.0 || np.is_nan() { total } else { (np as i32).min(total) });
            if self.len != 0 {
                e.cgl.draw(mesh);
            }
        }
        e.cgl.shaders[sid].prim = prim;
        e.trigger(self.next);
    }
}
