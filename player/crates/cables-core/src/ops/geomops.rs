//! Geometry / point-array ops: Graphics.Geometry.TransformGeometry (v1, v2), Gl.Meshes.RectangleFrame_v2,
//! Array.PointArray.SubdivideArray3_v2.

use super::mathx::{func, Ev, P::*};
use crate::cgl::{Geometry, Mesh};
use crate::engine::{Builder, Engine, Op, PortId, Value, MAX_ELEMENTS};
use std::rc::Rc;

const DEG2RAD: f64 = std::f64::consts::PI / 180.0;

/// gl-matrix vec3.rotateX/Y/Z about the origin, on a Float32Array vector
fn rotate(v: [f32; 3], axis: usize, rad: f64) -> [f32; 3] {
    let p = v.map(|x| x as f64);
    let (s, c) = rad.sin_cos();
    let r = match axis {
        0 => [p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c],
        1 => [p[2] * s + p[0] * c, p[1], p[2] * c - p[0] * s],
        _ => [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]],
    };
    r.map(|x| x as f32)
}

fn geometry(e: &Engine, p: PortId) -> Option<Rc<Geometry>> {
    match e.get(p) {
        Value::Obj(o) => o.clone().downcast::<Geometry>().ok(),
        _ => None,
    }
}

/// TransformGeometry: scale, translate, then rotate X, Y, Z (v1) or Z, Y, X plus normals and tangents (v2)
fn transform_geometry(b: &mut Builder, v2: bool) -> Box<dyn Op> {
    let ports = [O("Geometry"), F("Translate X", 0.0), F("Translate Y", 0.0), F("Translate Z", 0.0), F("Scale X", 1.0), F("Scale Y", 1.0), F("Scale Z", 1.0), F("Rotation X", 0.0), F("Rotation Y", 0.0), F("Rotation Z", 0.0), OO("Result")];
    func(b, &ports, false, move |c, ev| {
        if !matches!(ev, Ev::Change(0..=9)) {
            return;
        }
        let Some(g) = geometry(c.e, c.port(0)) else {
            c.setv(10, Value::None);
            return;
        };
        let n: Vec<f64> = (1..10).map(|i| c.n(i)).collect();
        let mut g = (*g).clone();
        let order: [usize; 3] = if v2 { [2, 1, 0] } else { [0, 1, 2] };
        let rot = |v: [f32; 3]| order.iter().fold(v, |v, &a| rotate(v, a, n[6 + a] * DEG2RAD));
        for p in g.vertices.chunks_exact_mut(3) {
            let mut v = [0f32; 3];
            for k in 0..3 {
                // JS arrays of doubles: scale and translate in f64
                v[k] = ((p[k] as f64) * n[3 + k] + n[k]) as f32;
            }
            p.copy_from_slice(&rot(v));
        }
        if v2 {
            for arr in [&mut g.normals, &mut g.tangents, &mut g.bitangents] {
                for p in arr.chunks_exact_mut(3) {
                    p.copy_from_slice(&rot([p[0], p[1], p[2]]));
                }
            }
        }
        c.setv(10, Value::Obj(Rc::new(g)));
    })
}

pub fn transform_geometry_v1(b: &mut Builder) -> Box<dyn Op> {
    transform_geometry(b, false)
}
pub fn transform_geometry_v2(b: &mut Builder) -> Box<dyn Op> {
    transform_geometry(b, true)
}

// Ops.Gl.Meshes.RectangleFrame_v2 ----------------------------------------------------------------------

struct RectangleFrame {
    w: PortId,
    h: PortId,
    th: PortId,
    px: PortId,
    py: PortId,
    trigger: PortId,
    geom_out: PortId,
    sides: [PortId; 4],
    active: PortId,
    mesh: Option<Mesh>,
    /// geom.texCoords, made on the first create only
    tex_coords: Vec<f32>,
}

pub fn rectangle_frame_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let w = b.in_float("Width", 1.0);
    let h = b.in_float("Height", 1.0);
    let th = b.in_float("Thickness", -0.1);
    let px = b.in_string("pivot x", "center");
    let py = b.in_string("pivot y", "center");
    let trigger = b.out_trigger("trigger");
    let geom_out = b.out_object("Geometry");
    let sides = [b.in_bool("Draw Top", true), b.in_bool("Draw Bottom", true), b.in_bool("Draw Left", true), b.in_bool("Draw Right", true)];
    let active = b.in_bool("Active", true);
    Box::new(RectangleFrame { w, h, th, px, py, trigger, geom_out, sides, active, mesh: None, tex_coords: vec![] })
}

impl RectangleFrame {
    fn create(&mut self, e: &mut Engine) {
        let (w, h, th) = (e.num(self.w), e.num(self.h), e.num(self.th));
        let mut x = -w / 2.0;
        let mut y = -h / 2.0;
        match e.get(self.px).as_str().as_str() {
            "right" => x = -w,
            "left" => x = 0.0,
            _ => {}
        }
        match e.get(self.py).as_str().as_str() {
            "top" => y = -h,
            "bottom" => y = 0.0,
            _ => {}
        }
        let v = [x, y, 0.0, x + w, y, 0.0, x + w, y + h, 0.0, x, y + h, 0.0, x - th, y - th, 0.0, x + w + th, y - th, 0.0, x + w + th, y + h + th, 0.0, x - th, y + h + th, 0.0];
        let [top, bottom, left, right] = self.sides.map(|p| e.bool(p));
        let mut ind: Vec<u32> = vec![];
        if bottom {
            ind.extend([0, 1, 4, 1, 5, 4]);
        }
        if right {
            ind.extend([1, 2, 5, 5, 2, 6]);
        }
        if top {
            ind.extend([7, 6, 3, 6, 2, 3]);
        }
        if left {
            ind.extend([0, 4, 3, 4, 7, 3]);
        }
        if self.tex_coords.is_empty() {
            self.tex_coords = v.chunks(3).flat_map(|p| [(p[0] / w - 0.5) as f32, (p[1] / h - 0.5) as f32]).collect();
        }
        let g = Geometry {
            vertices: v.iter().map(|x| *x as f32).collect(),
            tex_coords: self.tex_coords.clone(),
            normals: [0.0, 0.0, 1.0].repeat(8),
            tangents: [1.0, 0.0, 0.0].repeat(8),
            bitangents: [0.0, 1.0, 0.0].repeat(8),
            indices: ind,
        };
        if let Some(mut m) = self.mesh.take() {
            m.dispose(&e.cgl.gl);
        }
        self.mesh = Some(Mesh::new(&e.cgl.gl, &g));
        e.cgl.state.vao = 0;
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
    }
}

impl Op for RectangleFrame {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if [self.w, self.px, self.py, self.h, self.th].contains(&p) || self.sides.contains(&p) {
            if let Some(mut m) = self.mesh.take() {
                m.dispose(&e.cgl.gl);
            }
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.mesh.is_none() {
            self.create(e);
        }
        if let (true, Some(m)) = (e.bool(self.active), &self.mesh) {
            e.cgl.draw(m);
        }
        e.trigger(self.trigger);
    }
}

// Ops.Gl.InteractiveRectangle_v2 ----------------------------------------------------------------------
// Renders its rectangle and reports its screen bounds; the pointer outputs stay false/0 (no DOM, no pointer).

struct InteractiveRectangle {
    trigger: PortId,
    w: PortId,
    h: PortId,
    px: PortId,
    py: PortId,
    axis: PortId,
    render_rect: PortId,
    active: PortId,
    geom_out: PortId,
    bounds: [PortId; 4], // Top, Left, Right, Bottom
    mesh: Option<Mesh>,
    /// divAlign (only set for centered pivots, as in the op)
    align: [f64; 2],
}

pub fn interactive_rectangle_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger in");
    let trigger = b.out_trigger("Trigger out");
    let w = b.in_float("Width", 1.0);
    let h = b.in_float("Height", 1.0);
    b.in_string("ID", "");
    b.in_string("Class", "");
    let px = b.in_string("Pivot x", "center");
    let py = b.in_string("Pivot y", "center");
    let axis = b.in_string("Axis", "xy");
    b.in_bool("Is Interactive", true);
    let render_rect = b.in_bool("Render Rectangle", true);
    b.in_bool("Show Boundings", true);
    b.in_string("Cursor", "pointer");
    let active = b.in_bool("Render", true);
    let geom_out = b.out_object("geometry");
    b.out_number("Pointer Hover");
    b.out_number("Pointer Down");
    b.out_number("Pointer X");
    b.out_number("Pointer Y");
    let bounds = [b.out_number("Top"), b.out_number("Left"), b.out_number("Right"), b.out_number("Bottom")];
    b.out_trigger("Left Click");
    b.out_object("Dom Element");
    let mut op = InteractiveRectangle { trigger, w, h, px, py, axis, render_rect, active, geom_out, bounds, mesh: None, align: [0.0; 2] };
    op.rebuild(b.e);
    Box::new(op)
}

impl InteractiveRectangle {
    fn rebuild(&mut self, e: &mut Engine) {
        let (w, h) = (e.num(self.w), e.num(self.h));
        let (mut x, mut y) = (0.0, 0.0);
        match e.get(self.px).as_str().as_str() {
            "center" => self.align[0] = -w / 2.0,
            "right" => x = -w / 2.0,
            "left" => x = w / 2.0,
            _ => {}
        }
        match e.get(self.py).as_str().as_str() {
            "center" => self.align[1] = -h / 2.0,
            "top" => y = -h / 2.0,
            "bottom" => y = h / 2.0,
            _ => {}
        }
        let axis = e.get(self.axis).as_str();
        let (mut verts, mut tc, mut norms) = (vec![], vec![], vec![]);
        for r in 0..=1 {
            for c in 0..=1 {
                verts.push((c as f64 * w - w / 2.0 + x) as f32);
                if axis == "xz" {
                    verts.push(0.0);
                }
                verts.push((r as f64 * h - h / 2.0 + y) as f32);
                if axis == "xy" {
                    verts.push(0.0);
                }
                tc.extend([c as f32, 1.0 - r as f32]);
                if axis == "xz" {
                    norms.extend([0.0, 1.0, 0.0]);
                }
                if axis == "xy" {
                    norms.extend([0.0, 0.0, -1.0]);
                }
            }
        }
        let g = Geometry { vertices: verts, tex_coords: tc, normals: norms, indices: vec![0, 2, 1, 1, 2, 3], ..Default::default() };
        if let Some(mut m) = self.mesh.take() {
            m.dispose(&e.cgl.gl);
        }
        self.mesh = Some(Mesh::new(&e.cgl.gl, &g));
        e.cgl.state.vao = 0;
        e.set(self.geom_out, Value::None);
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
    }

    /// updateDivSize: the rectangle's corners in canvas pixels
    fn update_bounds(&self, e: &mut Engine) {
        use super::glmatrix::transform_mat4;
        let mv = crate::glm::multiply(&e.cgl.v_matrix, &e.cgl.m_matrix);
        let p = e.cgl.p_matrix;
        let (cw, ch) = (e.cgl.width as f64, e.cgl.height as f64);
        let (w, h) = (e.num(self.w), e.num(self.h));
        let a = self.align;
        let corners = [[a[0], a[1]], [a[0] + w, a[1]], [a[0], a[1] + h], [a[0] + w, a[1] + h]].map(|[x, y]| {
            // pos is a Float32Array vec3
            let pos = transform_mat4([x as f32 as f64, y as f32 as f64, 0.0], &mv);
            let t = transform_mat4(pos, &p);
            (t[0] * cw / 2.0 + cw / 2.0, ch - (t[1] * ch / 2.0 + ch / 2.0))
        });
        let fold = |f: fn(f64, f64) -> f64, k: usize| corners.iter().map(|c| if k == 0 { c.0 } else { c.1 }).reduce(f).unwrap();
        let (left, top) = (fold(f64::min, 0), fold(f64::min, 1));
        let (right, bottom) = (fold(f64::max, 0), fold(f64::max, 1));
        for (port, v) in self.bounds.iter().zip([top, left, right, bottom]) {
            e.set_num(*port, v);
        }
    }
}

impl Op for InteractiveRectangle {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if [self.axis, self.px, self.py, self.w, self.h].contains(&p) {
            self.rebuild(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.update_bounds(e);
        if let (true, true, Some(m)) = (e.bool(self.active), e.bool(self.render_rect), &self.mesh) {
            e.cgl.draw(m);
        }
        e.trigger(self.trigger);
    }
}

// Ops.Array.PointArray.SubdivideArray3_v2 ---------------------------------------------------------------

/// arr[i] = v on a JS array (grows with holes)
fn put(arr: &mut Vec<f64>, i: isize, v: f64) {
    if i < 0 {
        return;
    }
    let i = i as usize;
    if i >= arr.len() {
        arr.resize(i + 1, f64::NAN);
    }
    arr[i] = v;
}

pub fn subdivide_array3_v2(b: &mut Builder) -> Box<dyn Op> {
    let mut arr: Vec<f64> = vec![];
    let ports = [A("Points"), F("Num Subdivs", 5.0), B("Smooth", true), B("Loop", false), B("Bezier Start/End Points", true), OA("Result")];
    func(b, &ports, false, move |c, ev| {
        if !matches!(ev, Ev::Change(0..=4)) {
            return;
        }
        let Some(pts) = c.arr(0) else {
            c.setv(5, Value::None);
            return;
        };
        if pts.len() < 3 {
            return;
        }
        let subd = c.limit("SubdivideArray3", c.n(1).floor(), (MAX_ELEMENTS / pts.len() as f64).floor().max(1.0));
        let at = |i: isize| if i >= 0 { pts.get(i as usize).copied().unwrap_or(f64::NAN) } else { f64::NAN };
        let len = pts.len() as isize;
        if subd > 0.0 && !c.b(2) {
            let s = subd as isize;
            let new_len = (len - 3) * s + 3;
            arr.resize(new_len.max(0) as usize, f64::NAN);
            let mut count = 0;
            let mut i = 0;
            while i < len - 3 {
                for j in 0..s {
                    for k in 0..3 {
                        put(&mut arr, count, at(i + k) + (at(i + k + 3) - at(i + k)) * j as f64 / subd);
                        count += 1;
                    }
                }
                i += 3;
            }
            for k in 0..3 {
                put(&mut arr, new_len - 3 + k, at(len - 3 + k));
            }
        } else if subd > 0.0 && c.b(2) {
            let s = subd as isize;
            let ends = c.b(4);
            let mut new_len = (len - 6) * (s - 1);
            if ends {
                new_len += 6;
            }
            arr.resize(new_len.unsigned_abs(), f64::NAN);
            let mut count: isize = 0;
            if ends {
                for k in 0..3 {
                    put(&mut arr, k, at(k));
                }
                count = 3;
            }
            let do_loop = c.b(3);
            let idx = |i: isize| if do_loop { i % (len - 3) } else { i };
            let endi = if do_loop { len } else { len - 3 };
            let ip = |x0: f64, x1: f64, x2: f64, t: f64| x0 * (1.0 - t) * (1.0 - t) + 2.0 * x1 * (1.0 - t) * t + x2 * t * t;
            let mut i = 3;
            while i < endi {
                for j in 0..s {
                    for k in 0..3 {
                        let p = ip((at(idx(i + k - 3)) + at(idx(i + k))) / 2.0, at(idx(i + k)), (at(idx(i + k + 3)) + at(idx(i + k))) / 2.0, j as f64 / subd);
                        put(&mut arr, count, p);
                        count += 1;
                    }
                }
                i += 3;
            }
            if do_loop {
                for k in 0..3 {
                    let v = arr.get(k).copied().unwrap_or(f64::NAN);
                    put(&mut arr, count + k as isize, v);
                }
                count += 3;
            }
            if ends {
                // arr[count - 0], arr[count + 1], arr[count + 2] (sic)
                put(&mut arr, count, at(len - 3));
                put(&mut arr, count + 1, at(len - 2));
                put(&mut arr, count + 2, at(len - 1));
            }
        }
        if subd == 0.0 {
            arr = pts.to_vec();
        }
        c.set_arr(5, arr.clone());
    })
}

pub fn register(r: &mut std::collections::HashMap<&'static str, crate::engine::Constructor>) {
    let list: &[(&'static str, crate::engine::Constructor)] = &[
        ("Ops.Graphics.Geometry.TransformGeometry", transform_geometry_v1),
        ("Ops.Graphics.Geometry.TransformGeometry_v2", transform_geometry_v2),
        ("Ops.Gl.Meshes.RectangleFrame_v2", rectangle_frame_v2),
        ("Ops.Gl.InteractiveRectangle_v2", interactive_rectangle_v2),
        ("Ops.Array.PointArray.SubdivideArray3_v2", subdivide_array3_v2),
    ];
    for (n, f) in list {
        r.insert(n, *f);
    }
}
