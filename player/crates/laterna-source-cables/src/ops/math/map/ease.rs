//! Ops.Math.Ease: a two-key anim (min,min) -> (max,max) evaluated at Value

use laterna_algo_keyframes::{Anim, Loop, easing};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::anim::{easing_from_string, set_key};

struct Ease {
    val: PortId,
    min: PortId,
    max: PortId,
    result: PortId,
    easing: PortId,
    anim: Anim,
}

pub fn ease(b: &mut Builder) -> Box<dyn Op> {
    let val = b.in_float("Value", 0.0);
    let min = b.in_float("Min", 0.0);
    let max = b.in_float("Max", 1.0);
    let result = b.out_number("Result");
    let easing = b.in_string("Easing", "linear"); // anim.createPort(op, "Easing", ..)
    let mut keys = vec![];
    set_key(&mut keys, 0.0, 0.0, easing::LINEAR);
    set_key(&mut keys, 1.0, 1.0, easing::LINEAR);
    let anim = Anim::new(keys, Loop::Off);
    Box::new(Ease { val, min, max, result, easing, anim })
}

impl Ease {
    fn update_min_max(&mut self, e: &mut Engine) {
        let (a, b) = (e.num(self.min), e.num(self.max));
        let (lo, hi) = (a.min(b), a.max(b));
        let mut k = self.anim.keys().to_vec();
        k[0].time = lo;
        k[0].value = lo;
        k[1].time = hi;
        k[1].value = hi;
        self.anim = self.anim.with_keys(k);
    }
}

impl Op for Ease {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.easing {
            let mut k = self.anim.keys().to_vec();
            k[0].easing = easing_from_string(&e.get(self.easing).as_str());
            self.anim = self.anim.with_keys(k);
        } else if p == self.min || p == self.max {
            self.update_min_max(e);
        } else if p == self.val {
            let v = self.anim.value_at(e.num(self.val));
            e.set_num(self.result, v);
        }
    }
    fn patch_loaded(&mut self, e: &mut Engine) {
        self.update_min_max(e);
    }
}
