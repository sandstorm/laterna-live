//! Ops.Array.PointArray.SubdivideArray3_v2

use crate::engine::{Builder, MAX_ELEMENTS, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// arr[i] = v on a JS array (grows with holes)
fn put(arr: &mut Vec<f64>, i: isize, v: f64) {
    if i < 0 {
        return;
    }
    let i = i as usize;
    if i >= arr.len() {
        arr.resize(i + 1, f64::NAN);
    }
    arr[i] = v;
}

pub fn subdivide_array3_v2(b: &mut Builder) -> Box<dyn Op> {
    let mut arr: Vec<f64> = vec![];
    let ports = [A("Points"), F("Num Subdivs", 5.0), B("Smooth", true), B("Loop", false), B("Bezier Start/End Points", true), OA("Result")];
    func(b, &ports, false, move |c, ev| {
        if !matches!(ev, Ev::Change(0..=4)) {
            return;
        }
        let Some(pts) = c.arr(0) else {
            c.setv(5, Value::None);
            return;
        };
        if pts.len() < 3 {
            return;
        }
        let subd = c.limit("SubdivideArray3", c.n(1).floor(), (MAX_ELEMENTS / pts.len() as f64).floor().max(1.0));
        let at = |i: isize| if i >= 0 { pts.get(i as usize).copied().unwrap_or(f64::NAN) } else { f64::NAN };
        let len = pts.len() as isize;
        if subd > 0.0 && !c.b(2) {
            let s = subd as isize;
            let new_len = (len - 3) * s + 3;
            arr.resize(new_len.max(0) as usize, f64::NAN);
            let mut count = 0;
            let mut i = 0;
            while i < len - 3 {
                for j in 0..s {
                    for k in 0..3 {
                        put(&mut arr, count, at(i + k) + (at(i + k + 3) - at(i + k)) * j as f64 / subd);
                        count += 1;
                    }
                }
                i += 3;
            }
            for k in 0..3 {
                put(&mut arr, new_len - 3 + k, at(len - 3 + k));
            }
        } else if subd > 0.0 && c.b(2) {
            let s = subd as isize;
            let ends = c.b(4);
            let mut new_len = (len - 6) * (s - 1);
            if ends {
                new_len += 6;
            }
            arr.resize(new_len.unsigned_abs(), f64::NAN);
            let mut count: isize = 0;
            if ends {
                for k in 0..3 {
                    put(&mut arr, k, at(k));
                }
                count = 3;
            }
            let do_loop = c.b(3);
            let idx = |i: isize| if do_loop { i % (len - 3) } else { i };
            let endi = if do_loop { len } else { len - 3 };
            let ip = |x0: f64, x1: f64, x2: f64, t: f64| x0 * (1.0 - t) * (1.0 - t) + 2.0 * x1 * (1.0 - t) * t + x2 * t * t;
            let mut i = 3;
            while i < endi {
                for j in 0..s {
                    for k in 0..3 {
                        let p = ip((at(idx(i + k - 3)) + at(idx(i + k))) / 2.0, at(idx(i + k)), (at(idx(i + k + 3)) + at(idx(i + k))) / 2.0, j as f64 / subd);
                        put(&mut arr, count, p);
                        count += 1;
                    }
                }
                i += 3;
            }
            if do_loop {
                for k in 0..3 {
                    let v = arr.get(k).copied().unwrap_or(f64::NAN);
                    put(&mut arr, count + k as isize, v);
                }
                count += 3;
            }
            if ends {
                // arr[count - 0], arr[count + 1], arr[count + 2] (sic)
                put(&mut arr, count, at(len - 3));
                put(&mut arr, count + 1, at(len - 2));
                put(&mut arr, count + 2, at(len - 1));
            }
        }
        if subd == 0.0 {
            arr = pts.to_vec();
        }
        c.set_arr(5, arr.clone());
    })
}
