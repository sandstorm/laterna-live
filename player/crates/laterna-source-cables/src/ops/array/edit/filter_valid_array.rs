use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::StrArray;
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn filter_valid_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), B("Invalid when length is 0", true), OA("Last Valid Array"), ON("Is Valid", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let v = c.v(0);
            let ok = match &v {
                Value::Arr(a) => !a.is_empty(),
                Value::Obj(o) => o.downcast_ref::<StrArray>().is_some_and(|s| !s.0.is_empty()),
                _ => false,
            };
            if ok {
                c.setv(2, v);
            }
            c.set_bool(3, ok);
        }
    })
}
