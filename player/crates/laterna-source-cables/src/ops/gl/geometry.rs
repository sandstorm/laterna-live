//! Ops.Gl.Geometry.* and Ops.Graphics.Geometry.*: geometry objects. Geometry travels between ops as
//! `Value::Obj(Rc<cgl::Geometry>)` (CGL.Geometry); the helpers here read it from ports.

use crate::cgl::{Geometry, Mesh};
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::glm::DEG2RAD;
use crate::ops::Registry;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use std::rc::Rc;

/// A CGL.Geometry carried by a port, if any.
pub(crate) fn geometry(e: &Engine, p: PortId) -> Option<Rc<Geometry>> {
    match e.get(p) {
        Value::Obj(o) => o.clone().downcast::<Geometry>().ok(),
        _ => None,
    }
}

pub(crate) fn array(e: &Engine, p: PortId) -> Option<Rc<Vec<f64>>> {
    match e.get(p) {
        Value::Arr(a) => Some(a.clone()),
        _ => None,
    }
}

pub(crate) fn new_mesh(e: &mut Engine, g: &Geometry) -> Mesh {
    let m = Mesh::new(&e.cgl.gl, g);
    e.cgl.state.vao = 0; // Mesh::new leaves no VAO bound
    m
}

// Ops.Graphics.Geometry.GeometryUnIndex (formerly Ops.Gl.Geometry.GeometryUnIndex) ---------------

struct GeometryUnIndex {
    geometry: PortId,
    result: PortId,
}

pub fn geometry_unindex(b: &mut Builder) -> Box<dyn Op> {
    Box::new(GeometryUnIndex { geometry: b.in_object("Geometry"), result: b.out_object("Result") })
}

/// geom.copy().unIndex(false, true): one vertex per index, no indices, normals not recalculated
fn unindex(g: &Geometry) -> Geometry {
    let gather = |data: &[f32], size: usize| -> Vec<f32> {
        if data.is_empty() {
            return vec![];
        }
        let mut out = Vec::with_capacity(g.indices.len().div_ceil(3) * 3 * size);
        for i in (0..g.indices.len()).step_by(3) {
            for s in 0..3 {
                for k in 0..size {
                    let v = g.indices.get(i + s).and_then(|&ix| data.get(ix as usize * size + k));
                    out.push(v.copied().unwrap_or(f32::NAN));
                }
            }
        }
        out
    };
    Geometry {
        vertices: gather(&g.vertices, 3),
        tex_coords: gather(&g.tex_coords, 2),
        normals: gather(&g.normals, 3),
        tangents: gather(&g.tangents, 3),
        bitangents: gather(&g.bitangents, 3),
        indices: vec![],
    }
}

impl Op for GeometryUnIndex {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        match geometry(e, self.geometry) {
            Some(g) => {
                // isIndexed(): an empty geometry counts as indexed
                if !g.vertices.is_empty() && g.indices.is_empty() {
                    e.set(self.result, Value::Obj(g));
                } else {
                    e.set(self.result, Value::Obj(Rc::new(unindex(&g))));
                }
            }
            None => e.set(self.result, Value::None),
        }
    }
}

// Ops.Graphics.Geometry.ScaleGeometry ------------------------------------------------------------

pub fn scale_geometry(b: &mut Builder) -> Box<dyn Op> {
    use crate::ops::func::{func, Ev, P::*};
    let ports = [O("Geometry"), S("Method", "Factor"), F("Scale", 1.0), F("Multiply X", 1.0), F("Multiply Y", 1.0), F("Multiply Z", 1.0), OO("Result")];
    func(b, &ports, false, |c, ev| {
        if !matches!(ev, Ev::Change(_)) {
            return;
        }
        let Some(old) = geometry(c.e, c.port(0)) else {
            return c.setv(6, Value::None);
        };
        let mut s = c.n(2);
        let meth = c.s(1);
        if let Some(axis) = ["Target Size X", "Target Size Y", "Target Size Z"].iter().position(|m| *m == meth) {
            // CGL.BoundingBox: size = max - min of the vertices
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for v in old.vertices.iter().skip(axis).step_by(3) {
                lo = lo.min(*v as f64);
                hi = hi.max(*v as f64);
            }
            let size = if lo.is_finite() { hi - lo } else { 0.0 };
            s /= size;
        }
        let m = [s * c.n(3), s * c.n(4), s * c.n(5)];
        let mut g = (*old).clone();
        for (i, v) in g.vertices.iter_mut().enumerate() {
            *v = (*v as f64 * m[i % 3]) as f32;
        }
        c.setv(6, Value::Obj(Rc::new(g)));
    })
}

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

pub(crate) fn drop_mesh(e: &mut Engine, mesh: &mut Option<Mesh>) {
    if let Some(mut m) = mesh.take() {
        m.dispose(&e.cgl.gl);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Geometry.GeometryUnIndex", geometry_unindex);
    r.insert("Ops.Graphics.Geometry.GeometryUnIndex", geometry_unindex);
    r.insert("Ops.Graphics.Geometry.ScaleGeometry", scale_geometry);
    r.insert("Ops.Graphics.Geometry.TransformGeometry_v2", transform_geometry_v2);
    r.insert("Ops.Graphics.Geometry.TransformGeometry", transform_geometry_v1);
}
