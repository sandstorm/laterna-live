use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::{groups, nums};
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn array4_set_number(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("Array"), F("Index", 0.0), F("Value X", 1.0), F("Value Y", 1.0), F("Value Z", 1.0), F("Value W", 1.0), OA("Result")];
    func(b, &ports, false, |c, ev| {
        if !ev.changed(&[0, 1, 2, 3, 4, 5]) { return; }
        let Some(a) = nums(c, 0) else { return c.setv(6, Value::None) };
        let idx = c.n(1);
        let v = [c.n(2), c.n(3), c.n(4), c.n(5)];
        let out = groups(&a, 4).enumerate().flat_map(|(q, g)| if idx == q as f64 { v } else { [g[0], g[1], g[2], g[3]] }).collect();
        c.set_arr(6, out);
    })
}
