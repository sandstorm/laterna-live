use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Array.ArrayLogicArray: element-wise comparison of two arrays
pub fn array_logic_array(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("array 0"), A("array 1"), F("value if true", 1.0), F("value if false", 0.0), S("Comparison mode", ">"), OA("Array result"), ON("Array length", 0.0)];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=4)) {
            return;
        }
        let (Some(a0), Some(a1)) = (c.arr(0), c.arr(1)) else {
            c.setv(5, Value::None);
            c.set(6, 0.0);
            return;
        };
        let mode = c.s(4).to_string();
        let (t, f) = (c.n(2), c.n(3));
        let (op, pass) = match mode.strip_suffix("pass") {
            Some(m) => (m.to_string(), true),
            None => (mode.clone(), false),
        };
        let r: Vec<f64> = a0
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let cmp = a1.get(i).copied().unwrap_or(f64::NAN);
                let ok = match op.as_str() {
                    ">" => v > cmp,
                    "<" => v < cmp,
                    ">=" => v >= cmp,
                    "<=" => v <= cmp,
                    "==" => v == cmp,
                    "!=" => v != cmp,
                    _ => return f64::NAN,
                };
                if ok { if pass { v } else { t } } else { f }
            })
            .collect();
        let l = r.len() as f64;
        c.setv(5, Value::None);
        c.set_arr(5, r);
        c.set(6, l);
    })
}
