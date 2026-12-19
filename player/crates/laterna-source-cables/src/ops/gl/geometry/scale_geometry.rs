//! Ops.Graphics.Geometry.ScaleGeometry

use std::rc::Rc;
use crate::engine::{Builder, Op, Value};
use super::geometry_ports::geometry;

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
