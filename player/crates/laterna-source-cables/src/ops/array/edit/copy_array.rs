use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn copy_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Exec"), A("Array"), T("Reset"), A("Default"), OA("Result")], false, |c, ev| match ev {
        Ev::Trigger(2) | Ev::Change(3) => match nums(c, 3) {
            Some(a) => c.set_arr(4, a.to_vec()),
            None => c.setv(4, Value::None),
        },
        Ev::Trigger(0) => {
            if let Some(a) = nums(c, 1).filter(|a| !a.is_empty()) {
                c.set_arr(4, a.to_vec());
            }
        }
        _ => {}
    })
}
