//! Ops.Gl.Meshes.Line, LinesArray and SimpleSpline_v2.

use crate::cgl::{attribute_slot, Geometry, Mesh};
use crate::engine::{Builder, Engine, MAX_CELLS, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::gl::geometry::{array, drop_mesh, new_mesh};
use crate::ops::gl::meshes::common::{GL3_LINES, rebuild_mesh};
use laterna_base_gl as gl;
use std::rc::Rc;

// Ops.Gl.Meshes.SimpleSpline_v2 ----------------------------------------------------------------------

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

// Ops.Gl.Meshes.Line ------------------------------------------------------------------------------

struct Line {
    coords: [PortId; 6],
    next: PortId,
    out_arr: PortId,
    /// geom.vertices; JS initialises z2 from x2 (sic), onChange fixes it
    verts: [f32; 6],
    /// the Array output: only updated by onChange, starts at zeros
    arr: [f64; 6],
    mesh: Option<Mesh>,
    changed: bool,
}

pub fn line(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let coords = [
        b.in_float("X 1", 0.0), b.in_float("Y 1", 0.0), b.in_float("Z 1", 0.0),
        b.in_float("X 2", 1.0), b.in_float("Y 2", 1.0), b.in_float("Z 2", 1.0),
    ];
    let next = b.out_trigger("Next");
    let out_arr = b.out_array("Array");
    let v = |i: usize| b.e.num(coords[i]) as f32;
    let verts = [v(0), v(1), v(2), v(3), v(4), v(3)];
    Box::new(Line { coords, next, out_arr, verts, arr: [0.0; 6], mesh: None, changed: true })
}

impl Op for Line {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if let Some(i) = self.coords.iter().position(|&c| c == p) {
            let v = e.num(p);
            self.arr[i] = v;
            self.verts[i] = v as f32;
            self.changed = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.changed {
            let g = Geometry { vertices: self.verts.to_vec(), ..Default::default() };
            rebuild_mesh(e, &mut self.mesh, &g);
            if let Some(m) = &mut self.mesh {
                m.prim = Some(GL3_LINES);
            }
            e.set(self.out_arr, Value::Arr(Rc::new(self.arr.to_vec())));
            self.changed = false;
        }
        if let Some(mesh) = &self.mesh {
            e.cgl.draw(mesh);
        }
        e.trigger(self.next);
    }
}

// Ops.Gl.Meshes.LinesArray ------------------------------------------------------------------------

struct LinesArray {
    size: [PortId; 2],
    log: PortId,
    pivot: [PortId; 2],
    grid: [PortId; 2], // num columns, num rows
    axis: PortId,
    trigger: PortId,
    mesh: Option<Mesh>,
    dirty: bool,
}

pub fn lines_array(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let size = [b.in_float("width", 10.0), b.in_float("height", 1.0)];
    let log = b.in_bool("Logarithmic", false);
    let pivot = [b.in_string("pivot x", "center"), b.in_string("pivot y", "center")];
    let grid = [b.in_float("num columns", 10.0), b.in_float("num rows", 10.0)];
    let axis = b.in_string("axis", "xy");
    let trigger = b.out_trigger("trigger");
    // "Point Arrays" (array of per-row point arrays) is not carried: no native op consumes it yet
    b.out_array("Point Arrays");
    Box::new(LinesArray { size, log, pivot, grid, axis, trigger, mesh: None, dirty: true })
}

impl LinesArray {
    fn rebuild(&mut self, e: &mut Engine) {
        self.dirty = false;
        let (w, h) = (e.num(self.size[0]), e.num(self.size[1]));
        let x = match e.get(self.pivot[0]).as_str().as_str() { "right" => -w / 2.0, "left" => w / 2.0, _ => 0.0 };
        let y = match e.get(self.pivot[1]).as_str().as_str() { "top" => -h / 2.0, "bottom" => h / 2.0, _ => 0.0 };
        let num_cols = e.limit("LinesArray columns", e.num(self.grid[0]).trunc(), MAX_CELLS);
        let num_rows = e.limit("LinesArray rows", e.num(self.grid[1]).trunc(), (MAX_CELLS / num_cols.max(1.0)).floor());
        let (step_col, step_row) = (w / num_cols, h / num_rows);
        let do_log = e.bool(self.log);
        let xz = e.get(self.axis).as_str() == "xz";
        let min = (1.0 / num_rows).ln();
        let mut g = Geometry::default();
        let mut count = 0u32;
        let (nr, nc) = (num_rows.max(-1.0) as i64, num_cols.max(-1.0) as i64);
        for r in (0..=nr).rev() {
            let mut last: Option<([f64; 3], [f64; 2])> = None;
            for c in (0..=nc).rev() {
                let (r, c) = (r as f64, c as f64);
                let vx = c * step_col - w / 2.0 + x;
                let mut vy = if do_log { ((r / num_rows).ln() / min) * h - h / 2.0 + y } else { r * step_row - h / 2.0 + y };
                let tx = c / num_cols;
                let ty = if do_log { (r / num_rows).ln() / min } else { 1.0 - r / num_rows };
                let mut vz = 0.0;
                if xz {
                    vz = vy;
                    vy = 0.0;
                }
                if let Some((lv, lt)) = last {
                    g.vertices.extend([lv[0] as f32, lv[1] as f32, lv[2] as f32, vx as f32, vy as f32, vz as f32]);
                    g.tex_coords.extend([lt[0] as f32, lt[1] as f32, tx as f32, ty as f32]);
                    g.indices.extend([count, count + 1]);
                    count += 2;
                }
                last = Some(([vx, vy, vz], [tx, ty]));
            }
        }
        rebuild_mesh(e, &mut self.mesh, &g);
        if let Some(m) = &mut self.mesh {
            m.prim = Some(GL3_LINES);
        }
    }
}

impl Op for LinesArray {
    fn changed(&mut self, _e: &mut Engine, _p: PortId) {
        // JS rebuilds 60ms later (setTimeout); here on the next render
        self.dirty = true;
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.dirty {
            self.rebuild(e);
        }
        if let Some(mesh) = &self.mesh {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Meshes.Line", line);
    r.insert("Ops.Gl.Meshes.LinesArray", lines_array);
    r.insert("Ops.Gl.Meshes.SimpleSpline_v2", simple_spline_v2);
}
