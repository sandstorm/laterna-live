use crate::engine::{Builder, Op};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::{js_max, js_min};

pub fn array_clamp(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array In"), F("Min", 0.0), F("Max", 1.0), OA("Array Out")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(3, vec![]),
        Ev::Change(0..=2) => {
            if let Some(a) = nums(c, 0) {
                let (lo, hi) = (c.n(1), c.n(2));
                c.set_arr(3, a.iter().map(|x| js_min(js_max(*x, lo), hi)).collect());
            }
        }
        _ => {}
    })
}
