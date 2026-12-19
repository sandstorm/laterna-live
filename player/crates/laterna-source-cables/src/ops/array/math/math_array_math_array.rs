use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Array.Math.ArrayMathArray: element-wise array0 (op) array1, array0's length
pub fn math_array_math_array(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("array 0"), A("array 1"), S("Math function", "+"), OA("Array result"), ON("Array length", 0.0)];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=2)) {
            return;
        }
        let (Some(a0), Some(a1)) = (c.arr(0), c.arr(1)) else {
            c.setv(3, Value::None);
            c.set(4, 0.0);
            return;
        };
        let f = c.s(2);
        let r: Vec<f64> = a0
            .iter()
            .enumerate()
            .map(|(i, &a)| {
                let b = a1.get(i).copied().unwrap_or(f64::NAN); // undefined -> NaN
                match f.as_str() {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    "/" => a / b,
                    "%" => a % b,
                    "min" => if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) },
                    "max" => if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) },
                    _ => f64::NAN, // mathFunc stays the previous one in JS; only the listed values exist
                }
            })
            .collect();
        let l = r.len() as f64;
        c.set(4, l);
        c.set_arr(3, r);
    })
}
