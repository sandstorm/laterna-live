use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Array.Array3Iterator
pub fn array3_iterator(b: &mut Builder) -> Box<dyn Op> {
    let mut vstep = 3.0;
    let ports = [T("Execute"), A("Array"), F("Step", 0.0), OT("Trigger"), ON("Index", 0.0), ON("Value 1", 0.0), ON("Value 2", 0.0), ON("Value 3", 0.0)];
    func(b, &ports, true, move |c, ev| match ev {
        Ev::Init | Ev::Change(2) => {
            let s = c.n(2);
            let s = if s == 0.0 || s.is_nan() { 1.0 } else { s };
            vstep = 3.0 * s.max(1.0);
        }
        Ev::Trigger(0) => {
            let ar = c.arr(1).unwrap_or_default();
            let mut i = 0.0;
            let mut count = 0.0;
            while i < ar.len() as f64 {
                // ar[i + k] with a fractional i is undefined
                let at = |k: f64| if (i + k).fract() == 0.0 { ar.get((i + k) as usize).copied().unwrap_or(f64::NAN) } else { f64::NAN };
                c.set(4, count);
                let (x, y, z) = (at(0.0), at(1.0), at(2.0));
                c.set(5, x);
                c.set(6, y);
                c.set(7, z);
                c.trig(3);
                count += 1.0;
                i += vstep;
            }
        }
        _ => {}
    })
}
