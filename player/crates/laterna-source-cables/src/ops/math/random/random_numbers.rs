//! Ops.Math.RandomNumbers

use crate::engine::{Builder, Dir, Engine, Kind, MAX_ELEMENTS, Op, PortId, Value};
use crate::ops::boolean::BoolIn;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::round_half_up;
use crate::ops::multiport::{Multi, MultiOp};

struct RandomNumbers {
    index: PortId,
    seed: PortId,
    min: PortId,
    max: PortId,
    out: [PortId; 3],
    integer: BoolIn,
    arr: Vec<f64>,
    num_values: f64,
    /// --- math2 --- RandomNumbers_v2: integers span (max - min) + 1
    int_extra: f64,
}

pub fn random_numbers_v2(b: &mut Builder) -> Box<dyn Op> {
    random_numbers_impl(b, 1.0)
}

pub fn random_numbers(b: &mut Builder) -> Box<dyn Op> {
    random_numbers_impl(b, 0.0)
}

fn random_numbers_impl(b: &mut Builder, int_extra: f64) -> Box<dyn Op> {
    let index = b.in_float("index", 0.0);
    let seed = b.in_float("random seed", 0.0);
    let min = b.in_float("Min", 0.0);
    let max = b.in_float("Max", 1.0);
    let out = [b.out_number("X"), b.out_number("Y"), b.out_number("Z")];
    let integer = BoolIn::new(b, "Integer", false);
    let s = round_half_up(b.random() * 99999.0);
    b.e.set_num(seed, s);
    let mut op = RandomNumbers { index, seed, min, max, out, integer, arr: vec![], num_values: 100.0, int_extra };
    op.init(b.e);
    Box::new(op)
}

impl RandomNumbers {
    fn init(&mut self, e: &mut Engine) {
        e.random_seed = e.num(self.seed);
        let integer = e.bool(self.integer.port);
        let (min, max) = (e.num(self.min), e.num(self.max));
        let n = e.limit("RandomNumbers", (self.num_values * 3.0).floor(), MAX_ELEMENTS);
        let len = if n.is_nan() || n == 0.0 { 300 } else { n as usize };
        self.arr.clear();
        for _ in 0..len {
            let r = e.seeded_random();
            self.arr.push(if integer { (r * ((max - min) + self.int_extra) + min).floor() } else { r * (max - min) + min });
        }
    }
    fn update(&mut self, e: &mut Engine) {
        let idx = e.num(self.index).floor();
        let idx = if idx.is_nan() { 0.0 } else { idx };
        if idx * 3.0 >= self.arr.len() as f64 && (self.arr.len() as f64) < MAX_ELEMENTS {
            self.num_values = idx + 100.0;
            self.init(e);
        }
        let idx = idx * 3.0;
        for k in 0..3 {
            let i = idx + k as f64;
            // arr[i] is undefined for negative indices
            let v = if i >= 0.0 && (i as usize) < self.arr.len() { Value::Num(self.arr[i as usize]) } else { Value::None };
            e.set(self.out[k], v);
        }
    }
}

impl Op for RandomNumbers {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.index {
            self.update(e);
            return;
        }
        if p == self.integer.port && !self.integer.changed(e) {
            return;
        }
        if p == self.integer.port || p == self.max || p == self.min || p == self.seed {
            self.init(e);
            self.update(e);
        }
    }
    fn patch_loaded(&mut self, e: &mut Engine) {
        // op.init (after all onLoaded)
        self.init(e);
        self.update(e);
    }
}

/// Ops.Math.RandomNumbers_v4: seeded numbers on an output multi-port
pub fn random_numbers_v4(b: &mut Builder) -> Box<dyn Op> {
    let seed = b.in_float("Seed", 1.0);
    let min = b.in_float("Min", 0.0);
    let max = b.in_float("Max", 1.0);
    let m = Multi::new(b, "Random", Dir::Out, Kind::Value, 4);
    let op = MultiOp { multi: m, extra: vec![seed, min, max], outs: vec![], update: |o, e| {
        let (seed, lo, hi) = (e.num(o.extra[0]), e.num(o.extra[1]), e.num(o.extra[2]));
        let s = if seed.is_nan() { 0.0 } else { seed };
        e.random_seed = s.abs() * 571.1 + 1.0;
        for p in o.multi.ports().to_vec() {
            let v = e.seeded_random() * (hi - lo) + lo;
            e.set_num(p, v);
        }
    } };
    (op.update)(&op, b.e);
    Box::new(op)
}

pub fn random_numbers_v3(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("Seed", 1.0), F("Min", 0.0), F("Max", 1.0), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0), ON("W", 0.0)];
    func(b, &ports, true, |c, ev| {
        if ev != Ev::Init && !ev.changed(&[0, 1, 2]) { return; }
        let (lo, hi) = (c.n(1), c.n(2));
        let seed = c.n(0);
        c.e.random_seed = (if seed.is_nan() { 0.0 } else { seed }).abs() * 571.1 + 1.0;
        for k in 0..4 {
            let r = c.e.seeded_random() * (hi - lo) + lo;
            c.set(3 + k, r);
        }
    })
}
