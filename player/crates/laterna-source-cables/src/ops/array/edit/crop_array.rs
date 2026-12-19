use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::func;
use super::js_slice::js_slice;

pub fn crop_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Source Array"), F("Start Index", 0.0), F("New Length", 20.0), OA("Cropped Array"), ON("Array length", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) { return; }
        let Some(a) = nums(c, 0) else {
            c.setv(3, Value::None);
            return c.set(4, 0.0);
        };
        let mut len = c.n(2).trunc(); // parseInt
        let start = c.n(1).abs().floor();
        let n = a.len() as f64;
        if start + len >= n { len = n - start; }
        if start + len <= n {
            let out = js_slice(&a, start, Some(start + len));
            let l = out.len();
            c.set_arr(3, out);
            c.set(4, l as f64);
        }
    })
}
