//! Ops.Array.RandomNumbersArray3 / RandomNumbersArray3_v2 (legacy)

use std::rc::Rc;
use crate::engine::{Builder, Engine, MAX_ELEMENTS, Op, PortId, Value};
use crate::ops::array::util::set_array_twice;

struct RandomNumbersArray3 {
    num_values: PortId,
    min: PortId,
    max: PortId,
    seed: PortId,
    closed: PortId,
    integer: PortId,
    values: PortId,
    out_total: PortId,
    out_length: PortId,
    v2: bool,
}

fn random_numbers_array3_new(b: &mut Builder, v2: bool) -> Box<dyn Op> {
    let mut op = RandomNumbersArray3 {
        num_values: b.in_float("numValues", 100.0),
        min: b.in_float("Min", -1.0),
        max: b.in_float("Max", 1.0),
        seed: b.in_float("random seed", 0.0),
        closed: b.in_bool("Last == First", false),
        integer: b.in_bool("Integer", false),
        values: b.out_array("values"),
        out_total: b.out_number("Total points"),
        out_length: b.out_number("Array length"),
        v2,
    };
    op.init(b.e);
    Box::new(op)
}

pub fn random_numbers_array3(b: &mut Builder) -> Box<dyn Op> {
    random_numbers_array3_new(b, false)
}

pub fn random_numbers_array3_v2(b: &mut Builder) -> Box<dyn Op> {
    random_numbers_array3_new(b, true)
}

impl RandomNumbersArray3 {
    fn init(&mut self, e: &mut Engine) {
        e.random_seed = e.num(self.seed);
        let integer = e.bool(self.integer);
        let len = (3.0 * e.num(self.num_values)).abs().floor();
        if !len.is_finite() {
            return; // arr.length = NaN throws in JavaScript
        }
        let len = e.limit("RandomNumbersArray3", len, MAX_ELEMENTS);
        let len = len as usize;
        if self.v2 && len == 0 {
            e.set(self.values, Value::None);
            e.set_num(self.out_total, 0.0);
            e.set_num(self.out_length, 0.0);
            return;
        }
        let (min, max) = (e.num(self.min), e.num(self.max));
        // triples are written while i < length, so a length that is no multiple of 3 grows the array
        let mut arr = Vec::with_capacity(len + 2);
        for _ in (0..len).step_by(3) {
            for _ in 0..3 {
                let r = e.seeded_random();
                arr.push(match (integer, self.v2) {
                    (false, _) => r * (max - min) + min,
                    (true, false) => (r * (max - min) + min).floor(),
                    (true, true) => (r * ((max - min) + 1.0) + min).floor(),
                });
            }
        }
        if e.bool(self.closed) && len > 3 {
            for i in 0..3 {
                arr[len - 3 + i] = arr[i];
            }
        }
        set_array_twice(e, self.values, Value::Arr(Rc::new(arr)));
        e.set_num(self.out_total, len as f64 / 3.0);
        e.set_num(self.out_length, len as f64);
    }
}

impl Op for RandomNumbersArray3 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.init(e);
    }
    fn link_changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.values {
            self.init(e); // values.onLinkChanged = init
        }
    }
}
