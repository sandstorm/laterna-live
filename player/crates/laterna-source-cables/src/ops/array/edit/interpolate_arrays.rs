use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Array.InterpolateArrays
pub fn interpolate_arrays(b: &mut Builder) -> Box<dyn Op> {
    let mut needs = true;
    func(b, &[T("Exe"), A("Array 1"), A("Array 2"), F("perc", 0.0), OT("Next"), OA("Result")], false, move |c, ev| match ev {
        Ev::Change(1..=3) => needs = true,
        Ev::Link(1 | 2) => {
            if c.arr(1).is_none() || c.arr(2).is_none() {
                c.setv(5, Value::None);
            }
        }
        Ev::Trigger(0) => {
            let (Some(a1), Some(a2)) = (c.arr(1), c.arr(2)) else {
                c.setv(5, Value::None);
                return;
            };
            if a1.len() < a2.len() {
                c.setv(5, Value::None);
                return;
            }
            if needs {
                let p = c.n(3);
                let result: Vec<f64> = a1.iter().enumerate().map(|(i, v1)| (a2.get(i).copied().unwrap_or(f64::NAN) - v1) * p + v1).collect();
                needs = false;
                c.set_arr(5, result);
            }
            c.trig(4);
        }
        _ => {}
    })
}
