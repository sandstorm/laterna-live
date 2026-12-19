use crate::engine::{Builder, MAX_ELEMENTS, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Math.GaussianRandomArray: Marsaglia polar method on Math.seededRandom
pub fn gaussian_random_array(b: &mut Builder) -> Box<dyn Op> {
    let (mut previous, mut y2) = (false, 0.0);
    func(b, &[F("Num", 100.0), OA("Array"), F("Deviation", 1.0), F("Random Seed", 0.0)], true, move |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0 | 2 | 3)) {
            return;
        }
        let sd = c.n(2);
        c.e.random_seed = c.n(3);
        let n = c.limit("GaussianRandomArray", c.n(0).floor(), MAX_ELEMENTS);
        let n = if n.is_nan() || n < 0.0 { 0 } else { n as usize };
        let mut arr = Vec::with_capacity(n);
        for _ in 0..n {
            let y1 = if previous {
                previous = false;
                y2
            } else {
                let (mut x1, mut x2, mut w);
                loop {
                    x1 = c.e.seeded_random() * 2.0 - 1.0;
                    x2 = c.e.seeded_random() * 2.0 - 1.0;
                    w = x1 * x1 + x2 * x2;
                    // (NaN: a seed that is none; JavaScript hangs here)
                    if w < 1.0 || w.is_nan() {
                        break;
                    }
                }
                w = (-2.0 * w.ln() / w).sqrt();
                y2 = x2 * w;
                previous = true;
                x1 * w
            };
            // sd || 1
            let s = if sd == 0.0 || sd.is_nan() { 1.0 } else { sd };
            arr.push(y1 * s);
        }
        c.setv(1, Value::None);
        c.set_arr(1, arr);
    })
}
