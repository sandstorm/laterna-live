use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use super::js_math::r32;

pub fn mul_matrix_xyz(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("Update"), F("X", 0.0), F("Y", 0.0), F("Z", 0.0), A("Matrix"), OT("Next"), ON("Result X", 0.0), ON("Result Y", 0.0), ON("Result Z", 0.0)];
    func(b, &ports, false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let Some(m) = c.arr(4) else { return };
        let at = |i: usize| m.get(i).copied().unwrap_or(f64::NAN);
        let [x, y, z] = [1, 2, 3].map(|i| r32(c.n(i)));
        let mut w = at(3) * x + at(7) * y + at(11) * z + at(15);
        if w == 0.0 || w.is_nan() {
            w = 1.0;
        }
        let r = [
            (at(0) * x + at(4) * y + at(8) * z + at(12)) / w,
            (at(1) * x + at(5) * y + at(9) * z + at(13)) / w,
            (at(2) * x + at(6) * y + at(10) * z + at(14)) / w,
        ];
        for k in 0..3 {
            c.set(6 + k, r32(r[k]));
        }
        c.trig(5);
    })
}
