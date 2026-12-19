use crate::engine::{Builder, MAX_ELEMENTS, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use super::shuffle::shuffle;

/// Ops.Array.ArrayRandomSelection (shuffles with the current seed, then sets the new one)
pub fn array_random_selection(b: &mut Builder) -> Box<dyn Op> {
    let mut arr: Vec<f64> = vec![];
    func(b, &[A("Array"), F("Elements", 10.0), F("Seed", 1.0), OA("Result"), ON("Array length", 0.0)], false, move |c, ev| {
        if !matches!(ev, Ev::Change(0..=2)) {
            return;
        }
        let num = c.n(1);
        let Some(old) = c.arr(0).filter(|_| !(num.floor() < 0.0)) else {
            c.setv(3, Value::None);
            c.set(4, 0.0);
            return;
        };
        let num = c.limit("ArrayRandomSelection", num, MAX_ELEMENTS);
        arr.resize(if num.is_nan() { 0 } else { num.floor() as usize }, f64::NAN);
        let n = arr.len().max(old.len());
        let mut nums: Vec<f64> = (0..n).map(|i| if old.is_empty() { f64::NAN } else { (i % old.len()) as f64 }).collect();
        shuffle(c.e, &mut nums);
        c.e.random_seed = c.n(2);
        let mut i = 0usize;
        while (i as f64) < num {
            let v = nums.get(i).filter(|x| !x.is_nan()).and_then(|x| old.get(*x as usize)).copied().unwrap_or(f64::NAN);
            if i < arr.len() { arr[i] = v } else { arr.push(v) }
            i += 1;
        }
        c.setv(3, Value::None);
        let l = arr.len();
        c.set_arr(3, arr.clone());
        c.set(4, l as f64);
    })
}
