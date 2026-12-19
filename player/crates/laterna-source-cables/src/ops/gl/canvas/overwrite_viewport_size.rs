use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn overwrite_viewport_size(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Exec"), OT("next"), F("Width", 1920.0), F("Height", 1080.0)], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let old = c.e.cgl.viewport;
            let (w, h) = (c.n(2) as i32, c.n(3) as i32);
            c.e.cgl.set_viewport([0, 0, w, h]);
            c.trig(1);
            c.e.cgl.set_viewport([0, 0, old[2], old[3]]);
        }
    })
}
