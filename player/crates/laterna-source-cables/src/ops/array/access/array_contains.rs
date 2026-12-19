use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::StrArray;
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn array_contains_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), F("SearchValue", 0.0), ON("Found", 0.0), ON("Index", -1.0)], false, |c, ev| {
        if !ev.changed(&[0, 1]) {
            return;
        }
        let v = c.n(1);
        let idx = match c.v(0) {
            Value::Arr(a) => a.iter().position(|x| *x == v).map_or(-1.0, |i| i as f64),
            Value::Obj(_) => -1.0, // strings never === a number
            _ => return,
        };
        c.set(3, idx);
        c.set_bool(2, idx > -1.0);
    })
}

/// Ops.Array.ArrayContains (old): a string SearchValue, so only string arrays can contain it
pub fn array_contains(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), S("SearchValue", ""), ON("Found", 0.0), ON("Index", -1.0)], false, |c, ev| {
        if !ev.changed(&[0, 1]) { return; }
        let v = c.v(0);
        let idx = match &v {
            Value::Arr(_) => -1.0,
            Value::Obj(o) => match o.downcast_ref::<StrArray>() {
                Some(a) => { let s = c.s(1); a.0.iter().position(|x| x.as_str() == s).map_or(-1.0, |i| i as f64) }
                None => return,
            },
            _ => return,
        };
        c.set(3, idx);
        c.set_bool(2, idx > -1.0);
    })
}
