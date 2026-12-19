use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;
use crate::ops::js::{js_max, js_min};

pub fn point_in_rectangle_2d(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("x", 0.0), F("y", 0.0), F("rect top", 0.0), F("rect left", 0.0), F("rect right", 0.0), F("rect bottom", 0.0), ON("Result", 0.0), ON("Pos x", 0.0), ON("Pos y", 0.0)];
    func(b, &ports, false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let (x, y, top, left, right, bottom) = (c.n(0), c.n(1), c.n(2), c.n(3), c.n(4), c.n(5));
            let is_in = x > left && x < right && y > top && y < bottom;
            c.set(7, js_max(0.0, js_min(1.0, (x - left) / (right - left))));
            c.set(8, js_max(0.0, js_min(1.0, (y - top) / (bottom - top))));
            c.set_bool(6, is_in);
        }
    })
}
