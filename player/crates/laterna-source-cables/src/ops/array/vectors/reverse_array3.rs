use crate::engine::{Builder, Op};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn reverse_array3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), OA("Reversed Array")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(1, vec![]),
        Ev::Change(0) => {
            let a = nums(c, 0).unwrap_or_default();
            let out = if a.len() >= 3 { a[..a.len() / 3 * 3].chunks(3).rev().flatten().copied().collect() } else { vec![] };
            c.set_arr(1, out);
        }
        _ => {}
    })
}
