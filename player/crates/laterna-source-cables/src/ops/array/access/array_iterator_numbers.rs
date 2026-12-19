use crate::engine::{Builder, Op};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn array_iterator_numbers(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("exe"), A("array"), OT("trigger"), ON("index", 0.0), ON("value", 0.0)], true, |c, ev| match ev {
        Ev::Init => {
            let p = c.port(4);
            c.e.ports[p].change_always = true;
        }
        Ev::Trigger(0) => {
            let Some(a) = nums(c, 1) else { return };
            for (i, v) in a.iter().enumerate() {
                c.set(3, i as f64);
                c.set(4, *v);
                c.trig(2);
            }
        }
        _ => {}
    })
}
