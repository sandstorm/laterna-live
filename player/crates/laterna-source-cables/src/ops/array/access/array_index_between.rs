use crate::engine::{Builder, Op};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn array_index_between(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), F("Value", 0.0), ON("Index", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1]) { return; }
        let Some(a) = nums(c, 0) else { return c.set(2, -1.0) };
        let n = c.n(1);
        if a.first().is_some_and(|f| n < *f) { return c.set(2, 0.0); }
        for i in 0..a.len().saturating_sub(1) {
            if n > a[i] && n < a[i + 1] { return c.set(2, (i + 1) as f64); }
        }
    })
}
