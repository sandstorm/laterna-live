use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use super::js_slice::js_slice;

pub fn rotate_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array in"), F("Rotate amount", 0.0), OA("ArrayOut")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(2, vec![]),
        Ev::Change(0 | 1) => {
            let Some(a) = nums(c, 0) else { return };
            let n = -c.n(1) % a.len() as f64;
            let mut out = js_slice(&a, n, None);
            out.extend(js_slice(&a, 0.0, Some(n)));
            c.setv(2, Value::None);
            c.set_arr(2, out);
        }
        _ => {}
    })
}
