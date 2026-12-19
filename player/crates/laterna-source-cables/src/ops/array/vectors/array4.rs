use crate::engine::{Builder, MAX_ELEMENTS, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn array4(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("Num Quadruplets", 100.0), F("X", 1.0), F("Y", 1.0), F("Z", 1.0), F("W", 1.0), OA("Array"), ON("Total Quadruplets", 0.0), ON("Array length", 0.0)];
    func(b, &ports, true, |c, ev| {
        if ev != Ev::Init && !ev.changed(&[0, 1, 2, 3, 4]) { return; }
        let num = c.limit("Array4", (c.n(0) * 4.0).floor().max(0.0), MAX_ELEMENTS);
        let q = [c.n(1), c.n(2), c.n(3), c.n(4)];
        // the loop writes whole quadruplets: a count that is not a multiple of 4 grows to one
        let out: Vec<f64> = (0..(num as usize).div_ceil(4)).flat_map(|_| q).collect();
        c.set_arr(5, out);
        c.set(6, num / 4.0);
        c.set(7, num);
    })
}
