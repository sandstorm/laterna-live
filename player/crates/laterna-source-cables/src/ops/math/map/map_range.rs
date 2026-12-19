//! Ops.Math.MapRange

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::js::{js_max, js_min};

struct MapRange {
    v: PortId,
    old_min: PortId,
    old_max: PortId,
    new_min: PortId,
    new_max: PortId,
    easing: PortId,
    clamp: PortId,
    result: PortId,
    do_clamp: bool,
    ease: u8,
}

pub fn map_range(b: &mut Builder) -> Box<dyn Op> {
    let mut op = MapRange {
        v: b.in_float("value", 0.0),
        old_min: b.in_float("old min", 0.0),
        old_max: b.in_float("old max", 1.0),
        new_min: b.in_float("new min", 0.0),
        new_max: b.in_float("new max", 1.0),
        easing: b.in_string("Easing", "Linear"),
        clamp: b.in_bool("Clamp", true),
        result: b.out_number("result"),
        do_clamp: true,
        ease: 0,
    };
    op.exec(b.e); // exec() in the constructor
    Box::new(op)
}

impl MapRange {
    fn exec(&mut self, e: &mut Engine) {
        let (n_min, n_max) = (e.num(self.new_min), e.num(self.new_max));
        let (o_min, o_max) = (e.num(self.old_min), e.num(self.old_max));
        let mut x = e.num(self.v);

        if self.do_clamp {
            if x >= js_max(o_max, o_min) {
                e.set_num(self.result, n_max);
                return;
            } else if x <= js_min(o_max, o_min) {
                e.set_num(self.result, n_min);
                return;
            }
        }

        let old_min = js_min(o_min, o_max);
        let old_max = js_max(o_min, o_max);
        let reverse_input = old_min != o_min;
        let new_min = js_min(n_min, n_max);
        let new_max = js_max(n_min, n_max);
        let reverse_output = new_min != n_min;

        let portion = if reverse_input {
            (old_max - x) * (new_max - new_min) / (old_max - old_min)
        } else {
            (x - old_min) * (new_max - new_min) / (old_max - old_min)
        };
        let r = if reverse_output { new_max - portion } else { portion + new_min };

        let out = match self.ease {
            0 => r,
            1 => {
                x = js_max(0.0, js_min(1.0, (r - n_min) / (n_max - n_min)));
                n_min + x * x * (3.0 - 2.0 * x) * (n_max - n_min)
            }
            _ => {
                x = js_max(0.0, js_min(1.0, (r - n_min) / (n_max - n_min)));
                n_min + x * x * x * (x * (x * 6.0 - 15.0) + 10.0) * (n_max - n_min)
            }
        };
        e.set_num(self.result, out);
    }
}

impl Op for MapRange {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.easing {
            // only selects the curve; the next value change uses it
            self.ease = match e.get(p).as_str().as_str() {
                "Smoothstep" => 1,
                "Smootherstep" => 2,
                _ => 0,
            };
            return;
        }
        if p == self.clamp {
            self.do_clamp = e.bool(p);
        }
        self.exec(e);
    }
}
