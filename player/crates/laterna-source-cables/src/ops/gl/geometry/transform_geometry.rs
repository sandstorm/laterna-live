use std::rc::Rc;
use crate::engine::{Builder, Op, Value};
use crate::glm::DEG2RAD;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use super::geometry_ports::geometry;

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
