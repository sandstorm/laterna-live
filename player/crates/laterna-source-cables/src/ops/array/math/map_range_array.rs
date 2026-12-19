//! Ops.Array.MapRangeArray

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};

struct MapRangeArray {
    arr: PortId,
    old_min: PortId,
    old_max: PortId,
    new_min: PortId,
    new_max: PortId,
    easing: PortId,
    result: PortId,
    ease: u8,
}

pub fn map_range_array(b: &mut Builder) -> Box<dyn Op> {
    let arr = b.in_array("array");
    // inFloat(name) followed by .set(): 0, 1, -1, 1
    let old_min = b.in_float("old min", 0.0);
    let old_max = b.in_float("old max", 1.0);
    let new_min = b.in_float("new min", -1.0);
    let new_max = b.in_float("new max", 1.0);
    let easing = b.in_string("Easing", "Linear");
    let result = b.out_array("result");
    let mut op = MapRangeArray { arr, old_min, old_max, new_min, new_max, easing, result, ease: 0 };
    op.exec(b.e);
    Box::new(op)
}

impl MapRangeArray {
    fn exec(&mut self, e: &mut Engine) {
        let a = match e.get(self.arr) {
            Value::Arr(a) if !a.is_empty() => a.clone(),
            _ => {
                e.set(self.result, Value::Arr(Rc::new(vec![])));
                return;
            }
        };
        let (o_min, o_max, n_min, n_max) = (e.num(self.old_min), e.num(self.old_max), e.num(self.new_min), e.num(self.new_max));
        let out = a.iter().map(|&x| {
            if x >= o_max.max(o_min) {
                return n_max;
            }
            if x <= o_max.min(o_min) {
                return n_min;
            }
            let (old_lo, old_hi) = (o_min.min(o_max), o_min.max(o_max));
            let (new_lo, new_hi) = (n_min.min(n_max), n_min.max(n_max));
            let portion = if old_lo != o_min { (old_hi - x) * (new_hi - new_lo) / (old_hi - old_lo) } else { (x - old_lo) * (new_hi - new_lo) / (old_hi - old_lo) };
            let r = if new_lo != n_min { new_hi - portion } else { portion + new_lo };
            match self.ease {
                1 => {
                    let t = ((r - n_min) / (n_max - n_min)).min(1.0).max(0.0);
                    n_min + t * t * (3.0 - 2.0 * t) * (n_max - n_min)
                }
                2 => {
                    let t = ((r - n_min) / (n_max - n_min)).min(1.0).max(0.0);
                    n_min + t * t * t * (t * (t * 6.0 - 15.0) + 10.0) * (n_max - n_min)
                }
                _ => r,
            }
        }).collect();
        e.set(self.result, Value::Arr(Rc::new(out)));
    }
}

impl Op for MapRangeArray {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.easing {
            self.ease = match e.get(self.easing).as_str().as_str() {
                "Smoothstep" => 1,
                "Smootherstep" => 2,
                _ => 0,
            };
        }
        self.exec(e);
    }
}
