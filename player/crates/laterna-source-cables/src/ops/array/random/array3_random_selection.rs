use crate::engine::{Builder, MAX_ELEMENTS, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use super::shuffle::shuffle;

/// Ops.Array.Array3RandomSelection (sets the seed, then shuffles)
pub fn array3_random_selection(b: &mut Builder) -> Box<dyn Op> {
    let mut arr: Vec<f64> = vec![];
    func(b, &[A("Array"), F("Elements", 10.0), F("Seed", 1.0), OA("Result"), ON("Total points", 0.0), ON("Array length", 0.0)], false, move |c, ev| {
        if !matches!(ev, Ev::Change(0..=2)) {
            return;
        }
        let num = c.n(1);
        let Some(old) = c.arr(0).filter(|_| !(num.floor() < 0.0)) else {
            c.setv(3, Value::None);
            c.set(4, 0.0);
            c.set(5, 0.0);
            return;
        };
        let num = c.limit("Array3RandomSelection", num, MAX_ELEMENTS / 3.0);
        let len = (num * 3.0).floor();
        arr.resize(if len.is_nan() { 0 } else { len as usize }, f64::NAN);
        let points = old.len() as f64 / 3.0;
        let n = (arr.len() as f64 / 3.0).max(points);
        let mut nums = vec![];
        let mut i = 0.0;
        while i < n {
            nums.push(i % points);
            i += 1.0;
        }
        c.e.random_seed = c.n(2);
        shuffle(c.e, &mut nums);
        let mut i = 0usize;
        while (i as f64) < num {
            let idx = nums.get(i).copied().unwrap_or(f64::NAN) * 3.0;
            for k in 0..3 {
                let v = if idx.is_nan() || idx.fract() != 0.0 { f64::NAN } else { old.get(idx as usize + k).copied().unwrap_or(f64::NAN) };
                let at = i * 3 + k;
                if at < arr.len() { arr[at] = v } else { arr.resize(at, f64::NAN); arr.push(v) }
            }
            i += 1;
        }
        let l = arr.len();
        c.set_arr(3, arr.clone());
        c.set(4, l as f64 / 3.0);
        c.set(5, l as f64);
    })
}
