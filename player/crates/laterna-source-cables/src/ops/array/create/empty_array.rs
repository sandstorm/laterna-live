use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn empty_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[OA("Result")], true, |c, ev| {
        if ev == Ev::Init {
            c.set_arr(0, vec![]);
        }
    })
}
