use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn copy_array_simple(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Input"), OA("Result")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(1, vec![]),
        Ev::Change(0) => {
            let v = c.v(0);
            if v.truthy() {
                c.setv(1, v);
            }
        }
        _ => {}
    })
}
