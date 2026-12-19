//! Ops.Array.RandomNumbersArray_v4

use std::rc::Rc;
use crate::engine::{Builder, Engine, MAX_ELEMENTS, Op, PortId, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

const MODES: [&str; 4] = ["A", "AB", "ABC", "ABCD"];

struct RandomNumbersArrayV4 {
    num_values: PortId,
    mode: PortId,
    seed: PortId,
    integer: PortId,
    closed: PortId,
    out: PortId,
    out_chunks: PortId,
    out_length: PortId,
    /// [min, max] per component A..D
    ranges: [[PortId; 2]; 4],
}

pub fn random_numbers_array_v4(b: &mut Builder) -> Box<dyn Op> {
    let mut op = RandomNumbersArrayV4 {
        num_values: b.in_float("Num Values", 100.0),
        mode: b.in_string("Mode", "A"),
        seed: b.in_float("Random Seed ", 0.0),
        integer: b.in_bool("Integer", false),
        closed: b.in_bool("Last == First", false),
        out: b.out_array("Array Out"),
        out_chunks: b.out_number("Chunks Amount"),
        out_length: b.out_number("Array length"),
        ranges: [[0; 2]; 4],
    };
    for (i, l) in ["A", "B", "C", "D"].iter().enumerate() {
        op.ranges[i] = [b.in_float(&format!("Min {l}"), -1.0), b.in_float(&format!("Max {l}"), 1.0)];
    }
    op.init(b.e);
    Box::new(op)
}

impl RandomNumbersArrayV4 {
    fn init(&mut self, e: &mut Engine) {
        let mode = e.get(self.mode).as_str();
        // modes.indexOf(mode) + 1; an unknown mode gives dimension 0
        let dimension = MODES.iter().position(|m| *m == mode).map_or(0, |i| i + 1);
        let n = e.limit("RandomNumbersArray", e.num(self.num_values).abs().floor(), MAX_ELEMENTS / 4.0);
        e.random_seed = e.num(self.seed);

        let length = if n.is_finite() && n > 0.0 { n as usize * dimension } else { 0 };
        let integer = e.bool(self.integer);
        let min_max: Vec<(f64, f64)> = self.ranges[..dimension].iter().map(|[min, max]| (e.num(*min), e.num(*max))).collect();

        let mut arr = Vec::with_capacity(length);
        for _ in 0..length / dimension.max(1) {
            for &(min, max) in &min_max {
                let r = e.seeded_random();
                arr.push(if integer { (r * ((max + 1.0) - min) + min).floor() } else { r * (max - min) + min });
            }
        }

        // copied literally, including the hard-coded 3: arr[arr.length - 3 + i] = arr[i]
        if e.bool(self.closed) && arr.len() > dimension {
            for i in 0..dimension {
                let idx = arr.len() as isize - 3 + i as isize;
                if idx < 0 {
                    continue; // a negative index sets a property, not an element
                }
                let idx = idx as usize;
                if idx < arr.len() {
                    arr[idx] = arr[i];
                } else {
                    arr.push(arr[i]); // idx == length: the array grows by one
                }
            }
        }

        let len = arr.len() as f64;
        e.set(self.out, Value::Arr(Rc::new(arr)));
        e.set_num(self.out_chunks, len / dimension as f64);
        e.set_num(self.out_length, len);
    }
}

impl Op for RandomNumbersArrayV4 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.init(e); // every in port calls init
    }
}

/// Ops.Array.RandomNumbersArray_v3
pub fn random_numbers_array_v3(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("numValues", 10.0), F("Min", 0.0), F("Max", 1.0), F("random seed", 1.0), OA("values"), ON("Array length", 0.0), B("Integer", false)];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=3 | 6) | Ev::Link(4)) {
            return;
        }
        c.e.random_seed = c.n(3);
        let int = c.b(6);
        // Math.abs(parseInt(numValues || 0))
        let nv = c.n(0);
        let n = if nv.is_nan() || nv == 0.0 { 0 } else { nv.trunc().abs() as usize };
        let (lo, hi) = (c.n(1), c.n(2));
        if n == 0 {
            c.setv(4, Value::None);
            c.set(5, 0.0);
            return;
        }
        let arr: Vec<f64> = (0..n)
            .map(|_| {
                let r = c.e.seeded_random();
                if int { (r * ((hi - lo) + 1.0) + lo).floor() } else { r * (hi - lo) + lo }
            })
            .collect();
        c.setv(4, Value::None);
        c.set_arr(4, arr);
        c.set(5, n as f64);
    })
}
