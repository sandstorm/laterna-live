use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn color_mask(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Execute"), B("Red", true), B("Green", true), B("Blue", true), B("Alpha", true), OT("Next")], false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let m = [1, 2, 3, 4].map(|i| c.b(i) as u8);
        unsafe { (c.e.cgl.gl.ColorMask)(m[0], m[1], m[2], m[3]) };
        c.trig(5);
        unsafe { (c.e.cgl.gl.ColorMask)(1, 1, 1, 1) };
    })
}
