use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Array.ArrayLogic
pub fn array_logic(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("array 0"), S("Comparison mode", ">"), F("Number for comparison", 0.5), F("value if true", 1.0), F("value if false", 0.0), OA("Array result"), ON("Array length", 0.0)];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=4)) {
            return;
        }
        let Some(a) = c.arr(0) else {
            c.setv(5, Value::None);
            c.set(6, 0.0);
            return;
        };
        let mode = c.s(1).to_string();
        let (cmp, t, f) = (c.n(2), c.n(3), c.n(4));
        let (op, pass) = match mode.strip_suffix("pass") {
            Some(m) => (m.to_string(), true),
            None => (mode.clone(), false),
        };
        let r: Vec<f64> = a
            .iter()
            .map(|&v| {
                let ok = match op.as_str() {
                    ">" => v > cmp,
                    "<" => v < cmp,
                    ">=" => v >= cmp,
                    "<=" => v <= cmp,
                    "==" => v == cmp,
                    "!=" => v != cmp,
                    // no matching mode: logicFunc stays undefined and the op throws; leave it empty
                    _ => return f64::NAN,
                };
                if ok { if pass { v } else { t } } else { f }
            })
            .collect();
        let l = r.len();
        c.set_arr(5, r);
        c.set(6, l as f64);
    })
}
