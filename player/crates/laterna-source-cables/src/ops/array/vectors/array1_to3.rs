use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Array.Array1To3 (legacy): [i, v, 0] per value
pub fn array1_to3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array1x"), OA("Array3x"), ON("Total points", 0.0), ON("Array length", 0.0)], false, |c, ev| {
        if ev != Ev::Change(0) {
            return;
        }
        let Some(a) = c.arr(0) else {
            c.setv(1, Value::None);
            c.set(2, 0.0);
            c.set(3, 0.0);
            return;
        };
        let r: Vec<f64> = a.iter().enumerate().flat_map(|(i, v)| [i as f64, *v, 0.0]).collect();
        let l = r.len() as f64;
        c.setv(1, Value::None);
        c.set_arr(1, r);
        c.set(2, l / 3.0);
        c.set(3, l);
    })
}
