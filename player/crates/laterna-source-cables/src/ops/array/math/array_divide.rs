use crate::engine::{Builder, Op};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn array_divide(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array In"), F("Value", 1.0), S("Mode", "Array/x"), OA("Array Out")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(3, vec![]),
        Ev::Change(0..=2) => {
            let Some(a) = nums(c, 0) else { return };
            let d = c.n(1);
            let div = c.s(2) == "Array/x";
            c.set_arr(3, a.iter().map(|x| if div { x / d } else { d / x }).collect());
        }
        _ => {}
    })
}
