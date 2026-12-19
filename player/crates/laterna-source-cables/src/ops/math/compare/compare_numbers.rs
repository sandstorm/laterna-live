use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::{js_max, js_min};

pub fn compare_numbers(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("Value in", 0.0), S("Comparison mode", ">"), F("Condition value", 1.0), F("Max", 1.0), ON("Result", 0.0)];
    let mut mode = String::from(">");
    func(b, &ports, true, move |c, ev| {
        if ev == Ev::Init || ev.changed(&[1]) {
            let m = c.s(1);
            if [">", "<", ">=", "<=", "==", "!=", "><", ">=<"].contains(&m.as_str()) {
                mode = m;
            }
        } else if !ev.changed(&[0, 2, 3]) {
            return;
        }
        let (a, x, y) = (c.n(0), c.n(2), c.n(3));
        let r = match mode.as_str() {
            ">" => a > x,
            "<" => a < x,
            ">=" => a >= x,
            "<=" => a <= x,
            "==" => a == x,
            "!=" => a != x,
            "><" => a > js_min(x, y) && a < js_max(x, y),
            _ => a >= js_min(x, y) && a <= js_max(x, y),
        };
        c.set_bool(4, r);
    })
}
